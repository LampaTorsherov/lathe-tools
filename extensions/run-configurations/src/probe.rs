//! Temporary native bridge experiment. No production debug dispatch.
use std::cell::{Cell, RefCell};
use std::time::Instant;
use lathe_extension_api as api;
use zed_extension_api as zed;
use serde_json::Value;

const VERSION: &str = "0.5.2-probe.3";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Visibility { Unknown, Visible, Hidden }
thread_local! {
    static STATE: Cell<Visibility> = const { Cell::new(Visibility::Unknown) };
    static SHOWN: Cell<u32> = const { Cell::new(0) };
    static HIDDEN: Cell<u32> = const { Cell::new(0) };
    static REQUESTED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static ACK_MS: Cell<Option<u128>> = const { Cell::new(None) };
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn shown() {
    STATE.with(|s| s.set(Visibility::Visible));
    SHOWN.with(|s| s.set(s.get().saturating_add(1)));
    if let Some(start) = REQUESTED_AT.with(Cell::take) {
        ACK_MS.with(|s| s.set(Some(start.elapsed().as_millis())));
    }
}
pub fn hidden() {
    STATE.with(|s| s.set(Visibility::Hidden));
    HIDDEN.with(|s| s.set(s.get().saturating_add(1)));
    REQUESTED_AT.with(|s| s.set(None));
}
pub fn report() -> api::Result<()> {
    let ack = ACK_MS.with(Cell::get).map(|ms| format!("{ms}ms")).unwrap_or_else(|| "n/a".into());
    let last = LAST.with(|s| s.borrow().clone());
    api::show_notification(api::NotificationLevel::Info, &format!("Probe: {:?}; shown={}; hidden={}; pending={}; ViewShown ack={ack}\n{last}",
        STATE.with(Cell::get), SHOWN.with(Cell::get), HIDDEN.with(Cell::get), REQUESTED_AT.with(Cell::get).is_some()))
}

fn executable() -> api::Result<String> {
    // Use the host's actual work path, not WASM target_os or current workspace.
    let (os, arch) = zed::current_platform();
    let platform = match os { zed::Os::Windows => "windows", zed::Os::Linux => "linux", zed::Os::Mac => "macos" };
    let arch = match arch { zed::Architecture::X8664 => "x86_64", zed::Architecture::Aarch64 => "aarch64", zed::Architecture::X86 => return Err("32-bit clients have no probe bridge".into()) };
    let pwd = std::env::var("PWD").map_err(|_| "Host PWD missing")?;
    let pwd = pwd.trim_end_matches('/');
    let root = pwd.strip_suffix("/work/lathe-run-configurations").ok_or("Unexpected host work layout")?;
    let suffix = if platform == "windows" { ".exe" } else { "" };
    Ok(format!("{root}/installed/lathe-run-configurations/native/{platform}-{arch}/lathe-host-bridge{suffix}"))
}

fn call(op: &str) -> api::Result<(u128, Value)> {
    if !matches!(op, "ping" | "capabilities") && zed::current_platform().0 != zed::Os::Windows {
        return Err("Native window/debug operations are Windows-only in probe.3; use the IDE manually".into());
    }
    let exe = executable()?;
    let start = Instant::now();
    let output = zed::process::Command::new(&exe).args([op]).output();
    let elapsed = start.elapsed().as_millis();
    let output = output.map_err(|e| format!("process={elapsed}ms; {e}; check installer and exact grants"))?;
    if output.stdout.len() > 1024 * 1024 { return Err("Bridge reply too large".into()); }
    let reply: Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("process={elapsed}ms; no valid bridge reply (status {:?}): {e}", output.status))?;
    if reply.get("protocol").and_then(Value::as_u64) != Some(1) || reply.get("version").and_then(Value::as_str) != Some(VERSION) {
        return Err("Bridge protocol/version mismatch; reinstall matching bundle".into());
    }
    let native = reply.get("elapsed_us").and_then(Value::as_u64).unwrap_or_default();
    if output.status != Some(0) || reply.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(format!("process={elapsed}ms; native={native}us; {}", reply.get("error").and_then(Value::as_str).unwrap_or("Bridge operation failed")));
    }
    Ok((elapsed, reply))
}

fn execute(op: &str) -> api::Result<()> {
    let (elapsed, reply) = match call(op) {
        Ok(r) => r,
        Err(e) => { LAST.with(|s| *s.borrow_mut() = e.clone()); return Err(e); }
    };
    let native = reply["elapsed_us"].as_u64().unwrap_or_default();
    let message = if op == "inspect-picker" {
        // Save names only locally. No upload, no document values. Inspect/redact before sharing.
        let name = "probe3-uia.json";
        let dump = serde_json::to_vec_pretty(&reply).map_err(|e| e.to_string())?;
        std::fs::write(name, dump).map_err(|e| e.to_string())?;
        let count = reply["data"]["nodes"].as_array().map(Vec::len).unwrap_or_default();
        format!("process={elapsed}ms; native={native}us; nodes={count}; diagnostic saved to {}/{name}", std::env::var("PWD").unwrap_or_default())
    } else { format!("process={elapsed}ms; native={native}us; {op}: {}", reply["data"]) };
    LAST.with(|s| *s.borrow_mut() = message.clone());
    let _ = api::show_notification(api::NotificationLevel::Info, &message);
    Ok(())
}

pub fn show_panel() -> api::Result<()> {
    match STATE.with(Cell::get) {
        Visibility::Unknown => return Err("Probe: visibility unknown. Manually show and hide the panel first.".into()),
        Visibility::Visible => return report(),
        Visibility::Hidden => {}
    }
    if REQUESTED_AT.with(Cell::get).is_some() { return Err("Probe: prior toggle not acknowledged. Manually show/hide to reset.".into()); }
    ACK_MS.with(|s| s.set(None));
    REQUESTED_AT.with(|s| s.set(Some(Instant::now())));
    // Even a transport error could follow input submission; never retry automatically.
    execute("panel")
}
pub fn open_debug() -> api::Result<()> { execute("debug-picker") }
pub fn inspect_picker() -> api::Result<()> { execute("inspect-picker") }
pub fn publish() -> api::Result<()> {
    let items = [
        api::PickItem { id: "cancel".into(), label: "Cancel".into(), detail: None },
        api::PickItem { id: "publish".into(), label: "Append LatheProbe-C-93E4".into(),
            detail: Some("Default global debug.json only; close its editor first. Backup; no automatic execution.".into()) },
    ];
    if api::quick_pick("Publish fixed test scenario?", &items)?.as_deref() == Some("publish") {
        execute("publish-probe")?;
    }
    Ok(())
}
pub fn startup() -> api::Result<()> { execute("ping") }
pub fn guard() -> api::Result<()> { execute("guard") }
pub fn capabilities() -> api::Result<()> { execute("capabilities") }
