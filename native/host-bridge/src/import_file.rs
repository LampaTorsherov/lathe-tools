//! Read-only, bounded snapshot of a file explicitly selected by the user.
//! No path can be supplied over the native CLI or by a WASM request file.
use crate::Result;
use std::{fs::File, io::Read, path::Path};

const MAX_BYTES: usize = 512 * 1024;

pub(crate) fn read_selected(path: &Path) -> Result<String> {
    if !path.is_absolute() || !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        return Err("Select a JSON exchange file".into());
    }
    let file = File::open(path).map_err(|e| format!("Open selected file: {e}"))?;
    let meta = file.metadata().map_err(|e| format!("Inspect selected file: {e}"))?;
    if !meta.is_file() || meta.len() > MAX_BYTES as u64 { return Err("Select a regular JSON file up to 512 KiB".into()); }
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes).map_err(|e| format!("Read selected file: {e}"))?;
    decode(bytes)
}

fn decode(bytes: Vec<u8>) -> Result<String> {
    if bytes.len() > MAX_BYTES { return Err("Exchange file exceeds 512 KiB".into()); }
    let text = String::from_utf8(bytes).map_err(|_| "Exchange file must be UTF-8")?;
    // Limit this bridge to exchange-shaped JSON, not generic file transfer.
    // WASM still runs the complete strict schema/entry validation and review.
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "Invalid exchange JSON")?;
    if !matches!(value.get("schema").and_then(|v| v.as_u64()), Some(1)) || !value.get("profiles").is_some_and(|v| v.is_array()) {
        return Err("Select a Run Configurations exchange JSON file".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_is_bounded_and_exchange_shaped() {
        let text = "\u{feff}{\"schema\":1,\"profiles\":[]}";
        assert_eq!(decode(text.as_bytes().to_vec()).unwrap(), text);
        for bytes in [vec![0xff], vec![b' '; MAX_BYTES + 1], b"{}".to_vec(), b"{\"schema\":2,\"profiles\":[]}".to_vec(), b"{\"schema\":1,\"tasks\":[]}".to_vec()] {
            assert!(decode(bytes).is_err());
        }
    }
    #[test]
    fn non_json_and_relative_paths_are_rejected_before_io() {
        assert!(read_selected(Path::new("relative.json")).is_err());
        assert!(read_selected(Path::new("relative.txt")).is_err());
    }
}
