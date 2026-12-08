//! Narrow, one-shot client-local host bridge. No shell, arbitrary key or path arguments.
mod publisher;
#[cfg(windows)]
mod windows_host;

use serde_json::{Value, json};
use std::time::Instant;

const PROTOCOL: u32 = 1;
type Result<T> = std::result::Result<T, String>;

fn dispatch(args: &[String]) -> Result<Value> {
    let [op] = args else { return Err("Expected exactly one fixed operation".into()); };
    match op.as_str() {
        "ping" => Ok(json!({"pong": true})),
        "capabilities" => Ok(json!({"os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "hotkeys": cfg!(windows), "uia_inspection": cfg!(windows), "publish_probe": cfg!(windows),
            "addressed_debug": false})),
        "guard" | "panel" | "debug-picker" | "inspect-picker" | "publish-probe" => {
            #[cfg(windows)]
            { windows_host::dispatch(op) }
            #[cfg(not(windows))]
            { Err("This client backend is not implemented in probe.3; use the native IDE action manually".into()) }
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
    }
}
