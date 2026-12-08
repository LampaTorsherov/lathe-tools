//! Additive immutable debug scenario publication. Preserve existing JSONC bytes.
use crate::Result;
use serde_json::{Value, json};


const MAX_BYTES: usize = 2 * 1024 * 1024;

// Mask comments and trailing commas with spaces without changing offsets. Strings
// and escapes are tracked; serde_json checks the remaining JSON syntax.
fn normalize(input: &str) -> Result<(String, usize, bool)> {
    let b = input.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    let mut string = false;
    while i < b.len() {
        if string {
            match b[i] {
                b'\\' => { i += 2; continue; }
                b'"' => string = false,
                _ => {}
            }
        } else if b[i] == b'"' { string = true; }
        else if b[i..].starts_with(b"//") {
            while i < b.len() && !matches!(b[i], b'\r' | b'\n') { out[i] = b' '; i += 1; }
            continue;
        } else if b[i..].starts_with(b"/*") {
            out[i] = b' '; out[i+1] = b' '; i += 2;
            while i+1 < b.len() && !b[i..].starts_with(b"*/") {
                if !matches!(b[i], b'\r' | b'\n') { out[i] = b' '; } i += 1;
            }
            if i+1 >= b.len() { return Err("Unterminated block comment".into()); }
            out[i] = b' '; out[i+1] = b' '; i += 2; continue;
        }
        i += 1;
    }
    let end = out.iter().rposition(|c| !c.is_ascii_whitespace()).ok_or("Empty debug.json")?;
    if out[end] != b']' { return Err("Expected a top-level debug array".into()); }
    let trailing = out[..end].iter().rfind(|c| !c.is_ascii_whitespace()) == Some(&b',');
    // Mask a trailing comma only when outside a string and followed by a close token.
    string = false; i = 0;
    while i < out.len() {
        if string {
            match out[i] { b'\\' => { i += 2; continue; }, b'"' => string = false, _ => {} }
        } else if out[i] == b'"' { string = true; }
        else if out[i] == b',' {
            if let Some(next) = out[i+1..].iter().find(|c| !c.is_ascii_whitespace()) {
                if matches!(*next, b']' | b'}') {
                    // Reject [,] / {,} rather than turning a malformed empty container into a valid one.
                    let prev = out[..i].iter().rfind(|c| !c.is_ascii_whitespace());
                    if matches!(prev.copied(), Some(b'[' | b'{' | b',')) { return Err("Invalid trailing comma".into()); }
                    out[i] = b' ';
                }
            }
        }
        i += 1;
    }
    Ok((String::from_utf8(out).map_err(|e| e.to_string())?, end, trailing))
}

fn append(input: &str, scenario: &Value) -> Result<Option<String>> {
    if input.len() > MAX_BYTES { return Err("debug.json too large".into()); }
    let (clean, end, trailing) = normalize(input)?;
    let old: Vec<Value> = serde_json::from_str(&clean).map_err(|e| format!("Unsupported or invalid debug.json: {e}"))?;
    if old.iter().any(|v| !v.is_object()) { return Err("Expected an array of scenario objects".into()); }
    let label = scenario.get("label").and_then(Value::as_str).ok_or("Missing scenario label")?;
    let matches: Vec<_> = old.iter().filter(|v| v.get("label").and_then(Value::as_str) == Some(label)).collect();
    if !matches.is_empty() {
        if matches.len() == 1 && matches[0] == scenario { return Ok(None); }
        return Err("Scenario label already exists with different content or duplicates; refusing overwrite".into());
    }
    let entry = serde_json::to_string_pretty(scenario).map_err(|e| e.to_string())?;
    let sep = if old.is_empty() || trailing { "" } else { ",\n" };
    let updated = format!("{}\n{sep}{entry}\n{}", &input[..end], &input[end..]);
    if updated.len() > MAX_BYTES { return Err("Resulting debug.json exceeds size limit".into()); }
    let (check, _, _) = normalize(&updated)?;
    let actual: Vec<Value> = serde_json::from_str(&check).map_err(|e| e.to_string())?;
    let mut expected = old; expected.push(scenario.clone());
    if actual != expected { return Err("Post-merge verification failed".into()); }
    Ok(Some(updated))
}

