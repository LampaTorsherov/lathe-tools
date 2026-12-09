//! Optional client-local bridge. Aggregate LC is diagnostic, not active-workspace visibility.
use std::cell::{Cell, RefCell};
use std::time::Instant;
use lathe_extension_api as api;
use zed_extension_api as zed;
use serde_json::Value;

const VERSION: &str = env!("CARGO_PKG_VERSION");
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
    let keymap=match call("capabilities") {
        Ok((_,reply))=>{let k=&reply["data"]["keymap"];format!("F9: {}; F10: {} (default keymap declarations)",k["f9"].as_str().unwrap_or("unknown"),k["f10"].as_str().unwrap_or("unknown"))},
        Err(e)=>format!("Keymap check unavailable: {e}"),
    };
    api::show_notification(api::NotificationLevel::Info, &format!("Host bridge: global LC={:?}; shown={}; hidden={}; pending={}; ViewShown ack={ack}\n{keymap}\n{last}",
        STATE.with(Cell::get), SHOWN.with(Cell::get), HIDDEN.with(Cell::get), REQUESTED_AT.with(Cell::get).is_some()))
}

fn executable() -> api::Result<String> {
    // Use the host's actual work path, not WASM target_os or current workspace.
    let (os, arch) = zed::current_platform();
    let platform = match os { zed::Os::Windows => "windows", zed::Os::Linux => "linux", zed::Os::Mac => "macos" };
    let arch = match arch { zed::Architecture::X8664 => "x86_64", zed::Architecture::Aarch64 => "aarch64", zed::Architecture::X86 => return Err("32-bit clients have no bundled host bridge".into()) };
    let pwd = std::env::var("PWD").map_err(|_| "Host PWD missing")?;
    let pwd = pwd.trim_end_matches('/');
    let root = pwd.strip_suffix("/work/lathe-run-configurations").ok_or("Unexpected host work layout")?;
    let suffix = if platform == "windows" { ".exe" } else { "" };
    Ok(format!("{root}/installed/lathe-run-configurations/native/{platform}-{arch}/lathe-host-bridge{suffix}"))
}

// Keep implementation telemetry available to explicit diagnostics, but never
// return it as part of the ordinary error shown by a command or panel event.
fn bridge_failure(op: &str, elapsed: u128, native: Option<u64>, message: String, detail: &str) -> String {
    let native = native.map(|us| format!("; native={us}us")).unwrap_or_default();
    LAST.with(|s| *s.borrow_mut() = format!("{op}: process={elapsed}ms{native}; {message}; {detail}"));
    message
}

fn call(op: &str) -> api::Result<(u128, Value)> {
    let start = Instant::now();
    let exe = executable().map_err(|e| bridge_failure(op, start.elapsed().as_millis(), None,
        "Host bridge unavailable. Check installation.".into(), &e))?;
    let output = zed::process::Command::new(&exe).args([op]).output();
    let elapsed = start.elapsed().as_millis();
    let output = output.map_err(|e| bridge_failure(op, elapsed, None,
        "Could not start host bridge. Check installation and permissions.".into(), &e.to_string()))?;
    // JSON escaping can expand a 512 KiB import snapshot by up to 6x.
    let reply_limit = if op == "import-dialog" { 4 * 1024 * 1024 } else { 1024 * 1024 };
    if output.stdout.len() > reply_limit {
        return Err(bridge_failure(op, elapsed, None, "Bridge reply too large".into(), "Reply size limit exceeded"));
    }
    let reply: Value = serde_json::from_slice(&output.stdout).map_err(|e| bridge_failure(op, elapsed, None,
        "Invalid host bridge reply. Check installation.".into(), &format!("status {:?}: {e}", output.status)))?;
    let native = reply.get("elapsed_us").and_then(Value::as_u64);
    if reply.get("protocol").and_then(Value::as_u64) != Some(1) || reply.get("version").and_then(Value::as_str) != Some(VERSION) {
        return Err(bridge_failure(op, elapsed, native, "Bridge protocol/version mismatch; reinstall matching bundle".into(), "Incompatible protocol/version"));
    }
    if output.status != Some(0) || reply.get("ok").and_then(Value::as_bool) != Some(true) {
        let error = reply.get("error").and_then(Value::as_str).unwrap_or("Bridge operation failed");
        // Preserve the actual error and actionable fallback, not timings or
        // the raw reply. File chooser and publication errors can be important.
        return Err(bridge_failure(op, elapsed, native, error.to_owned(), &format!("status {:?}", output.status)));
    }
    Ok((elapsed, reply))
}

