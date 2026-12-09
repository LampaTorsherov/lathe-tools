//! All Win32/COM unsafe calls live in this backend. No focus stealing or arbitrary input.
use crate::Result;
use serde_json::{Value, json};
use std::{mem::{size_of, zeroed}, time::Instant};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, BOOL},
    System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
    UI::{WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, GetWindow, IsWindowVisible, GW_OWNER},
         Input::KeyboardAndMouse::{GetAsyncKeyState, SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_F9, VK_F10}},
};

struct Snapshot(windows_sys::Win32::Foundation::HANDLE);
impl Drop for Snapshot { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

fn host_pid() -> Result<u32> {
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE { return Err("Toolhelp snapshot failed".into()); }
    let snap = Snapshot(raw);
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut rows = Vec::new();
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        let len = entry.szExeFile.iter().position(|&x| x == 0).unwrap_or(entry.szExeFile.len());
        rows.push((entry.th32ProcessID, entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }
    let parent = rows.iter().find(|r| r.0 == std::process::id()).map(|r| r.1).ok_or("Cannot find direct parent")?;
    let name = &rows.iter().find(|r| r.0 == parent).ok_or("Parent exited")?.2;
    if !name.eq_ignore_ascii_case("lathe-editor.exe") { return Err(format!("Unexpected parent executable: {name}")); }
    Ok(parent)
}

fn owner(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid); }
    pid
}

struct Windows { pid: u32, count: usize }
unsafe extern "system" fn count_window(hwnd: HWND, data: LPARAM) -> BOOL {
    // EnumWindows calls synchronously; data points to the live local counter.
    let info = unsafe { &mut *(data as *mut Windows) };
    if owner(hwnd) == info.pid && unsafe { IsWindowVisible(hwnd) } != 0 && unsafe { GetWindow(hwnd, GW_OWNER) }.is_null() {
        info.count += 1;
    }
    1
}

fn guarded_window(pid: u32) -> Result<HWND> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() || owner(hwnd) != pid { return Err("Foreground is not the direct Lathe host; no input sent".into()); }
    let mut info = Windows { pid, count: 0 };
    if unsafe { EnumWindows(Some(count_window), &mut info as *mut Windows as LPARAM) } == 0 {
        return Err("EnumWindows failed".into());
    }
    if info.count != 1 { return Err(format!("Expected exactly one visible unowned Lathe window; found {}", info.count)); }
    Ok(hwnd)
}

fn input(vk: u16, up: bool) -> INPUT {
    let mut event: INPUT = unsafe { zeroed() };
    event.r#type = INPUT_KEYBOARD;
    event.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 };
    event
}

fn send_chord(pid: u32, hwnd: HWND, key: u16) -> Result<()> {
    let keys = [VK_CONTROL, VK_MENU, VK_SHIFT, key];
    for k in [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_F9, VK_F10] {
        if unsafe { GetAsyncKeyState(i32::from(k)) } < 0 { return Err("A modifier or bridge key is physically held; no input sent".into()); }
    }
    let events: Vec<_> = keys.iter().map(|&k| input(k, false)).chain(keys.iter().rev().map(|&k| input(k, true))).collect();
    if guarded_window(pid)? != hwnd || unsafe { GetForegroundWindow() } != hwnd { return Err("Foreground changed; no input sent".into()); }
    let sent = unsafe { SendInput(events.len() as u32, events.as_ptr(), size_of::<INPUT>() as i32) };
    if sent != events.len() as u32 {
        // Never repeat a partially submitted chord. Best-effort release keys this call pressed.
        if sent > 0 {
            let releases: Vec<_> = keys.iter().take((sent as usize).min(keys.len())).rev().map(|&k| input(k, true)).collect();
            unsafe { SendInput(releases.len() as u32, releases.as_ptr(), size_of::<INPUT>() as i32); }
        }
        return Err(format!("SendInput submitted {sent}/{} events; outcome uncertain; recover manually", events.len()));
    }
    Ok(())
}

