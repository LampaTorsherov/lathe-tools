//! Temporary single-window Windows diagnostic; not production automation.
use std::cell::{Cell, RefCell};
use std::time::Instant;
use lathe_extension_api as api;
use zed_extension_api as zed;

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
    // Do not retry an uncertain toggle automatically. A manual lifecycle
    // transition is the recovery mechanism in this single-window probe.
    REQUESTED_AT.with(|s| s.set(None));
}

pub fn report() -> api::Result<()> {
    let ack = ACK_MS.with(Cell::get).map(|ms| format!("{ms}ms")).unwrap_or_else(|| "n/a".into());
    let last = LAST.with(|s| s.borrow().clone());
    let message = format!("Probe: {:?}; shown={}; hidden={}; pending={}; ViewShown ack={ack}\n{last}",
        STATE.with(Cell::get), SHOWN.with(Cell::get), HIDDEN.with(Cell::get), REQUESTED_AT.with(Cell::get).is_some());
    api::show_notification(api::NotificationLevel::Info, &message)
}

fn send(script: &str) -> api::Result<()> {
    // Fixed scripts, exact capabilities; no user or profile input.
    let script = script.replace("\r\n", "\n");
    let start = Instant::now();
    let output = zed::process::Command::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script.as_str()])
        .output();
    let elapsed = start.elapsed().as_millis();
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            LAST.with(|s| *s.borrow_mut() = format!("process={elapsed}ms; host error: {error}"));
            return Err(error);
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = format!("process={elapsed}ms; {}", stdout.trim());
    LAST.with(|s| *s.borrow_mut() = message.clone());
    if output.status != Some(0) {
        return Err(format!("Probe failed ({:?}); {message}\n{}", output.status, stderr.trim()));
    }
    // Diagnostic toast, not an assertion that the native action completed.
    let _ = api::show_notification(api::NotificationLevel::Info, &message);
    Ok(())
}

fn show_panel_using(script: &str) -> api::Result<()> {
    match STATE.with(Cell::get) {
        Visibility::Unknown => return Err("Probe: visibility unknown. Manually show and hide the panel first.".into()),
        Visibility::Visible => return report(),
        Visibility::Hidden => {}
    }
    if REQUESTED_AT.with(Cell::get).is_some() {
        return Err("Probe: previous toggle not acknowledged. Manually show/hide the panel to reset.".into());
    }
    ACK_MS.with(|s| s.set(None));
    REQUESTED_AT.with(|s| s.set(Some(Instant::now())));
    // On an error the input may already have been submitted. No retry/fallback
    // until an actual lifecycle transition resets this request.
    send(script)
}

pub fn show_panel() -> api::Result<()> {
    show_panel_using(include_str!("probe_panel.ps1"))
}

pub fn show_panel_lean() -> api::Result<()> {
    show_panel_using(include_str!("probe_panel_lean.ps1"))
}

pub fn open_debug() -> api::Result<()> {
    send(include_str!("probe_debug.ps1"))
}

pub fn debug_a() -> api::Result<()> {
    send(include_str!("probe_debug_a.ps1"))
}

pub fn debug_b() -> api::Result<()> {
    send(include_str!("probe_debug_b.ps1"))
}

pub fn startup() -> api::Result<()> {
    send(include_str!("probe_startup.ps1"))
}