fn execute(op: &str, notify: bool) -> api::Result<()> {
    let (elapsed, reply) = call(op)?;
    let native = reply["elapsed_us"].as_u64().unwrap_or_default();
    let message = format!("process={elapsed}ms; native={native}us; {op}: {}", reply["data"]);
    LAST.with(|s| *s.borrow_mut() = message.clone());
    if notify { let _ = api::show_notification(api::NotificationLevel::Info, &message); }
    Ok(())
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;
    #[test]
    fn ordinary_error_excludes_diagnostic_metadata() {
        let error = bridge_failure("panel", 29, Some(4200), "Window not focused".into(), "status Some(1)");
        assert_eq!(error, "Window not focused");
        let diagnostic = LAST.with(|s| s.borrow().clone());
        assert!(diagnostic.contains("panel: process=29ms; native=4200us"));
        assert!(diagnostic.contains("Window not focused"));
        assert!(diagnostic.contains("status Some(1)"));
    }
}
// A user-selected Toggle is valid independently of aggregate LC and of a
// missing acknowledgement. The native backend still guards the foreground
// process and window. Never issue an automatic second chord.
pub fn toggle_panel() -> api::Result<()> {
    ACK_MS.with(|s| s.set(None));
    REQUESTED_AT.with(|s| s.set(Some(Instant::now())));
    execute("panel", false)
}

fn can_auto_reveal(state: Visibility, pending: bool) -> bool {
    // Hidden means the host last reported zero attached surfaces. This is
    // advisory (events may be delayed), never a proof of current visibility.
    state == Visibility::Hidden && !pending
}

// Only call from explicit external commands/status picker, not from an
// already-visible panel's own buttons. Do not silently skip a reveal when
// some other workspace is holding an attached surface alive.
pub fn reveal_panel() -> api::Result<()> {
    if can_auto_reveal(STATE.with(Cell::get), REQUESTED_AT.with(Cell::get).is_some()) {
        return toggle_panel();
    }
    let choices = [
        api::PickItem { id: "keep".into(), label: "Continue in the visible panel".into(), detail: Some("Keep the current dock state; your changes are preserved".into()) },
        api::PickItem { id: "toggle".into(), label: "Panel is hidden — open it".into(), detail: Some("Send the native Toggle once; use only if the panel is hidden".into()) },
    ];
    if api::quick_pick("Is Run Configurations visible in this project?", &choices)?.as_deref() == Some("toggle") {
        toggle_panel()?;
    }
    Ok(())
}

