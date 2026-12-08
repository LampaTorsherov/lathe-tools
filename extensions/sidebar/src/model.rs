use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_TASKS: usize = 100;
pub const ICONS: &[(&str, &str)] = &[
    ("play_filled", "Run"), ("terminal", "Terminal"), ("bolt_filled", "Lightning"),
    ("box", "Package"), ("archive", "Archive"), ("code", "Code"),
    ("check", "Check"), ("list_todo", "Checklist"), ("debug", "Debug tool"),
    ("folder", "Folder"), ("cloud_download", "Download"), ("arrow_up", "Up"),
    ("settings", "Settings"), ("command", "Command"), ("clock", "Clock"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonStyle {
    #[default]
    Icon,
    Label,
    IconAndLabel,
}
impl ButtonStyle {
    pub const OPTIONS: &[(&str, &str)] = &[("icon", "Icon only"), ("label", "Label only"), ("icon_and_label", "Icon + label")];
    pub fn key(self) -> &'static str { match self { Self::Icon => "icon", Self::Label => "label", Self::IconAndLabel => "icon_and_label" } }
    pub fn parse(s: &str) -> Result<Self, String> { match s { "icon" => Ok(Self::Icon), "label" => Ok(Self::Label), "icon_and_label" => Ok(Self::IconAndLabel), _ => Err("Unknown button style".into()) } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reveal {
    Always,
    #[default]
    NoFocus,
    Never,
}
impl Reveal {
    pub const OPTIONS: &[(&str, &str)] = &[("always", "Show and focus"), ("no_focus", "Show without focus"), ("never", "Do not reveal")];
    pub fn key(self) -> &'static str { match self { Self::Always => "always", Self::NoFocus => "no_focus", Self::Never => "never" } }
    pub fn parse(s: &str) -> Result<Self, String> { match s { "always" => Ok(Self::Always), "no_focus" => Ok(Self::NoFocus), "never" => Ok(Self::Never), _ => Err("Unknown reveal mode".into()) } }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: u64,
    pub label: String,
    pub command: String,
    #[serde(default)] pub args: Vec<String>,
    #[serde(default)] pub cwd: Option<String>,
    #[serde(default)] pub env: BTreeMap<String, String>,
    pub icon: String,
    #[serde(default)] pub reveal: Reveal,
}
impl Task {
    pub fn blank(id: u64) -> Self {
        Self { id, label: String::new(), command: String::new(), args: vec![], cwd: None, env: BTreeMap::new(), icon: "play_filled".into(), reveal: Reveal::NoFocus }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.id == 0 { return Err("Invalid task ID".into()); }
        if self.label.trim().is_empty() || self.label.chars().count() > 80 { return Err("Name must contain 1–80 characters".into()); }
        if self.command.trim().is_empty() { return Err("Executable is required".into()); }
        if !ICONS.iter().any(|(name, _)| *name == self.icon.as_str()) { return Err("Unknown icon".into()); }
        if self.cwd.as_ref().is_some_and(|s| s.trim().is_empty()) { return Err("Working directory must be omitted or nonempty".into()); }
        if self.env.keys().any(|s| s.is_empty() || s.contains('=') || s.contains('\0')) { return Err("Invalid environment variable name".into()); }
        if self.command.contains('\0') || self.args.iter().any(|s| s.contains('\0')) || self.env.values().any(|s| s.contains('\0')) || self.cwd.as_ref().is_some_and(|s| s.contains('\0')) { return Err("NUL is not allowed in process parameters".into()); }
        Ok(())
    }
    // Include a stable ID before the label: Lathe truncates terminal labels
    // and uses those labels as task IDs. Different buttons must not collide.
    pub fn terminal_label(&self) -> String { format!("[{}] {}", self.id, self.label) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    pub schema: u32,
    pub next_id: u64,
    #[serde(default)] pub button_style: ButtonStyle,
    #[serde(default)] pub tasks: Vec<Task>,
}
impl Default for Store {
    fn default() -> Self { Self { schema: 1, next_id: 1, button_style: ButtonStyle::Icon, tasks: vec![] } }
}
impl Store {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1 { return Err("Unsupported Sidebar storage schema".into()); }
        if self.tasks.len() > MAX_TASKS { return Err(format!("At most {MAX_TASKS} tasks")); }
        let mut ids = BTreeSet::new();
        for task in &self.tasks {
            task.validate()?;
            if task.id >= self.next_id || !ids.insert(task.id) { return Err("Invalid or duplicate task ID".into()); }
        }
        if self.next_id == 0 { return Err("Invalid next ID".into()); }
        Ok(())
    }
    pub fn get(&self, id: u64) -> Result<&Task, String> { self.tasks.iter().find(|t| t.id == id).ok_or_else(|| "Task no longer exists".into()) }
    pub fn save_task(&mut self, mut task: Task, existing: Option<u64>) -> Result<(), String> {
        if let Some(id) = existing {
            task.id = id;
            task.validate()?;
            let index = self.tasks.iter().position(|t| t.id == id).ok_or("Task no longer exists")?;
            self.tasks[index] = task;
        } else {
            if self.tasks.len() >= MAX_TASKS { return Err(format!("At most {MAX_TASKS} tasks")); }
            task.id = self.next_id;
            task.validate()?;
            self.next_id = self.next_id.checked_add(1).ok_or("Task ID exhausted")?;
            self.tasks.push(task);
        }
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> Result<(), String> {
        let index = self.tasks.iter().position(|t| t.id == id).ok_or("Task no longer exists")?;
        self.tasks.remove(index);
        Ok(())
    }
    pub fn move_task(&mut self, id: u64, up: bool) -> Result<(), String> {
        let index = self.tasks.iter().position(|t| t.id == id).ok_or("Task no longer exists")?;
        let other = if up { index.checked_sub(1) } else { index.checked_add(1).filter(|i| *i < self.tasks.len()) };
        if let Some(other) = other { self.tasks.swap(index, other); }
        Ok(())
    }
}

pub fn parse_store(json: &str) -> Result<Store, String> {
    let store: Store = serde_json::from_str(json).map_err(|e| format!("Invalid Sidebar data: {e}"))?;
    store.validate()?;
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn task(label: &str) -> Task { let mut t = Task::blank(1); t.label = label.into(); t.command = "example".into(); t }
    #[test] fn default_is_empty() { assert!(Store::default().tasks.is_empty()); }
    #[test] fn add_edit_move_remove_and_roundtrip() {
        let mut s = Store::default();
        s.save_task(task("A"), None).unwrap();
        s.save_task(task("B"), None).unwrap();
        s.move_task(2, true).unwrap();
        assert_eq!(s.tasks[0].id, 2);
        let mut t = s.get(1).unwrap().clone();
        t.args = vec!["a b".into(), "".into()];
        t.env.insert("X".into(), "a b".into());
        s.save_task(t, Some(1)).unwrap();
        let copy = parse_store(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(copy.get(1).unwrap().args, vec!["a b", ""]);
        assert_eq!(copy.get(1).unwrap().env["X"], "a b");
        s.remove(2).unwrap();
        s.save_task(task("C"), None).unwrap();
        assert_eq!(s.tasks[1].id, 3);
    }
    #[test] fn invalid_input_does_not_mutate() {
        let mut s = Store::default();
        assert!(s.save_task(Task::blank(1), None).is_err());
        assert_eq!(s.next_id, 1);
        assert!(s.tasks.is_empty());
    }
    #[test] fn distinct_terminal_labels_for_duplicate_names() {
        let mut s = Store::default();
        s.save_task(task("Same"), None).unwrap();
        s.save_task(task("Same"), None).unwrap();
        assert_ne!(s.tasks[0].terminal_label(), s.tasks[1].terminal_label());
    }
    #[test] fn bad_schema_and_duplicate_id_rejected() {
        assert!(parse_store(r#"{"schema":2,"next_id":1}"#).is_err());
        let mut s = Store::default();
        s.save_task(task("A"), None).unwrap();
        s.tasks.push(s.tasks[0].clone());
        assert!(s.validate().is_err());
    }
}
