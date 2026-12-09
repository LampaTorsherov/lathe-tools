use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PROFILES: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reveal {
    Always,
    #[default]
    NoFocus,
    Never,
}

impl Reveal {
    pub const OPTIONS: &[(&str, &str)] = &[
        ("always", "Show and focus"),
        ("no_focus", "Show without focus"),
        ("never", "Do not reveal"),
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::NoFocus => "no_focus",
            Self::Never => "never",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "always" => Ok(Self::Always),
            "no_focus" => Ok(Self::NoFocus),
            "never" => Ok(Self::Never),
            _ => Err("Unknown terminal reveal mode".into()),
        }
    }
}

/// Build and debug are independent of the legacy run command. Common cwd/env
/// are shared by all phases. Empty command means no Run capability.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildSpec {
    pub command: String,
    #[serde(default)] pub args: Vec<String>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chain {
    #[default] Separate,
    Posix,
    Windows,
}
impl Chain {
    pub const OPTIONS: &[(&str, &str)] = &[("separate", "Do not build (separate actions)"), ("posix", "Build first (POSIX)"), ("windows", "Build first (Windows)")];
    pub fn key(self) -> &'static str { match self { Self::Separate => "separate", Self::Posix => "posix", Self::Windows => "windows" } }
    pub fn parse(s: &str) -> Result<Self,String> { match s { "separate" => Ok(Self::Separate), "posix" => Ok(Self::Posix), "windows" => Ok(Self::Windows), _ => Err("Unknown build/run strategy".into()) } }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugSpec {
    pub adapter: String,
    pub request: String,
    #[serde(default)] pub program: String,
    #[serde(default)] pub args: Vec<String>,
    #[serde(default)] pub mode: String,
    #[serde(default)] pub options: BTreeMap<String, serde_json::Value>,
    #[serde(default)] pub before_launch: bool,
}
impl Default for DebugSpec {
    fn default() -> Self { Self { adapter: String::new(), request: "launch".into(), program: String::new(), args: vec![], mode: String::new(), options: BTreeMap::new(), before_launch: false } }
}
impl DebugSpec {
    pub fn reserved(key: &str) -> bool { matches!(key, "label" | "adapter" | "request" | "program" | "args" | "cwd" | "env" | "mode" | "build") }
    pub fn validate(&self) -> Result<(), String> {
        if self.adapter.trim().is_empty() || self.adapter.chars().any(char::is_control) { return Err("Debug adapter is required".into()); }
        if !matches!(self.request.as_str(), "launch" | "attach") { return Err("Invalid debug request".into()); }
        if self.program.contains('\0') || self.mode.contains('\0') || self.args.iter().any(|a| a.contains('\0')) { return Err("NUL in debug parameters".into()); }
        if self.options.keys().any(|k| k.trim().is_empty() || k.chars().any(char::is_control) || Self::reserved(k)) { return Err("Invalid or reserved adapter option".into()); }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: u64,
    pub label: String,
    pub category: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub reveal: Reveal,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub build: Option<BuildSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub debug: Option<DebugSpec>,
    #[serde(default, skip_serializing_if = "is_separate")] pub chain: Chain,
}
pub fn is_separate(c: &Chain) -> bool { *c == Chain::Separate }

impl Profile {
    pub fn blank() -> Self {
        Self {
            id: 0,
            label: String::new(),
            category: "Run".into(),
            command: String::new(),
            args: Vec::new(),
            cwd: None,
            env: BTreeMap::new(),
            reveal: Reveal::default(),
            build: None, debug: None, chain: Chain::Separate,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id == 0 {
            return Err("Invalid profile ID".into());
        }
        if self.label.trim().is_empty() || self.label.chars().count() > 80
            || self.label.chars().any(char::is_control)
        {
            return Err("Name must contain 1–80 printable characters".into());
        }
        if self.category.chars().count() > 40
            || self.category.chars().any(char::is_control)
        {
            return Err("Category must contain at most 40 printable characters".into());
        }
        if !self.can_run() && self.build.is_none() && self.debug.is_none() { return Err("Configure at least one of Run, Build or Debug".into()); }
        if !self.can_run() && (!self.args.is_empty() || self.chain != Chain::Separate) { return Err("Run arguments or strategy without an executable".into()); }
        if self.chain != Chain::Separate && self.build.is_none() { return Err("Build & Run requires a build command".into()); }
        if let Some(b) = &self.build {
            if b.command.trim().is_empty() || b.command.contains('\0') || b.args.iter().any(|a| a.contains('\0')) { return Err("Invalid build executable or arguments".into()); }
        }
        if let Some(d) = &self.debug {
            d.validate()?;
            if d.before_launch && (self.build.is_none() || d.request != "launch") { return Err("Before launch requires Build and a launch request".into()); }
        }
        if self.cwd.as_ref().is_some_and(|s| s.trim().is_empty()) {
            return Err("Working directory must be omitted or nonempty".into());
        }
        if self.env.keys().any(|s| s.is_empty() || s.contains('=') || s.contains('\0')) {
            return Err("Invalid environment variable name".into());
        }
        if self.command.contains('\0') || self.args.iter().any(|s| s.contains('\0'))
            || self.env.values().any(|s| s.contains('\0'))
            || self.cwd.as_ref().is_some_and(|s| s.contains('\0'))
        {
            return Err("NUL is not allowed in process parameters".into());
        }
        Ok(())
    }

    pub fn can_run(&self) -> bool { !self.command.trim().is_empty() }

    pub fn terminal_label(&self) -> String {
        format!("[{}] {}", self.id, self.label)
    }
}

/// A pin is a local reference and an explicit launch action, never a copy of
/// a profile or a command. An edited profile can disable its pinned action;
/// keep the pin but refuse launch until the user changes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinAction { Run, Build, Debug }
impl PinAction {
    pub const ALL: [Self; 3] = [Self::Run, Self::Debug, Self::Build];
    pub fn key(self) -> &'static str { match self { Self::Run=>"run",Self::Build=>"build",Self::Debug=>"debug" } }
    pub fn label(self) -> &'static str { match self { Self::Run=>"Run",Self::Build=>"Build",Self::Debug=>"Debug" } }
    pub fn icon(self) -> &'static str { match self { Self::Run=>"play_filled",Self::Build=>"tool_hammer",Self::Debug=>"debug" } }
    pub fn parse(key: &str) -> Result<Self,String> { Self::ALL.into_iter().find(|a| a.key()==key).ok_or_else(|| "Unknown pin action".into()) }
    pub fn available(self, p: &Profile) -> bool { match self { Self::Run=>p.can_run(),Self::Build=>p.build.is_some(),Self::Debug=>p.debug.is_some() } }
}
pub const PIN_ICONS: &[(&str, &str)] = &[
    ("play_filled", "Run"), ("terminal", "Terminal"), ("bolt_filled", "Lightning"),
    ("box", "Package"), ("archive", "Archive"), ("code", "Code"),
    ("check", "Check"), ("list_todo", "Checklist"), ("debug", "Debug tool"),
    ("folder", "Folder"), ("cloud_download", "Download"), ("arrow_up", "Up"),
    ("settings", "Settings"), ("command", "Command"), ("clock", "Clock"),
    ("tool_hammer", "Build"),
];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub profile_id: u64,
    pub action: PinAction,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub icon: Option<String>,
}
impl Pin {
    pub fn icon(&self) -> &str { self.icon.as_deref().unwrap_or_else(||self.action.icon()) }
}
fn is_false(value: &bool) -> bool { !*value }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    pub schema: u32,
    pub next_id: u64,
    pub active: Option<u64>,
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<Pin>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pin_labels: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self { schema: 1, next_id: 1, active: None, profiles: Vec::new(), pins: Vec::new(), pin_labels: false }
    }
}