#[cfg(test)]
mod panel_tests {
    use super::*;
    #[test]
    fn global_visible_does_not_authorize_automatic_toggle() {
        assert!(!can_auto_reveal(Visibility::Visible, false));
        assert!(!can_auto_reveal(Visibility::Unknown, false));
    }
    #[test]
    fn hidden_without_unacknowledged_request_can_reveal() {
        assert!(can_auto_reveal(Visibility::Hidden, false));
        for state in [Visibility::Unknown, Visibility::Visible, Visibility::Hidden] {
            assert!(!can_auto_reveal(state, true));
        }
    }
}
// The only source is the native user-operated file picker; no path argument.
pub fn choose_import_file() -> api::Result<Option<String>> {
    let (_, reply) = call("import-dialog")?;
    import_text(&reply)
}
fn import_text(reply: &Value) -> api::Result<Option<String>> {
    match reply["data"]["cancelled"].as_bool() {
        Some(true) if reply["data"].get("text").is_none() => Ok(None),
        Some(false) => {
            let text = reply["data"]["text"].as_str().ok_or("Import dialog returned no file content")?;
            if text.len() > crate::exchange_ui::MAX_BYTES { return Err("Exchange file exceeds 512 KiB".into()); }
            Ok(Some(text.to_owned()))
        }
        _ => Err("Invalid import dialog reply".into()),
    }
}
#[cfg(test)]
mod import_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn import_reply_requires_explicit_cancel_or_text() {
        assert_eq!(import_text(&json!({"data":{"cancelled":true}})).unwrap(), None);
        assert_eq!(import_text(&json!({"data":{"cancelled":false,"text":"{}"}})).unwrap(), Some("{}".into()));
        for data in [json!({}), json!({"cancelled":false}), json!({"cancelled":true,"text":"{}"}), json!({"cancelled":false,"text":"x".repeat(crate::exchange_ui::MAX_BYTES+1)})] {
            assert!(import_text(&json!({"data":data})).is_err());
        }
    }
}
// The bridge receives only a fixed operation; the destination is chosen in
// its native dialog. Stage a bounded, already validated portable snapshot.
pub fn choose_export_file(text: &str) -> api::Result<Option<String>> {
    use std::{fs, io::Write};
    const PATH: &str = "export-dialog-request.json";
    if text.len() > crate::exchange_ui::MAX_BYTES { return Err("Exchange file exceeds 512 KiB".into()); }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(PATH)
        .map_err(|e| format!("Stage export: {e}; if a prior export was interrupted, remove {PATH} from the runner work directory with Lathe closed"))?;
    let written = file.write_all(text.as_bytes()).and_then(|_| file.flush());
    drop(file);
    let result = match written {
        Ok(()) => call("export-dialog").and_then(|(_, reply)| export_destination(&reply)),
        Err(e) => Err(format!("Stage export: {e}")),
    };
    if let Err(e) = fs::remove_file(PATH) {
        if e.kind() != std::io::ErrorKind::NotFound {
            let _ = api::show_notification(api::NotificationLevel::Warning, "Could not remove temporary export snapshot; remove export-dialog-request.json from the runner work directory with Lathe closed.");
        }
    }
    result
}
fn export_destination(reply: &Value) -> api::Result<Option<String>> {
    let data = &reply["data"];
    match data["cancelled"].as_bool() {
        Some(true) if data.get("path").is_none() => Ok(None),
        Some(false) => {
            let path = data["path"].as_str().ok_or("Save dialog returned no destination")?;
            let b = path.as_bytes();
            let absolute = path.starts_with("//") || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/');
            if !absolute || !path.to_ascii_lowercase().ends_with(".json") || path.chars().any(char::is_control) {
                return Err("Invalid export destination in bridge reply".into());
            }
            Ok(Some(path.to_owned()))
        }
        _ => Err("Invalid export dialog reply".into()),
    }
}
#[cfg(test)]
mod export_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn explicit_cancel_or_absolute_json_destination() {
        assert_eq!(export_destination(&json!({"data":{"cancelled":true}})).unwrap(), None);
        let path = "C:/Users/Test/配置 test.JSON";
        assert_eq!(export_destination(&json!({"data":{"cancelled":false,"path":path}})).unwrap(), Some(path.into()));
        for data in [json!({}), json!({"cancelled":false}), json!({"cancelled":true,"path":path}), json!({"cancelled":false,"path":"relative.json"}), json!({"cancelled":false,"path":"C:/file.txt"})] {
            assert!(export_destination(&json!({"data":data})).is_err());
        }
    }
}
pub fn open_debug() -> api::Result<()> { execute("debug-picker", false) }
pub fn publish(scenario: &Value) -> api::Result<bool> {
    use std::{fs, io::Write};
    const PATH: &str = "debug-publish-request.json";
    const TEMP: &str = "debug-publish-request.tmp";
    let bytes = serde_json::to_vec(scenario).map_err(|e| e.to_string())?;
    if bytes.len() > 32768 { return Err("Native scenario exceeds 32 KiB".into()); }
    let write = (|| -> std::io::Result<()> { let mut f = fs::File::create(TEMP)?; f.write_all(&bytes)?; f.flush()?; drop(f); fs::rename(TEMP,PATH) })();
    if let Err(e) = write { let _ = fs::remove_file(TEMP); return Err(format!("Stage debug scenario: {e}")); }
    let result = call("publish");
    let _ = fs::remove_file(PATH);
    let (elapsed, reply) = result?;
    if reply["data"]["label"] != scenario["label"] { return Err("Native publisher returned a different scenario identity".into()); }
    let changed = publication_changed(&reply)?;
    LAST.with(|s| *s.borrow_mut() = format!("publish process={elapsed}ms; changed={changed}; removed={}; reload_grace_ms={}", reply["data"]["removed"], reply["data"]["reload_grace_ms"]));
    Ok(changed)
}
// This acknowledges the disk publication and the grace period only, not a
// native inventory reload. Reject an old/mixed 0.6.0 bundle rather than
// silently opening too early with a predecessor bridge.
fn publication_changed(reply: &Value) -> api::Result<bool> {
    let changed = reply["data"]["changed"].as_bool().ok_or("Native publisher did not report whether debug.json changed")?;
    let expected_grace_ms = if changed { 200 } else { 0 };
    if reply["data"]["reload_grace_ms"].as_u64() != Some(expected_grace_ms) {
        return Err("Publication returned without the expected reload grace period; reinstall the matching Run Configurations bundle. If already published, open the exact scenario manually with Ctrl+Alt+Shift+F10.".into());
    }
    Ok(changed)
}
#[cfg(test)]
mod publication_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn publisher_acknowledgement_is_explicit() {
        assert_eq!(publication_changed(&json!({"data":{"changed":true,"reload_grace_ms":200}})).unwrap(), true);
        assert_eq!(publication_changed(&json!({"data":{"changed":false,"reload_grace_ms":0}})).unwrap(), false);
        for invalid in [json!({}), json!({"changed":"false","reload_grace_ms":0}),
            json!({"changed":true}), json!({"changed":false}),
            json!({"changed":true,"reload_grace_ms":0}),
            json!({"changed":false,"reload_grace_ms":200}),
            json!({"changed":true,"reload_grace_ms":"200"})] {
            assert!(publication_changed(&json!({"data":invalid})).is_err());
        }
    }
}
pub fn startup() -> api::Result<()> { execute("ping", true) }
pub fn capabilities() -> api::Result<()> { execute("capabilities", true) }

