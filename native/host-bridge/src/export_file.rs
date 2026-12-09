//! Save only a bounded portable profile bundle to a new, user-selected JSON file.
use crate::Result;
use std::{fs::{self, OpenOptions}, io::Write, path::Path};

const MAX_BYTES: usize = 512 * 1024;

fn validate(text: &str) -> Result<()> {
    if text.len() > MAX_BYTES { return Err("Exchange file exceeds 512 KiB".into()); }
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| "Invalid exchange JSON")?;
    if !matches!(value.get("schema").and_then(|v| v.as_u64()), Some(1))
        || !value.as_object().is_some_and(|o| o.len() == 2)
        || !value.get("profiles").and_then(|v| v.as_array()).is_some_and(|a|
            (1..=100).contains(&a.len()) && a.iter().all(|p| p.is_object() && p.get("label").is_some_and(|v| v.is_string()))) {
        return Err("Expected a portable Run Configurations exchange bundle".into());
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn staged() -> Result<String> {
    let (root, _) = crate::publisher::installed_roots()?;
    let path = root.join("work/lathe-run-configurations/export-dialog-request.json");
    let text = crate::publisher::read_limited(&path, MAX_BYTES)?;
    validate(&text)?;
    Ok(text)
}

pub(crate) fn save_selected(path: &Path, text: &str) -> Result<()> {
    validate(text)?;
    if !path.is_absolute() || !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        return Err("Choose an absolute JSON file name".into());
    }
    // Preserve the existing export contract: never overwrite any file, even
    // if one appears between the dialog and this write.
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)
        .map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists {
            "File already exists; choose a new JSON file name".into()
        } else { format!("Create export: {e}") })?;
    let result = file.write_all(text.as_bytes()).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = result {
        let cleanup = fs::remove_file(path);
        return Err(format!("Save export: {e}{}", cleanup.err().map(|e| format!("; partial file cleanup failed: {e}")).unwrap_or_default()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const BUNDLE: &str = "{\"schema\":1,\"profiles\":[{\"label\":\"A\"}]}\n";
    #[test]
    fn bounded_exchange_only() {
        assert!(validate(BUNDLE).is_ok());
        assert!(validate(&BUNDLE.replace("\"schema\":1", "\"schema\":2")).is_err());
        for text in ["{}", "{\"schema\":1,\"profiles\":[]}", "{\"schema\":3,\"profiles\":[{\"label\":\"A\"}]}", "{\"schema\":1,\"tasks\":[]}", "{\"schema\":1,\"profiles\":[{\"label\":\"A\"}],\"path\":\"x\"}"] {
            assert!(validate(text).is_err());
        }
        assert!(validate(&" ".repeat(MAX_BYTES+1)).is_err());
    }
    #[test]
    fn creates_new_file_without_overwrite() {
        let dir = std::env::temp_dir().join(format!("lathe-export-test-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("配置 test.json");
        save_selected(&path, BUNDLE).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), BUNDLE);
        assert!(save_selected(&path, &BUNDLE.replace("A", "B")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), BUNDLE);
        assert!(save_selected(&dir.join("bad.txt"), BUNDLE).is_err());
        assert!(save_selected(&dir.join("invalid.json"), "{}").is_err());
        assert!(!dir.join("invalid.json").exists());
        assert!(save_selected(Path::new("relative.json"), BUNDLE).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
