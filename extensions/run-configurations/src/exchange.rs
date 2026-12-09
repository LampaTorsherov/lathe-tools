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
    // Default portable exports intentionally omit sensitive maps. Treat an
    // empty incoming map as redacted for matching only; never merge values.
    fn matches_existing(&self, profile: &Profile) -> bool {
        let mut existing = Self::from(profile);
        if self.env.is_empty() { existing.env.clear(); }
        if let Some(debug) = &self.debug {
            if debug.options.is_empty() {
                if let Some(existing_debug) = &mut existing.debug { existing_debug.options.clear(); }
            }
        }
        existing == *self
    }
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
// Explicit migration of an exported legacy Sidebar file. The old extension
// remains independently installable until the user verifies migration.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyTask {
    label: String,
    icon: String,
    command: String,
    #[serde(default)] args: Vec<String>,
    #[serde(default)] cwd: Option<String>,
    #[serde(default, deserialize_with = "exchange_ui::strict_env")] env: BTreeMap<String,String>,
    #[serde(default)] reveal: Reveal,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyBundle { schema: u32, tasks: Vec<LegacyTask> }
pub fn parse_legacy_sidebar(json: &str) -> Result<Vec<Portable>,String> {
    if json.len()>MAX_BYTES {return Err("Exchange file exceeds 512 KiB".into());}
    let bundle:LegacyBundle=serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e|format!("Invalid Sidebar exchange JSON: {e}"))?;
    if bundle.schema!=1 || bundle.tasks.is_empty() || bundle.tasks.len()>MAX_PROFILES {return Err("Expected Sidebar schema 1 with 1–100 tasks".into());}
    let mut entries=Vec::with_capacity(bundle.tasks.len());
    for task in bundle.tasks {
        if task.command.trim().is_empty() {return Err("Legacy task requires an executable".into());}
        if !crate::profiles::PIN_ICONS.iter().any(|(key,_)|*key==task.icon.as_str() && *key!="tool_hammer") {return Err("Unknown legacy task icon".into());}
        if serde_json::to_vec(&task).map_err(|e|e.to_string())?.len()>MAX_ENTRY {return Err("Entry exceeds 8 KiB".into());}
        let entry=Portable{label:task.label,category:"Sidebar".into(),command:task.command,args:task.args,cwd:task.cwd,env:task.env,reveal:task.reveal,build:None,debug:None,chain:Chain::Separate};
        entry.validate()?;entries.push(entry);
    }
    Ok(entries)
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
        if next.profiles.iter().any(|p| entry.matches_existing(p)) { continue; }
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
        for field in ["\"id\"", "next_id", "active", "button_style", "pins", "pin_labels", "profile_id"] { assert!(!json.contains(field)); }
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
    #[test] fn redacted_duplicate_preserves_sensitive_values_and_id() {
        let mut full = sample();
        full.debug = Some(DebugSpec { adapter: "Delve".into(), options: BTreeMap::from([("token".into(), serde_json::json!("secret"))]), ..Default::default() });
        let (mut original, _) = merge(&Store::default(), &[full.clone()]).unwrap();
        original.select(1).unwrap();
        original.set_pin(1,crate::profiles::PinAction::Run).unwrap();
        let mut redacted = full.clone(); redacted.clear_env();
        let (next, count) = merge(&original, &parse(&encode(vec![redacted.clone()]).unwrap()).unwrap()).unwrap();
        assert_eq!(count, 0); assert_eq!(next, original);
        let mut different_env = full.clone(); different_env.env.insert("MODE".into(), "prod".into());
        assert_eq!(merge(&original, &[different_env]).unwrap().1, 1);
        let mut different_options = full.clone(); different_options.debug.as_mut().unwrap().options.insert("token".into(), serde_json::json!("different"));
        assert_eq!(merge(&original, &[different_options]).unwrap().1, 1);
        let mut different_command = redacted.clone(); different_command.command = "other".into();
        assert_eq!(merge(&original, &[different_command]).unwrap().1, 1);
        let (empty_store, _) = merge(&Store::default(), &[redacted]).unwrap();
        assert_eq!(merge(&empty_store, &[full]).unwrap().1, 1);
    }
    #[test] fn legacy_sidebar_conversion_is_explicit_and_never_arms_or_pins() {
        let text=r#"{"schema":1,"tasks":[{"label":"Legacy","icon":"terminal","command":"example","args":["a b",""],"cwd":null,"env":{"MODE":"dev"},"reveal":"never"}]}"#;
        assert!(parse(text).is_err());
        let entries=parse_legacy_sidebar(text).unwrap();
        assert_eq!(entries[0].category,"Sidebar");assert_eq!(entries[0].args,vec!["a b",""]);assert_eq!(entries[0].env["MODE"],"dev");assert_eq!(entries[0].reveal,Reveal::Never);
        let (next,count)=merge(&Store::default(),&entries).unwrap();assert_eq!(count,1);assert!(next.active.is_none());assert!(next.pins.is_empty());
        assert!(parse_legacy_sidebar(&text.replace("terminal","invalid")).is_err());
        assert!(parse_legacy_sidebar(&text.replace("example","")).is_err());
        assert_eq!(merge(&next,&entries).unwrap().1,0);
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
