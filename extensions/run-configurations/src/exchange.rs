use crate::{profiles::{Profile, Reveal, Store, BuildSpec, DebugSpec, Chain, is_separate, MAX_PROFILES}, exchange_ui::{self, Entry, MAX_BYTES, MAX_ENTRY}};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Portable {
    pub label: String,
    pub category: String,
    #[serde(default)] pub command: String,
    #[serde(default)] pub args: Vec<String>,
    #[serde(default)] pub cwd: Option<String>,
    #[serde(default, deserialize_with = "exchange_ui::strict_env")] pub env: BTreeMap<String, String>,
    #[serde(default)] pub reveal: Reveal,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub build: Option<BuildSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub debug: Option<DebugSpec>,
    #[serde(default, skip_serializing_if = "is_separate")] pub chain: Chain,
}
impl Entry for Portable {
    fn label(&self) -> &str { &self.label }
    fn export_sensitive_label() -> &'static str { "Include environment and advanced DAP options (may contain secrets)" }
    fn clear_env(&mut self) { self.env.clear(); if let Some(d) = &mut self.debug { d.options.clear(); } }
}
impl From<&Profile> for Portable {
    fn from(p: &Profile) -> Self { Self { label: p.label.clone(), category: p.category.clone(), command: p.command.clone(), args: p.args.clone(), cwd: p.cwd.clone(), env: p.env.clone(), reveal: p.reveal, build: p.build.clone(), debug: p.debug.clone(), chain: p.chain } }
}
impl Portable {
    fn local(&self) -> Profile { Profile { id: 1, label: self.label.clone(), category: self.category.clone(), command: self.command.clone(), args: self.args.clone(), cwd: self.cwd.clone(), env: self.env.clone(), reveal: self.reveal, build: self.build.clone(), debug: self.debug.clone(), chain: self.chain } }
    fn validate(&self) -> Result<(), String> {
        self.local().validate()?;
        if self.label.chars().any(char::is_control) { return Err("Invalid label".into()); }
        if serde_json::to_vec(self).map_err(|e| e.to_string())?.len() > MAX_ENTRY { return Err("Entry exceeds 8 KiB".into()); }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle { schema: u32, profiles: Vec<Portable> }
impl Bundle {
    fn validate(&self) -> Result<(), String> {
        if !matches!(self.schema, 1 | 2) { return Err("Unsupported exchange schema".into()); }
        if self.profiles.is_empty() || self.profiles.len() > MAX_PROFILES { return Err("Expected 1–100 entries".into()); }
        for entry in &self.profiles { entry.validate()?; if self.schema == 1 && (entry.build.is_some() || entry.debug.is_some() || entry.chain != Chain::Separate || entry.category.is_empty()) { return Err("Extended profiles require schema 2".into()); } }
        Ok(())
    }
}
pub fn parse(json: &str) -> Result<Vec<Portable>, String> {
    if json.len() > MAX_BYTES { return Err("Exchange file exceeds 512 KiB".into()); }
    let bundle: Bundle = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| format!("Invalid exchange JSON: {e}"))?;
    bundle.validate()?;
    Ok(bundle.profiles)
}
pub fn encode(entries: Vec<Portable>) -> Result<String, String> {
    let schema = if entries.iter().any(|p| p.build.is_some() || p.debug.is_some() || p.chain != Chain::Separate || p.category.is_empty()) { 2 } else { 1 };
    let bundle = Bundle { schema, profiles: entries };
    bundle.validate()?;
    let json = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())? + "\n";
    if json.len() > MAX_BYTES { return Err("Exchange file exceeds 512 KiB".into()); }
    Ok(json)
}
pub fn merge(store: &Store, entries: &[Portable]) -> Result<(Store, usize), String> {
    let mut next = store.clone();
    let active = next.active;
    let mut added = 0;
    for entry in entries {
        entry.validate()?;
        if next.profiles.iter().any(|p| Portable::from(p) == *entry) { continue; }
        next.save_profile(entry.local(), None)?;
        added += 1;
    }
    next.active = active;
    next.validate()?;
    Ok((next, added))
}
pub fn export(entries: Vec<Portable>) -> Result<String, String> {
    exchange_ui::write_export("run-configurations-export", &encode(entries)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Portable { Portable { label: "Example".into(), category: "Run".into(), command: "example".into(), args: vec!["a b".into(), "".into()], cwd: None, env: BTreeMap::from([("MODE".into(), "dev".into())]), reveal: Reveal::Always, build: None, debug: None, chain: Chain::Separate } }
    #[test] fn v2_extended_roundtrip_and_sensitive_default(){
        let mut e=sample();e.category.clear();e.build=Some(BuildSpec{command:"build".into(),args:vec![]});e.debug=Some(DebugSpec{adapter:"Delve".into(),before_launch:true,options:BTreeMap::from([("token".into(),serde_json::json!("secret"))]),..Default::default()});
        let text=encode(vec![e.clone()]).unwrap();assert!(text.contains("\"schema\": 2"));assert_eq!(parse(&text).unwrap(),vec![e.clone()]);assert!(parse(&text.replace("\"schema\": 2","\"schema\": 1")).is_err());e.clear_env();assert!(e.env.is_empty());assert!(e.debug.unwrap().options.is_empty());
    }
    #[test] fn roundtrip_and_no_private_state() {
        let entry = sample();
        let json = encode(vec![entry.clone()]).unwrap();
        assert_eq!(parse(&json).unwrap(), vec![entry]);
        for field in ["\"id\"", "next_id", "active", "button_style"] { assert!(!json.contains(field)); }
    }
    #[test] fn merge_is_additive_and_skips_identical() {
        let entry = sample();
        let original = Store::default();
        let (next, count) = merge(&original, &[entry.clone(), entry.clone()]).unwrap();
        assert_eq!(count, 1);
        assert!(original.profiles.is_empty());
        assert_eq!(next.profiles[0].id, 1);
        assert_eq!(next.active, None);
        let (_, count) = merge(&next, &[entry]).unwrap();
        assert_eq!(count, 0);
    }
    #[test] fn capacity_failure_does_not_change_original() {
        let mut original = Store::default();
        let entries = (0..99).map(|i| { let mut p = sample(); p.label = format!("P{i}"); p }).collect::<Vec<_>>();
        original = merge(&original, &entries).unwrap().0;
        let mut second = sample(); second.label = "Another".into();
        assert!(merge(&original, &[sample(), second]).is_err());
        assert_eq!(original.profiles.len(), 99);
        assert_eq!(original.next_id, 100);
    }
    #[test] fn invalid_input_is_rejected() {
        let json = encode(vec![sample()]).unwrap();
        assert!(parse(&json.replace("\"schema\": 1", "\"schema\": 3")).is_err());
        assert!(parse(&json.replace("\"label\":", "\"id\": 1, \"label\":")).is_err());
        assert!(parse(&json.replace("\"MODE\": \"dev\"", "\"MODE\": \"dev\", \"MODE\": \"other\"")).is_err());
        let mut bad = sample(); bad.command.clear();
        assert!(encode(vec![bad.clone()]).is_err());
        assert!(merge(&Store::default(), &[sample(), bad]).is_err());
    }
}
