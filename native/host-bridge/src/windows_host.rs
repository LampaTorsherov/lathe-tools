//! All Win32/COM unsafe calls live in this backend. No focus stealing or arbitrary input.
use crate::{Result, publisher};
use serde_json::{Value, json};
use std::{mem::{size_of, zeroed}, time::{Duration, Instant}};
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
        if unsafe { GetAsyncKeyState(i32::from(k)) } < 0 { return Err("A modifier or probe key is physically held; no input sent".into()); }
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

pub fn dispatch(op: &str) -> Result<Value> {
    let start = Instant::now();
    let pid = host_pid()?;
    let hwnd = guarded_window(pid)?;
    let guard_us = start.elapsed().as_micros() as u64;
    match op {
        "guard" => Ok(json!({"guard_us":guard_us,"host_pid":pid,"single_window":true})),
        "panel" | "debug-picker" => {
            let before = Instant::now();
            send_chord(pid, hwnd, if op == "panel" { VK_F9 } else { VK_F10 })?;
            Ok(json!({"guard_us":guard_us,"send_us":before.elapsed().as_micros() as u64,"submitted":true}))
        }
        "inspect-picker" => {
            // Diagnostic only. No UIA invocation, no typing, no Enter. Bound total wall time
            // even if a provider blocks; never use this path for normal hotkeys.
            std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(5)); std::process::exit(2); });
            send_chord(pid, hwnd, VK_F10)?;
            std::thread::sleep(Duration::from_millis(250));
            if guarded_window(pid)? != hwnd { return Err("Window changed before UIA inspection".into()); }
            let nodes = inspect(hwnd, pid)?;
            if guarded_window(pid)? != hwnd { return Err("Window changed during UIA inspection".into()); }
            Ok(json!({"guard_us":guard_us,"nodes":nodes}))
        }
        "publish-probe" => publisher::publish(),
        _ => Err("Unsupported operation".into()),
    }
}

fn inspect(hwnd: HWND, pid: u32) -> Result<Vec<Value>> {
    use windows::Win32::{Foundation::HWND as ComHwnd,
        System::Com::{CoInitializeEx, CoUninitialize, CoCreateInstance, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
        UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker}};
    struct Apartment;
    impl Drop for Apartment { fn drop(&mut self) { unsafe { CoUninitialize(); } } }
    fn err(e: windows::core::Error) -> String { e.to_string() }
    fn walk(walker: &IUIAutomationTreeWalker, node: IUIAutomationElement, depth: usize, pid: u32, out: &mut Vec<Value>) {
        if depth > 24 || out.len() >= 512 { return; }
        // Read metadata only; never ValuePattern or document contents. Names can still be sensitive.
        let p = unsafe { node.CurrentProcessId() }.unwrap_or_default() as u32;
        if p != pid { return; }
        let password = unsafe { node.CurrentIsPassword() }.map(|x| x.as_bool()).unwrap_or(true);
        let name = if password { String::new() } else { unsafe { node.CurrentName() }.map(|x| x.to_string().chars().take(240).collect::<String>()).unwrap_or_default() };
        let help = if password { String::new() } else { unsafe { node.CurrentHelpText() }.map(|x| x.to_string().chars().take(240).collect::<String>()).unwrap_or_default() };
        let class = unsafe { node.CurrentClassName() }.map(|x| x.to_string().chars().take(120).collect::<String>()).unwrap_or_default();
        let id = unsafe { node.CurrentAutomationId() }.map(|x| x.to_string().chars().take(120).collect::<String>()).unwrap_or_default();
        let control = unsafe { node.CurrentControlType() }.map(|x| x.0).unwrap_or_default();
        let focused = unsafe { node.CurrentHasKeyboardFocus() }.map(|x| x.as_bool()).unwrap_or(false);
        let enabled = unsafe { node.CurrentIsEnabled() }.map(|x| x.as_bool()).unwrap_or(false);
        let offscreen = unsafe { node.CurrentIsOffscreen() }.map(|x| x.as_bool()).unwrap_or(false);
        out.push(json!({"depth":depth,"name":name,"automation_id":id,"help":help,"class":class,"control_type":control,"focused":focused,"enabled":enabled,"offscreen":offscreen}));
        let mut next = unsafe { walker.GetFirstChildElement(&node) }.ok();
        while let Some(child) = next {
            if out.len() >= 512 { break; }
            walk(walker, child.clone(), depth+1, pid, out);
            next = unsafe { walker.GetNextSiblingElement(&child) }.ok();
        }
    }
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() }.map_err(err)?;
    let _apartment = Apartment;
    let automation: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.map_err(err)?;
    let root = unsafe { automation.ElementFromHandle(ComHwnd(hwnd)) }.map_err(err)?;
    let walker = unsafe { automation.RawViewWalker() }.map_err(err)?;
    let mut nodes = Vec::new();
    walk(&walker, root, 0, pid, &mut nodes);
    Ok(nodes)
}
