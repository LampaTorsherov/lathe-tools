//! Shared source only; each independent WASM owns its own session.
use lathe_extension_api::{self as api, TextStyle, Tone, ViewBuilder, ViewEvent};
use serde::{Deserializer, Serialize, de::{Error, MapAccess, Visitor}};
use std::{collections::BTreeMap, fmt};
use std::{cell::Cell, fs::OpenOptions, io::Write};

pub const MAX_BYTES: usize = 512 * 1024;
pub const MAX_ENTRY: usize = 8192;

// Reject ambiguous environment maps instead of silently taking the last value.
pub fn strict_env<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
    struct Env;
    impl<'de> Visitor<'de> for Env {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("an object of unique string keys and values") }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut env = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, String>()? {
                if env.insert(key, value).is_some() { return Err(M::Error::custom("Duplicate environment key")); }
            }
            Ok(env)
        }
    }
    d.deserialize_map(Env)
}

pub trait Entry: Clone + Serialize {
    fn label(&self) -> &str;
    fn clear_env(&mut self);
    fn export_sensitive_label() -> &'static str { "Include environment values (may contain secrets)" }
}

thread_local! { static NEXT_SESSION: Cell<u64> = const { Cell::new(0) }; }

#[derive(Clone)]
pub struct Session<T> {
    token: u64,
    pub importing: bool,
    entries: Vec<T>,
    selected: Vec<bool>,
    focus: Option<usize>,
    reviewed: Vec<bool>,
    trust_source: bool,
    include_env: bool,
}

pub enum Action { Changed, Cancel, Commit }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending { Edit, Import, Export }

impl Pending {
    pub fn from_state(editing: bool, exchange_importing: Option<bool>) -> Option<Self> {
        match exchange_importing {
            Some(true) => Some(Self::Import),
            Some(false) => Some(Self::Export),
            None if editing => Some(Self::Edit),
            None => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self { Self::Edit => "editor", Self::Import => "import", Self::Export => "export" }
    }
}

// Lathe v1.28.0 passes the actual client work directory via PWD, using
// forward slashes even on Windows. Do not use the WASI guest's Unix path
// semantics to interpret a Windows drive prefix. Only generated file names
// are accepted; never send a path from imported data to the host.
fn export_path_from(pwd: &str, filename: &str) -> api::Result<String> {
    let bytes = pwd.as_bytes();
    let absolute = pwd.starts_with('/') || (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':' && bytes[2] == b'/');
    if !absolute || filename.is_empty() || filename == "." || filename == ".."
        || !filename.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')) {
        return Err("Client export path unavailable".into());
    }
    Ok(format!("{}/{}", pwd.trim_end_matches('/'), filename))
}

pub fn export_path(filename: &str) -> api::Result<String> {
    let pwd = std::env::var("PWD").map_err(|_| "Client work directory unavailable")?;
    export_path_from(&pwd, filename)
}

pub fn open_export(filename: &str) -> api::Result<()> {
    if !std::fs::metadata(filename).map(|m| m.is_file()).unwrap_or(false) {
        return Err("Export no longer exists in the extension work folder".into());
    }
    // Explicit user action only. Host resolves the path in the active
    // workspace, so the caller must be in a local window, not an SSH window.
    api::open_location(&export_path(filename)?, None, None)
}

pub fn render_last_export(view: &mut ViewBuilder, filename: &str) {
    view.text("Last export (client filesystem)", TextStyle::Heading);
    match export_path(filename) {
        Ok(path) => {
            // Avoid exceeding the host's 2,000-character node limit.
            for chunk in path.chars().collect::<Vec<_>>().chunks(1500) {
                view.text(&chunk.iter().collect::<String>(), TextStyle::Body);
            }
            view.button("open-last-export", "Open exported JSON (local window)", None);
            view.text("Use a local Lathe window, not an SSH window.", TextStyle::Muted);
        },
        Err(_) => { view.text(filename, TextStyle::Body); },
    }
}