// Explicit, reviewed cleanup of verified generated revisions only.
pub fn cleanup_debug() -> api::Result<()> {
    use std::fs;
    crate::ui::ensure_no_draft()?;
    let (_,reply)=call("cleanup-list")?;
    let labels:Vec<String>=serde_json::from_value(reply["data"]["labels"].clone()).map_err(|e|e.to_string())?;
    if labels.is_empty(){return api::show_notification(api::NotificationLevel::Info,"No generated scenarios to remove.");}
    // List exact revisions; removing all is an explicit choice followed by confirmation.
    let mut items=vec![api::PickItem{id:"all".into(),label:format!("Remove all {} generated revisions",labels.len()),detail:Some("Only matching, unchanged scenario definitions".into())}];
    items.extend(labels.iter().enumerate().map(|(i,l)|api::PickItem{id:i.to_string(),label:l.clone(),detail:Some("Remove this generated revision from global debug.json".into())}));
    let Some(chosen)=api::quick_pick("Clean generated debug: stop debugging and close debug.json first",&items)? else{return Ok(());};
    let selected=if chosen=="all" {labels} else {vec![labels.get(chosen.parse::<usize>().map_err(|_|"Invalid cleanup selection")?).ok_or("Invalid cleanup selection")?.clone()]};
    let confirm=[api::PickItem{id:"cancel".into(),label:"Cancel".into(),detail:None},api::PickItem{id:"remove".into(),label:format!("Remove {} generated scenario(s)",selected.len()),detail:if selected.len()==1{Some(selected[0].clone())}else{Some("Remove only the exact revisions listed in the previous picker".into())}}];
    if api::quick_pick("Remove from global debug.json? Backup retained.",&confirm)?.as_deref()!=Some("remove"){return Ok(());}
    const PATH:&str="debug-cleanup-request.json";
    let data=serde_json::to_vec(&selected).map_err(|e|e.to_string())?;
    fs::write(PATH,data).map_err(|e|e.to_string())?;
    let result=call("cleanup");let _=fs::remove_file(PATH);let (_,reply)=result?;
    api::show_notification(api::NotificationLevel::Info,&format!("Removed {} debug scenario(s).",reply["data"]["removed"]))
}