impl Store {
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.schema, 1 | 2) || self.next_id == 0 {
            return Err("Unsupported or invalid profile store".into());
        }
        if self.profiles.len() > MAX_PROFILES {
            return Err(format!("At most {MAX_PROFILES} profiles"));
        }
        let mut ids = BTreeSet::new();
        for profile in &self.profiles {
            profile.validate()?;
            if profile.id >= self.next_id || !ids.insert(profile.id) {
                return Err("Invalid or duplicate profile ID".into());
            }
        }
        if self.active.is_some_and(|id| !ids.contains(&id)) {
            return Err("Active profile no longer exists".into());
        }
        let mut pinned = BTreeSet::new();
        for pin in &self.pins {
            if !ids.contains(&pin.profile_id) || !pinned.insert(pin.profile_id) { return Err("Invalid or duplicate pinned profile".into()); }
            if pin.icon.as_ref().is_some_and(|icon| !PIN_ICONS.iter().any(|(key,_)|*key==icon.as_str())) { return Err("Unknown pin icon".into()); }
        }
        Ok(())
    }

    pub fn pin(&self, id: u64) -> Option<&Pin> { self.pins.iter().find(|p| p.profile_id == id) }
    pub fn set_pin(&mut self, id: u64, action: PinAction) -> Result<(), String> {
        if !action.available(self.get(id)?) { return Err("Action is unavailable for this profile".into()); }
        if let Some(pin) = self.pins.iter_mut().find(|p| p.profile_id==id) { pin.action=action; }
        else { self.pins.push(Pin{profile_id:id, action, icon:None}); }
        Ok(())
    }
    pub fn set_pin_icon(&mut self, id: u64, icon: Option<String>) -> Result<(), String> {
        if icon.as_ref().is_some_and(|icon| !PIN_ICONS.iter().any(|(key,_)|*key==icon.as_str())) { return Err("Unknown pin icon".into()); }
        let pin=self.pins.iter_mut().find(|p|p.profile_id==id).ok_or("Profile is not pinned")?;
        pin.icon=icon; Ok(())
    }
    pub fn unpin(&mut self, id: u64) -> Result<(), String> {
        let index = self.pins.iter().position(|p|p.profile_id==id).ok_or("Profile is not pinned")?;
        self.pins.remove(index); Ok(())
    }
    pub fn move_pin(&mut self, id: u64, up: bool) -> Result<(), String> {
        let index = self.pins.iter().position(|p|p.profile_id==id).ok_or("Profile is not pinned")?;
        let other = if up { index.checked_sub(1) } else { index.checked_add(1).filter(|i|*i<self.pins.len()) };
        if let Some(other) = other { self.pins.swap(index,other); }
        Ok(())
    }

    pub fn get(&self, id: u64) -> Result<&Profile, String> {
        self.profiles.iter().find(|p| p.id == id).ok_or_else(|| "Profile no longer exists".into())
    }

    pub fn active(&self) -> Option<&Profile> {
        self.active.and_then(|id| self.get(id).ok())
    }

    pub fn select(&mut self, id: u64) -> Result<(), String> {
        self.get(id)?;
        self.active = Some(id);
        Ok(())
    }

    pub fn save_profile(&mut self, mut profile: Profile, existing: Option<u64>) -> Result<u64, String> {
        let new_schema = profile.build.is_some() || profile.debug.is_some() || profile.chain != Chain::Separate || profile.category.is_empty();
        if let Some(id) = existing {
            profile.id = id;
            profile.validate()?;
            let index = self.profiles.iter().position(|p| p.id == id).ok_or("Profile no longer exists")?;
            if new_schema { self.schema = 2; }
            self.profiles[index] = profile;
            return Ok(id);
        }
        if self.profiles.len() >= MAX_PROFILES {
            return Err(format!("At most {MAX_PROFILES} profiles"));
        }
        profile.id = self.next_id;
        profile.validate()?;
        let next = self.next_id.checked_add(1).ok_or("Profile ID exhausted")?;
        let id = profile.id;
        self.next_id = next;
        if new_schema { self.schema = 2; }
        self.profiles.push(profile);
        self.active = Some(id);
        Ok(id)
    }

    pub fn remove(&mut self, id: u64) -> Result<(), String> {
        let index = self.profiles.iter().position(|p| p.id == id).ok_or("Profile no longer exists")?;
        self.profiles.remove(index);
        self.pins.retain(|p|p.profile_id!=id);
        // Do not silently arm a different executable after deleting the active profile.
        if self.active == Some(id) {
            self.active = None;
        }
        Ok(())
    }

    pub fn categories(&self) -> Vec<&str> {
        self.profiles.iter().map(|p| p.category.as_str()).collect::<BTreeSet<_>>().into_iter().collect()
    }
}

