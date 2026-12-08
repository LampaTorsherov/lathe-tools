//! Project execution stays with native tasks/debugger, never with the client bridge.
use crate::profiles::{Profile, Reveal, Chain};
use lathe_extension_api as api;
use serde_json::{Value, json};

fn task(p: &Profile, suffix: &str, command: String, args: Vec<String>) -> api::TaskSpec {
    api::TaskSpec { label: format!("{} {suffix}", p.terminal_label()), command, args,
        cwd: p.cwd.clone(), env: p.env.clone().into_iter().collect(),
        reveal: match p.reveal { Reveal::Always => api::TaskReveal::Always, Reveal::NoFocus => api::TaskReveal::NoFocus, Reveal::Never => api::TaskReveal::Never } }
}

pub fn build(p: &Profile) -> api::Result<()> {
    p.validate()?;
    let b = p.build.as_ref().ok_or("No build configured")?;
    api::spawn_task(&task(p, "Build", b.command.clone(), b.args.clone()))
}

// POSIX shell argv quoting, including empty strings, whitespace and single quotes.
fn sh_quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\"'\"'")) }
fn sh_cmd(cmd: &str, args: &[String]) -> String {
    std::iter::once(cmd).chain(args.iter().map(String::as_str)).map(sh_quote).collect::<Vec<_>>().join(" ")
}

// CRT-compatible Windows argv encoding for ProcessStartInfo.Arguments. This is
// deliberately for native executables, not cmd/bat scripts. Users can choose a
// shell as their executable for shell-specific semantics.
fn win_arg(s: &str) -> String {
    let mut result = String::from("\"");
    let mut slash = 0;
    for c in s.chars() {
        if c == '\\' { slash += 1; continue; }
        if c == '"' { result.extend(std::iter::repeat_n('\\', slash * 2 + 1)); }
        else { result.extend(std::iter::repeat_n('\\', slash)); }
        slash = 0;
        result.push(c);
    }
    result.extend(std::iter::repeat_n('\\', slash * 2));
    result.push('"'); result
}
fn ps_literal(s: &str) -> String { format!("[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}'))", b64(s.as_bytes())) }
fn ps_step(cmd: &str, args: &[String]) -> String {
    let args = args.iter().map(|a| win_arg(a)).collect::<Vec<_>>().join(" ");
    format!("$i=New-Object System.Diagnostics.ProcessStartInfo; $i.FileName={}; $i.Arguments={}; $i.UseShellExecute=$false; $i.WorkingDirectory=[Environment]::CurrentDirectory; $p=[Diagnostics.Process]::Start($i); $p.WaitForExit(); $n=$p.ExitCode; $p.Dispose(); if($n -ne 0){{exit $n}}; ", ps_literal(cmd), ps_literal(&args))
}
fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[((n >> 18) & 63) as usize] as char); out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}
fn run_spec(p: &Profile) -> Result<(String, Vec<String>), String> {
    if !p.can_run() { return Err("No run executable configured".into()); }
    match p.chain {
        Chain::Separate => Ok((p.command.clone(), p.args.clone())),
        Chain::Posix => {
            let b = p.build.as_ref().ok_or("No build configured")?;
            // Explicit target shell, not derived from client OS. No execution
            // on a client sidecar, no race between two terminal tasks.
            // Reject leading '-' names to avoid exec option interpretation.
            if b.command.starts_with('-') || p.command.starts_with('-') { return Err("Invalid executable for POSIX chaining".into()); }
            Ok(("sh".into(), vec!["-c".into(), format!("{} && exec {}", sh_cmd(&b.command, &b.args), sh_cmd(&p.command, &p.args))]))
        }
        Chain::Windows => {
            let b = p.build.as_ref().ok_or("No build configured")?;
            let script = format!("$ErrorActionPreference='Stop'; {}{}exit 0", ps_step(&b.command,&b.args), ps_step(&p.command,&p.args));
            let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let encoded = b64(&bytes);
            if encoded.len() > 24000 { return Err("Windows chain too long; use a project script".into()); }
            Ok(("powershell.exe".into(), vec!["-NoLogo".into(), "-NoProfile".into(), "-NonInteractive".into(), "-EncodedCommand".into(), encoded]))
        }
    }
}
pub fn run(p: &Profile) -> api::Result<()> {
    p.validate()?;
    let (cmd,args) = run_spec(p)?;
    api::spawn_task(&task(p,"Run",cmd,args))
}