// Escape non-ASCII and controls in the review, including bidi overrides and
// invisible Unicode. Never interpret imported data as markdown or links.
pub fn visible(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii() && (!c.is_control() || c == '\n') {
        c.to_string()
    } else { format!("\\u{{{:x}}}", c as u32) }).collect::<Vec<_>>().concat()
}

// Plain, escaped audit display; preserve all values, never render input as markup.
pub fn render_values(v: &mut ViewBuilder, value: &serde_json::Value) {
    if let Some(fields) = value.as_object() {
        const ORDER: &[(&str,&str)] = &[("label","Name"),("category","Category"),("command","Executable"),("args","Arguments"),("build","Build"),("chain","Before Run"),("debug","Debug"),("cwd","Working directory"),("env","Environment"),("reveal","Terminal"),("icon","Icon")];
        let render=|v:&mut ViewBuilder, name:&str,val:&serde_json::Value|{
            v.divider().text(name, TextStyle::Heading);
            let pretty = serde_json::to_string_pretty(val).unwrap_or_else(|_| val.to_string());
            // Avoid exhausting the native node budget on highly nested data.
            let json = visible(&if pretty.lines().count() > 60 { val.to_string() } else { pretty });
            for line in json.lines() {
                let chars: Vec<char> = line.chars().collect();
                for chunk in chars.chunks(120) { v.text(&chunk.iter().collect::<String>(), TextStyle::Code); }
            }
        };
        for (key,title) in ORDER { if let Some(val)=fields.get(*key){render(v,title,val);} }
        for (key,val) in fields {if !ORDER.iter().any(|(known,_)|*known==key.as_str()){render(v,&visible(key),val);} }
    }
}

