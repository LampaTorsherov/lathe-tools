use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { Run, Test, Coverage, Benchmark, Custom }
impl Default for Kind { fn default() -> Self { Self::Run } }
impl Kind { pub fn label(&self) -> &'static str { match self { Self::Run => "Run", Self::Test => "Test", Self::Coverage => "Coverage", Self::Benchmark => "Benchmark", Self::Custom => "Custom" } } }

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub label: String,
    #[serde(default)] pub kind: Kind,
    pub command: String,
    #[serde(default)] pub args: Vec<String>,
    #[serde(default)] pub cwd: Option<String>,
    #[serde(default)] pub env: BTreeMap<String, String>,
    // Reserved native profile label; never dispatched as a shell command.
    #[serde(default)] pub debug_profile: Option<String>,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Settings { #[serde(default)] profiles: Vec<Profile> }

pub fn parse_profiles(json: Option<&str>) -> Result<Vec<Profile>, String> {
    let settings = match json { Some(s) => serde_json::from_str::<Settings>(s).map_err(|e| format!("Invalid profile settings: {e}"))?, None => Settings::default() };
    if settings.profiles.len() > 100 { return Err("At most 100 profiles in the prototype".into()); }
    let mut ids = BTreeSet::new();
    for p in &settings.profiles {
        if p.id.is_empty() || !p.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') { return Err(format!("Invalid profile id: {}", p.id)); }
        if !ids.insert(&p.id) { return Err(format!("Duplicate profile id: {}", p.id)); }
        if p.label.trim().is_empty() || p.command.trim().is_empty() { return Err(format!("Empty label or command: {}", p.id)); }
        if p.debug_profile.as_ref().is_some_and(|s| s.trim().is_empty()) { return Err(format!("Empty debug profile: {}", p.id)); }
    }
    drop(ids);
    Ok(settings.profiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn no_language_defaults() { assert!(parse_profiles(None).unwrap().is_empty()); }
    #[test] fn args_and_debug_reference() {
        let profiles = parse_profiles(Some(r#"{"profiles":[{"id":"unit","label":"Tests","kind":"test","command":"test-runner","args":["some value"],"debug_profile":"Debug tests"}]}"#)).unwrap();
        assert_eq!(profiles[0].args[0], "some value");
        assert_eq!(profiles[0].kind.label(), "Test");
        assert_eq!(profiles[0].debug_profile.as_deref(), Some("Debug tests"));
    }
    #[test] fn duplicate_ids_rejected() {
        assert!(parse_profiles(Some(r#"{"profiles":[{"id":"x","label":"x","command":"a"},{"id":"x","label":"y","command":"b"}]}"#)).is_err());
    }
}
