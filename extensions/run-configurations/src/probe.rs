//! Temporary single-window Windows diagnostic; not production automation.
use std::cell::Cell;
use lathe_extension_api as api;
use zed_extension_api as zed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Visibility { Unknown, Visible, Hidden }

thread_local! {
    static STATE: Cell<Visibility> = const { Cell::new(Visibility::Unknown) };
    static SHOWN: Cell<u32> = const { Cell::new(0) };
    static HIDDEN: Cell<u32> = const { Cell::new(0) };
    static REQUESTED: Cell<bool> = const { Cell::new(false) };
}

pub fn shown() {
    STATE.with(|s| s.set(Visibility::Visible));
    SHOWN.with(|s| s.set(s.get().saturating_add(1)));
    REQUESTED.with(|s| s.set(false));
}

pub fn hidden() {
    STATE.with(|s| s.set(Visibility::Hidden));
    HIDDEN.with(|s| s.set(s.get().saturating_add(1)));
    REQUESTED.with(|s| s.set(false));
}

pub fn report() -> api::Result<()> {
    let message = format!("Probe: {:?}; shown={}; hidden={}; toggle requested={}",
        STATE.with(Cell::get), SHOWN.with(Cell::get), HIDDEN.with(Cell::get), REQUESTED.with(Cell::get));
    api::show_notification(api::NotificationLevel::Info, &message)
}

fn send(script: &str) -> api::Result<()> {
    // These scripts and arguments are fixed in the manifest, not user/profile input.
    let script = script.replace("\r\n", "\n");
    let output = zed::process::Command::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script.as_str()])
        .output()?;
    if output.status != Some(0) {
        return Err(format!("Hotkey probe failed ({:?}): {}", output.status,
            String::from_utf8_lossy(&output.stderr)));
    }
    Ok(())
}

pub fn show_panel() -> api::Result<()> {
    match STATE.with(Cell::get) {
        Visibility::Unknown => return Err("Probe: visibility unknown. Manually show and hide the panel first.".into()),
        Visibility::Visible => return report(),
        Visibility::Hidden => {}
    }
    if REQUESTED.with(Cell::get) {
        return Err("Probe: previous toggle not acknowledged. Manually show/hide the panel to reset.".into());
    }
    REQUESTED.with(|s| s.set(true));
    if let Err(error) = send(include_str!("probe_panel.ps1")) {
        REQUESTED.with(|s| s.set(false));
        return Err(error);
    }
    // A successful process result is not proof of panel visibility.
    // ViewShown is delivered after this callback returns.
    Ok(())
}

pub fn open_debug() -> api::Result<()> {
    send(include_str!("probe_debug.ps1"))
}
