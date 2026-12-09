//! Narrow, one-shot client-local host bridge. No shell, arbitrary key or path arguments.
mod publisher;
mod keymap;
#[cfg(any(windows, test))]
mod import_file;
#[cfg(any(windows, test))]
mod export_file;
#[cfg(windows)]
mod windows_host;
#[cfg(target_os="linux")]
mod linux_host;
#[cfg(target_os="macos")]
mod macos_host;

use serde_json::{Value, json};
use std::time::Instant;

const PROTOCOL: u32 = 1;
type Result<T> = std::result::Result<T, String>;

fn dispatch(args: &[String]) -> Result<Value> {
    let [op] = args else { return Err("Expected exactly one fixed operation".into()); };
    match op.as_str() {
        "ping" => Ok(json!({"pong": true})),
        "capabilities" => Ok(json!({"os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "hotkeys": cfg!(windows) || cfg!(target_os="macos") || (cfg!(target_os="linux") && std::env::var_os("DISPLAY").is_some() && std::env::var_os("WAYLAND_DISPLAY").is_none()), "publish": true,
            "addressed_debug": false, "import_dialog": cfg!(windows), "export_dialog": cfg!(windows), "keymap": keymap::diagnostics()})),
        "keymap-check" => keymap::check(),
        "keymap-install" => keymap::install(),
        "publish" => publisher::publish(),
        "cleanup-list" => publisher::cleanup_list(),
        "cleanup" => publisher::cleanup(),
        "import-dialog" | "export-dialog" => {
            #[cfg(windows)]
            { windows_host::dispatch(op) }
            #[cfg(not(windows))]
            { Err("Native file chooser is currently available on Windows only".into()) }
        }
        "guard" | "panel" | "debug-picker" => {
            #[cfg(windows)]
            { windows_host::dispatch(op) }
            #[cfg(target_os="linux")]
            { linux_host::dispatch(op) }
            #[cfg(target_os="macos")]
            { macos_host::dispatch(op) }
            #[cfg(not(any(windows,target_os="linux",target_os="macos")))]
            { Err("Unsupported client; use native actions manually".into()) }
        }
        _ => Err("Unknown operation".into()),
    }
}

fn main() {
    let start = Instant::now();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = dispatch(&args);
    let (ok, data, error) = match result {
        Ok(data) => (true, data, Value::Null),
        Err(error) => (false, Value::Null, json!(error)),
    };
    println!("{}", json!({"protocol": PROTOCOL, "version": env!("CARGO_PKG_VERSION"),
        "ok": ok, "elapsed_us": start.elapsed().as_micros() as u64, "data": data, "error": error}));
    if !ok { std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn narrow_dispatch() {
        assert!(dispatch(&["ping".into()]).is_ok());
        assert!(dispatch(&["ping".into(), "extra".into()]).is_err());
        assert!(dispatch(&["send-keys".into()]).is_err());
        assert!(dispatch(&["exec".into()]).is_err());
        assert!(dispatch(&["import-dialog".into(), "arbitrary.json".into()]).is_err());
        assert!(dispatch(&["export-dialog".into(), "arbitrary.json".into()]).is_err());
    }
}