impl<T: Entry> Session<T> {
    pub fn new(entries: Vec<T>, importing: bool) -> Self {
        let token = NEXT_SESSION.with(|n| { let next = n.get() + 1; n.set(next); next });
        let selected = vec![false; entries.len()];
        let reviewed = vec![false; entries.len()];
        Self { token, importing, entries, selected, focus: None, reviewed, trust_source: false, include_env: false }
    }
    fn id(&self, action: &str) -> String { format!("exchange-{}-{action}", self.token) }
    fn entry(&self, index: usize) -> T {
        let mut item = self.entries[index].clone();
        if !self.importing && !self.include_env { item.clear_env(); }
        item
    }
    pub fn chosen(&self) -> Vec<T> {
        self.selected.iter().enumerate().filter(|(_, chosen)| **chosen)
            .map(|(i, _)| self.entry(i)).collect()
    }
    pub fn render(&self, view: &mut ViewBuilder) {
        let count = self.selected.iter().filter(|x| **x).count();
        view.text(if self.importing { "Review import" } else { "Export configurations" }, TextStyle::Heading);
        if self.importing {
            view.toned_text("Review each entry before selecting it. Check commands, arguments, environment and referenced scripts. Nothing runs on import.", TextStyle::Body, Tone::Warning);
            view.checkbox(&self.id("trust-source"), "Trust this file (allow selection without review)", self.trust_source);
            if self.trust_source { view.toned_text("Per-entry review is bypassed for this import only. Select the entries you trust.",TextStyle::Muted,Tone::Warning); }
        } else {
            view.text("Select entries to export. Review commands and paths for secrets.", TextStyle::Muted)
                .checkbox(&self.id("env"), T::export_sensitive_label(), self.include_env);
            if self.include_env { view.toned_text("Selected sensitive fields will be exported in plaintext. Check arguments and paths for secrets too.", TextStyle::Body, Tone::Warning); }
        }
        view.text(&format!("{count} of {} selected", self.entries.len()), TextStyle::Muted);
        view.scrolling(|v| {
            if let Some(i) = self.focus {
                v.button(&self.id("back"), "Back to list", Some("arrow_left"));
                let item = self.entry(i);
                v.text(&visible(item.label()), TextStyle::Heading);
                let value = serde_json::to_value(&item).expect("serializable entry");
                let size = serde_json::to_vec(&item).expect("serializable entry").len();
                if size > MAX_ENTRY {
                    v.toned_text("Entry exceeds 8 KiB. Reduce it before exporting.", TextStyle::Body, Tone::Error);
                } else {
                    render_values(v, &value);
                    v.checkbox(&self.id(&format!("choose-{i}")), "Include this entry", self.selected[i]);
                }
            } else {
                for (i, item) in self.entries.iter().enumerate() {
                    let label = visible(item.label());
                    v.nested(true, |r| {
                        let name: String = if label.chars().count()>24 {format!("{}…",label.chars().take(23).collect::<String>())} else {label.clone()};
                        if !self.importing || self.reviewed[i] || self.trust_source {
                            r.checkbox(&self.id(&format!("choose-{i}")), &name, self.selected[i]);
                        } else {
                            r.push(api::NodeKind::Checkbox(api::CheckboxNode { id:self.id(&format!("choose-{i}")), label:name, checked:false, disabled:true }));
                        }
                        r.button(&self.id(&format!("review-{i}")), "Review", None);
                    });
                }
            }
        });
        view.nested(true, |v| {
            v.button(&self.id("cancel"), "Cancel", None);
            if count > 0 && self.focus.is_none() {
                v.button(&self.id("commit"), &format!("{} {count}", if self.importing { "Import" } else { "Export" }), None);
            }
        });
    }
    pub fn event(&mut self, id: &str, event: &ViewEvent) -> api::Result<Action> {
        let prefix = self.id("");
        let action = id.strip_prefix(prefix.as_str()).ok_or("Stale exchange action")?;
        match (action, event) {
            ("cancel", ViewEvent::Clicked) => return Ok(Action::Cancel),
            ("commit", ViewEvent::Clicked) if self.focus.is_none() && self.selected.iter().any(|x| *x) => return Ok(Action::Commit),
            ("back", ViewEvent::Clicked) => self.focus = None,
            ("env", ViewEvent::Toggled(value)) if !self.importing => self.include_env = *value,
            ("trust-source", ViewEvent::Toggled(value)) if self.importing => {
                self.trust_source = *value;
                if !*value { for (selected,reviewed) in self.selected.iter_mut().zip(&self.reviewed) { if !*reviewed { *selected=false; } } }
            },
            (action, ViewEvent::Clicked) if action.starts_with("review-") => {
                let i = action[7..].parse::<usize>().map_err(|_| "Invalid entry")?;
                if i >= self.entries.len() { return Err("Unknown entry".into()); }
                self.focus = Some(i);

            },
            (action, ViewEvent::Toggled(value)) if action.starts_with("choose-") => {
                let i = action[7..].parse::<usize>().map_err(|_| "Invalid entry")?;
                if i>=self.entries.len(){return Err("Unknown entry".into());}
                if self.importing && *value {
                    if serde_json::to_vec(&self.entry(i)).map_err(|e|e.to_string())?.len()>MAX_ENTRY {return Err("Entry exceeds size limit".into());}
                    if self.focus==Some(i) { self.reviewed[i]=true; }
                    else if !self.reviewed[i] && !self.trust_source {return Err("Review this entry first".into());}
                }
                *self.selected.get_mut(i).ok_or("Unknown entry")? = *value;
            },
            _ => return Err("Invalid exchange action".into()),
        }
        Ok(Action::Changed)
    }
}