// The fixed operation accepts no path from WASM. The native modal is owned
// by the guarded Lathe HWND and returns only a user-confirmed JSON file.
fn choose_import_file(pid: u32, hwnd: HWND) -> Result<Value> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OPENFILENAMEW, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OFN_NOCHANGEDIR, OFN_HIDEREADONLY,
        OFN_DONTADDTORECENT,
    };
    let mut name = vec![0u16; 32768];
    let filter: Vec<u16> = "JSON files\0*.json\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Import Run Configurations\0".encode_utf16().collect();
    let mut dialog: OPENFILENAMEW = unsafe { zeroed() };
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = hwnd;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.nFilterIndex = 1;
    dialog.lpstrFile = name.as_mut_ptr();
    dialog.nMaxFile = name.len() as u32;
    dialog.lpstrTitle = title.as_ptr();
    dialog.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_DONTADDTORECENT;
    if guarded_window(pid)? != hwnd { return Err("Foreground changed; no file selected".into()); }
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(json!({"cancelled":true})) }
        else { Err(format!("Open file dialog failed: {error:#x}")) };
    }
    let len = name.iter().position(|&x| x == 0).ok_or("Invalid file dialog path")?;
    let path = PathBuf::from(OsString::from_wide(&name[..len]));
    let text = crate::import_file::read_selected(&path)?;
    Ok(json!({"cancelled":false,"text":text}))
}

// Load the validated, fixed-location snapshot before asking the user for a
// destination. No destination is accepted in the CLI or request JSON.
fn choose_export_file(pid: u32, hwnd: HWND) -> Result<Value> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetSaveFileNameW, OPENFILENAMEW, OFN_EXPLORER,
        OFN_PATHMUSTEXIST, OFN_NOCHANGEDIR, OFN_HIDEREADONLY, OFN_DONTADDTORECENT,
        OFN_NOTESTFILECREATE,
    };
    let text = crate::export_file::staged()?;
    let mut name = vec![0u16; 32768];
    let default_name: Vec<u16> = "run-configurations.json\0".encode_utf16().collect();
    name[..default_name.len()].copy_from_slice(&default_name);
    let filter: Vec<u16> = "JSON files\0*.json\0\0".encode_utf16().collect();
    let title: Vec<u16> = "Export Run Configurations (new file)\0".encode_utf16().collect();
    let extension: Vec<u16> = "json\0".encode_utf16().collect();
    let mut dialog: OPENFILENAMEW = unsafe { zeroed() };
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = hwnd;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.nFilterIndex = 1;
    dialog.lpstrFile = name.as_mut_ptr();
    dialog.nMaxFile = name.len() as u32;
    dialog.lpstrTitle = title.as_ptr();
    dialog.lpstrDefExt = extension.as_ptr();
    dialog.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        | OFN_HIDEREADONLY | OFN_DONTADDTORECENT | OFN_NOTESTFILECREATE;
    if guarded_window(pid)? != hwnd { return Err("Foreground changed; no file selected".into()); }
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(json!({"cancelled":true})) }
        else { Err(format!("Save file dialog failed: {error:#x}")) };
    }
    let len = name.iter().position(|&x| x == 0).ok_or("Invalid file dialog path")?;
    let path = PathBuf::from(OsString::from_wide(&name[..len]));
    let display = path.to_str().ok_or("Selected path is not representable as UTF-8")?.replace('\\', "/");
    crate::export_file::save_selected(&path, &text)?;
    Ok(json!({"cancelled":false,"path":display}))
}

pub fn dispatch(op: &str) -> Result<Value> {
    let start = Instant::now();
    let pid = host_pid()?;
    let hwnd = guarded_window(pid)?;
    let guard_us = start.elapsed().as_micros() as u64;
    match op {
        "import-dialog" => choose_import_file(pid, hwnd),
        "export-dialog" => choose_export_file(pid, hwnd),
        "guard" => Ok(json!({"guard_us":guard_us,"host_pid":pid,"single_window":true})),
        "panel" | "debug-picker" => {
            let before = Instant::now();
            send_chord(pid, hwnd, if op == "panel" { VK_F9 } else { VK_F10 })?;
            Ok(json!({"guard_us":guard_us,"send_us":before.elapsed().as_micros() as u64,"submitted":true}))
        }
        _ => Err("Unsupported operation".into()),
    }
}