// The request and target are fixed locations. Resolve the real default Lathe
// data directory, not arbitrary paths supplied by the request or CLI.
fn roots() -> Result<(std::path::PathBuf, std::path::PathBuf)> {
    use std::{path::PathBuf, env};
    let path = |name: &str| env::var_os(name).filter(|s| !s.is_empty()).map(PathBuf::from).ok_or_else(|| format!("{name} unavailable"));
    #[cfg(windows)] let (data, config) = (path("LOCALAPPDATA")?.join("Lathe"), path("APPDATA")?.join("Lathe"));
    #[cfg(target_os="linux")] let (data, config) = {
        let home = path("HOME")?;
        let data = if let Ok(p)=path("FLATPAK_XDG_DATA_HOME") { p.join("lathe") } else { path("XDG_DATA_HOME").ok().filter(|p|p.is_absolute()).unwrap_or_else(||home.join(".local/share")).join("lathe-data") };
        let config = path("FLATPAK_XDG_CONFIG_HOME").or_else(|_|path("XDG_CONFIG_HOME")).ok().filter(|p|p.is_absolute()).unwrap_or_else(||home.join(".config")).join("lathe");
        (data,config)
    };
    #[cfg(target_os="macos")] let (data,config) = {let home=path("HOME")?;(home.join("Library/Application Support/Lathe"),home.join(".config/lathe"))};
    if !data.is_absolute() || !config.is_absolute() { return Err("Lathe standard paths are not absolute".into()); }
    Ok((data.join("extensions"),config))
}
fn read_limited(path: &std::path::Path, max: usize) -> Result<String> {
    use std::{fs,io::Read};
    if !fs::symlink_metadata(path).map_err(|e|format!("{}: {e}",path.display()))?.file_type().is_file() { return Err("Expected a regular file, not a symlink".into()); }
    let f=fs::File::open(path).map_err(|e|e.to_string())?;
    let mut s=String::new();f.take(max as u64+1).read_to_string(&mut s).map_err(|e|e.to_string())?;
    if s.len()>max { return Err("File exceeds size limit".into()); }
    Ok(s)
}
fn staged_scenario(text:&str)->Result<Value>{
    let v:Value=serde_json::from_str(text).map_err(|e|e.to_string())?;
    let label=v.get("label").and_then(Value::as_str).ok_or("Missing label")?;
    if !label.starts_with("LT-") || label.chars().count()>128 || label.chars().any(char::is_control) { return Err("Invalid managed scenario identity".into()); }
    if v.get("adapter").and_then(Value::as_str).is_none_or(|a|a.trim().is_empty()) || !matches!(v.get("request").and_then(Value::as_str),Some("launch"|"attach")) { return Err("Invalid adapter or request".into()); }
    Ok(v)
}
pub fn publish() -> Result<Value> {
    use std::{fs::{self, OpenOptions}, io::Write, time::{SystemTime, UNIX_EPOCH}};
    let (root,config)=roots()?;
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let installed=root.join("installed/lathe-run-configurations/native");
    let installed=fs::canonicalize(installed).map_err(|e|format!("Expected standard installation: {e}"))?;
    let exe=fs::canonicalize(exe).map_err(|e|e.to_string())?;
    if exe.parent().and_then(|p|p.parent())!=Some(installed.as_path()) { return Err("Nonstandard Lathe data directory; export and merge manually".into()); }
    let request=root.join("work/lathe-run-configurations/debug-publish-request.json");
    let scenario=staged_scenario(&read_limited(&request,32768)?)?;
    let label=scenario["label"].as_str().ok_or("Missing label")?;
    // Existing global file only. Native Open Debug Tasks can create it.
    let path=config.join("debug.json");
    let metadata=fs::symlink_metadata(&path).map_err(|e|format!("{}: {e}; open global debug.json using native Open Debug Tasks first",path.display()))?;
    if !metadata.file_type().is_file(){return Err("Global debug.json is not a regular file".into());}
    let read=||read_limited(&path,MAX_BYTES);
    let original=read()?;
    let Some(updated) = append(&original, &scenario)? else {
        return Ok(json!({"path":path,"label":label,"changed":false}));
    };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let suffix = format!("{}.{}", std::process::id(), stamp);
    let backup = path.with_file_name(format!("debug.json.lathe-tools-{suffix}.bak"));
    let temp = path.with_file_name(format!("debug.json.lathe-tools-{suffix}.tmp"));
    fn write_new(path: &std::path::Path, contents: &str, permissions: fs::Permissions) -> Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
        f.set_permissions(permissions).map_err(|e| e.to_string())?;
        f.write_all(contents.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }
    write_new(&backup, &original, metadata.permissions())?;
    let replace = (|| {
        write_new(&temp, &updated, metadata.permissions())?;
        // Optimistic comparison, not a cross-editor transaction. Close debug.json before testing.
        if read()? != original { return Err("debug.json changed during publication; no replacement performed".into()); }
        fs::rename(&temp, &path).map_err(|e| format!("Atomic replacement failed: {e}"))?;
        Ok::<(), String>(())
    })();
    if replace.is_err() { let _ = fs::remove_file(&temp); }
    replace?;
    Ok(json!({"path":path,"backup":backup,"label":label,"changed":true}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scenario() -> Value { json!({"label": "LT-1-test", "program": "test"}) }
    #[test]
    fn preserves_jsonc_and_existing_values() {
        let src = "[ // keep this\n {\"label\":\"A\",\"program\":\"http://a/*b*/\",}, // trailing\n] // eof\n";
        let result = append(src, &scenario()).unwrap().unwrap();
        assert!(result.starts_with(&src[..src.rfind(']').unwrap()]));
        assert!(result.ends_with("] // eof\n"));
        assert_eq!(append(&result, &scenario()).unwrap(), None);
    }
    #[test]
    fn handles_empty_and_no_trailing_comma() {
        for input in ["[]", "[/* hi */]", "[{\"label\":\"A\"} // tail\n]"] {
            let updated = append(input, &scenario()).unwrap().unwrap();
            assert_eq!(append(&updated, &scenario()).unwrap(), None);
        }
    }
    #[test]
    fn rejects_conflicts_and_malformed() {
        assert!(append(&"[{\"label\":\"LT-1-test\"}]".to_string(), &scenario()).is_err());
        for input in ["[", "[, ]", "[/*", "[3]", "[{},,]", "{}"] { assert!(append(input, &scenario()).is_err(), "{input}"); }
    }
}