// create_new avoids overwriting either private storage or an earlier export.
pub fn write_export(stem: &str, json: &str) -> api::Result<String> {
    for i in 1..=10000 {
        let path = format!("{stem}-{i}.json");
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(json.as_bytes()).and_then(|_| file.flush()) {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(format!("Export failed: {e}"));
                }
                return Ok(path);
            },
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Export failed: {e}")),
        }
    }
    Err("Too many exports in the work folder".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, Serialize)]
    struct Sample { label: String, env: BTreeMap<String, String> }
    impl Entry for Sample {
        fn label(&self) -> &str { &self.label }
        fn clear_env(&mut self) { self.env.clear(); }
    }
    fn sample() -> Sample { Sample { label: "test".into(), env: BTreeMap::from([("X".into(), "secret".into())]) } }
    #[test]
    fn import_requires_review_and_explicit_commit() {
        let mut s = Session::new(vec![sample()], true);
        assert!(s.chosen().is_empty());
        let choose = s.id("choose-0");
        let review = s.id("review-0");
        let back = s.id("back");
        let commit = s.id("commit");
        assert!(s.event(&choose, &ViewEvent::Toggled(true)).is_err());
        assert!(s.event(&commit, &ViewEvent::Clicked).is_err());
        s.event(&review, &ViewEvent::Clicked).unwrap();
        s.event(&choose, &ViewEvent::Toggled(true)).unwrap();
        assert!(s.event(&commit, &ViewEvent::Clicked).is_err());
        s.event(&back, &ViewEvent::Clicked).unwrap();
        assert!(matches!(s.event(&commit, &ViewEvent::Clicked), Ok(Action::Commit)));
        assert_eq!(s.chosen()[0].env["X"], "secret");
        let mut next = Session::new(vec![sample()], true);
        assert!(next.event(&commit, &ViewEvent::Clicked).is_err());
    }
    #[test]
    fn trust_is_explicit_session_local_and_revocable() {
        let mut s=Session::new(vec![sample(),sample()],true);
        let trust=s.id("trust-source");let a=s.id("choose-0");let b=s.id("choose-1");
        assert!(s.event(&a,&ViewEvent::Toggled(true)).is_err());
        s.event(&trust,&ViewEvent::Toggled(true)).unwrap();
        s.event(&a,&ViewEvent::Toggled(true)).unwrap();
        assert!(!s.reviewed[0]);
        s.event(&s.id("review-1"),&ViewEvent::Clicked).unwrap();
        s.event(&b,&ViewEvent::Toggled(true)).unwrap();
        s.event(&s.id("back"),&ViewEvent::Clicked).unwrap();
        s.event(&trust,&ViewEvent::Toggled(false)).unwrap();
        assert_eq!(s.selected,vec![false,true]);
        assert_eq!(s.chosen().len(),1);
        let mut fresh=Session::new(vec![sample()],true);
        assert!(fresh.event(&fresh.id("choose-0"),&ViewEvent::Toggled(true)).is_err());
        assert!(!fresh.trust_source);
    }
    #[test]
    fn export_omits_environment_unless_opted_in() {
        let mut s = Session::new(vec![sample()], false);
        let choose = s.id("choose-0");
        let env = s.id("env");
        s.event(&choose, &ViewEvent::Toggled(true)).unwrap();
        assert!(s.chosen()[0].env.is_empty());
        s.event(&env, &ViewEvent::Toggled(true)).unwrap();
        assert_eq!(s.chosen()[0].env["X"], "secret");
        s.event(&env, &ViewEvent::Toggled(false)).unwrap();
        assert!(s.chosen()[0].env.is_empty());
    }
    #[test]
    fn pending_state_distinguishes_operations() {
        assert_eq!(Pending::from_state(false, None), None);
        assert_eq!(Pending::from_state(true, None), Some(Pending::Edit));
        assert_eq!(Pending::from_state(false, Some(true)), Some(Pending::Import));
        assert_eq!(Pending::from_state(false, Some(false)), Some(Pending::Export));
    }
    #[test]
    fn client_export_path_uses_host_path_syntax() {
        let file = "run-configurations-export-1.json";
        assert_eq!(export_path_from("C:/Users/Test/Lathe/work/", file).unwrap(),
            "C:/Users/Test/Lathe/work/run-configurations-export-1.json");
        assert_eq!(export_path_from("/home/test/work", file).unwrap(), "/home/test/work/run-configurations-export-1.json");
        assert_eq!(export_path_from("//server/share/work", file).unwrap(), "//server/share/work/run-configurations-export-1.json");
        assert!(export_path_from(".", file).is_err());
        assert!(export_path_from("C:relative", file).is_err());
        assert!(export_path_from("/work", "../private.json").is_err());
    }
    #[test]
    fn invisible_characters_are_escaped() {
        assert_eq!(visible("a\u{202e}b"), "a\\u{202e}b");
    }
}