pub fn parse_store(json: &str) -> Result<Store, String> {
    let store: Store = serde_json::from_str(json).map_err(|e| format!("Invalid Run Configurations data: {e}"))?;
    store.validate()?;
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(label: &str) -> Profile {
        let mut p = Profile::blank();
        p.label = label.into();
        p.command = "example".into();
        p
    }

    #[test]
    fn v1_migrates_without_changing_existing_ids() {
        let old=r#"{"schema":1,"next_id":8,"active":7,"profiles":[{"id":7,"label":"old","category":"Test","command":"cmd.exe","args":["/C","echo old"]}]}"#;
        let mut s=parse_store(old).unwrap();assert_eq!(s.active().unwrap().id,7);assert!(s.active().unwrap().debug.is_none());
        let mut p=s.active().unwrap().clone();p.build=Some(BuildSpec{command:"build".into(),args:vec![]});
        p.chain=Chain::Posix;s.save_profile(p,Some(7)).unwrap();assert_eq!(s.schema,2);assert_eq!(s.next_id,8);assert_eq!(s.active,Some(7));assert_eq!(parse_store(&serde_json::to_string(&s).unwrap()).unwrap(),s);
    }
    #[test]
    fn empty_by_default() {
        let s = Store::default();
        assert!(s.profiles.is_empty());
        assert_eq!(s.active(), None);
        s.validate().unwrap();
    }

    #[test]
    fn crud_selection_and_roundtrip() {
        let mut s = Store::default();
        let a = s.save_profile(profile("Same"), None).unwrap();
        let b = s.save_profile(profile("Same"), None).unwrap();
        assert_ne!(s.get(a).unwrap().terminal_label(), s.get(b).unwrap().terminal_label());
        s.select(a).unwrap();
        let mut p = s.get(a).unwrap().clone();
        p.category = "Integration".into();
        p.args = vec!["a b".into(), "".into()];
        p.cwd = Some("C:\\work space".into());
        p.env.insert("MODE".into(), "a b".into());
        p.reveal = Reveal::Never;
        s.save_profile(p.clone(), Some(a)).unwrap();
        assert_eq!(s.active(), Some(&p));
        assert_eq!(s.categories(), vec!["Integration", "Run"]);
        assert_eq!(parse_store(&serde_json::to_string(&s).unwrap()).unwrap(), s);
        let c = s.save_profile(p, None).unwrap();
        assert_ne!(a, c);
        s.remove(c).unwrap();
        assert!(s.active().is_none());
        assert_eq!(s.save_profile(profile("New"), None).unwrap(), c + 1);
    }

    #[test]
    fn failed_mutations_leave_state_intact() {
        let mut s = Store::default();
        let id = s.save_profile(profile("A"), None).unwrap();
        let before = s.clone();
        assert!(s.select(999).is_err());
        assert!(s.save_profile(Profile::blank(), Some(id)).is_err());
        assert!(s.save_profile(Profile::blank(), None).is_err());
        assert!(s.remove(999).is_err());
        assert_eq!(s, before);
    }

    #[test]
    fn pins_reference_live_profiles_and_preserve_order() {
        let mut s=Store::default();
        let a=s.save_profile(profile("A"),None).unwrap();
        let b=s.save_profile(profile("B"),None).unwrap();
        assert!(s.set_pin(a,PinAction::Debug).is_err());
        s.set_pin(a,PinAction::Run).unwrap(); s.set_pin(b,PinAction::Run).unwrap();
        s.set_pin(a,PinAction::Run).unwrap(); assert_eq!(s.pins.len(),2);
        s.move_pin(b,true).unwrap(); assert_eq!(s.pins[0].profile_id,b);
        let mut p=s.get(a).unwrap().clone(); p.label="Renamed".into(); p.command.clear(); p.build=Some(BuildSpec{command:"build".into(),args:vec![]});
        s.save_profile(p,Some(a)).unwrap(); assert!(!s.pin(a).unwrap().action.available(s.get(a).unwrap()));
        s.set_pin(a,PinAction::Build).unwrap(); s.pin_labels=true;
        assert_eq!(s.pin(a).unwrap().icon(),"tool_hammer");
        s.set_pin_icon(a,Some("code".into())).unwrap(); assert_eq!(s.pin(a).unwrap().icon(),"code");
        assert!(s.set_pin_icon(a,Some("invalid-icon".into())).is_err());
        assert_eq!(parse_store(&serde_json::to_string(&s).unwrap()).unwrap(),s);
        s.remove(a).unwrap(); assert!(s.pin(a).is_none());
        s.unpin(b).unwrap(); assert!(s.pins.is_empty()); assert!(s.get(b).is_ok());
    }
    #[test]
    fn dangling_and_duplicate_pins_rejected() {
        let mut s=Store::default(); let id=s.save_profile(profile("A"),None).unwrap();
        s.set_pin(id,PinAction::Run).unwrap(); let pin=s.pins[0].clone(); s.pins.push(pin);
        assert!(s.validate().is_err()); s.pins.pop(); s.pins[0].profile_id=999; assert!(s.validate().is_err());
    }

    #[test]
    fn malformed_and_dangling_data_rejected() {
        assert!(parse_store("{}").is_err());
        let mut s = Store::default();
        s.active = Some(1);
        assert!(s.validate().is_err());
        s.active = None;
        s.save_profile(profile("A"), None).unwrap();
        s.profiles.push(s.profiles[0].clone());
        assert!(s.validate().is_err());
    }

    #[test]
    fn invalid_process_parameters_rejected() {
        let mut p = profile("A");
        p.id = 1;
        p.env.insert("X=Y".into(), "z".into());
        assert!(p.validate().is_err());
        p.env.clear();
        p.args.push("a\0b".into());
        assert!(p.validate().is_err());
    }
}