// Immutable content-based revision. An exact label collision with different
// content is refused by the publisher; historical names never get overwritten.
fn revision(bytes: &[u8]) -> u64 { bytes.iter().fold(0xcbf29ce484222325u64, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)) }
pub fn scenario(p: &Profile) -> api::Result<Value> {
    p.validate()?;
    let d = p.debug.as_ref().ok_or("No debug configuration")?;
    let mut v = serde_json::Map::new();
    v.insert("adapter".into(), json!(d.adapter));
    v.insert("request".into(), json!(d.request));
    if !d.program.is_empty() { v.insert("program".into(), json!(d.program)); }
    if !d.args.is_empty() { v.insert("args".into(), json!(d.args)); }
    if !d.mode.is_empty() { v.insert("mode".into(), json!(d.mode)); }
    if let Some(cwd) = &p.cwd { v.insert("cwd".into(), json!(cwd)); }
    if !p.env.is_empty() { v.insert("env".into(), json!(p.env)); }
    if d.before_launch {
        let b = p.build.as_ref().ok_or("No build configured")?;
        let mut build = json!({"command": b.command, "args": b.args});
        if let Some(cwd) = &p.cwd { build["cwd"] = json!(cwd); }
        if !p.env.is_empty() { build["env"] = json!(p.env); }
        v.insert("build".into(),build);
    }
    for (k,val) in &d.options { v.insert(k.clone(), val.clone()); }
    let bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
    let label = format!("LT-{}-{:016x} {}", p.id, revision(&bytes), p.label);
    v.insert("label".into(),json!(label));
    Ok(Value::Object(v))
}

pub fn debug(p: &Profile) -> api::Result<()> {
    let scenario = scenario(p)?;
    let label = scenario["label"].as_str().ok_or("Missing scenario label")?.to_string();
    // Explicit publication and a final native picker selection. Never auto
    // type or confirm an unverified native result. Preserve user configs.
    let items = [api::PickItem { id:"publish".into(), label:"Publish & open native Debug Picker".into(), detail:Some(label.clone()) },
        api::PickItem { id:"export".into(), label:"Export native debug JSON instead".into(), detail:Some("Manual merge into global debug.json".into()) },
        api::PickItem { id:"cancel".into(), label:"Cancel".into(), detail:None }];
    let title = if !p.env.is_empty() || p.debug.as_ref().is_some_and(|d| !d.options.is_empty()) { "Debug: writes env/adapter options in plaintext. Close global debug.json first." } else { "Debug: close global debug.json before publishing" };
    match api::quick_pick(title, &items)?.as_deref() {
        Some("publish") => {
            // Check the snapshot after the confirmation; never publish stale data.
            if crate::storage::load()?.get(p.id)? != p { return Err("Profile changed; reopen Debug".into()); }
            crate::host::publish(&scenario)?;
            // Store a short status message as well as a notification so a manual
            // fallback can find the exact immutable label.
            crate::ui::notice(format!("Published. In native Debug Picker select: {label}"));
            let _ = api::show_notification(api::NotificationLevel::Info, &format!("Select this exact scenario in native Debug Picker: {label}"));
            if let Err(e) = crate::host::open_debug() {
                let _ = api::show_notification(api::NotificationLevel::Warning, &format!("Published {label}. Open native Debug Picker manually (Ctrl+Alt+Shift+F10). {e}"));
            }
            Ok(())
        },
        Some("export") => {
            let text = serde_json::to_string_pretty(&vec![scenario]).map_err(|e| e.to_string())?;
            let name = crate::exchange_ui::write_export("native-debug-export", &text)?;
            crate::ui::exported(name.clone());
            let _ = api::show_notification(api::NotificationLevel::Info,&format!("Exported {name}; open the last export in a local window and merge manually."));
            Ok(())
        },
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{BuildSpec, DebugSpec};
    fn profile() -> Profile { let mut p = Profile::blank(); p.id=1; p.label="A".into(); p.command="app".into(); p.build=Some(BuildSpec{command:"build".into(),args:vec!["a b".into()]}); p.debug=Some(DebugSpec{adapter:"Delve".into(),program:"./out".into(),mode:"exec".into(),before_launch:true,..Default::default()}); p }
    #[test] fn chain_is_one_task_and_has_exit_gate() { let mut p=profile(); p.chain=Chain::Posix; let (cmd,args)=run_spec(&p).unwrap(); assert_eq!(cmd,"sh"); assert_eq!(args[1],"'build' 'a b' && exec 'app'"); assert_eq!(sh_quote("a'b"),"'a'\"'\"'b'"); }
    #[test] fn windows_encoding() { assert_eq!(win_arg(""),"\"\""); assert_eq!(win_arg("a\\"),"\"a\\\\\""); assert_eq!(b64(b"abc"),"YWJj"); assert_eq!(b64(b"a"),"YQ=="); assert!(ps_step("a'b",&[]).contains("YSdi")); }
    #[test] fn native_scenario_is_stable_and_changes_with_revision() { let mut p=profile(); let a=scenario(&p).unwrap(); assert_eq!(a["build"]["command"],"build"); assert_eq!(a,scenario(&p).unwrap()); p.debug.as_mut().unwrap().args.push("other".into()); let b=scenario(&p).unwrap(); assert_ne!(a["label"],b["label"]); }
}
