use lathe_extension_api as api;
use api::{ButtonNode, DockSide, NodeKind, SurfaceEvent, TaskReveal, TaskSpec, TextStyle, Tone, ViewBuilder, ViewEvent};
use zed_extension_api as zed;
use std::cell::RefCell;
use exchange_ui::{Action, Pending, Session};

mod model;
mod storage;
mod exchange;
#[path = "../../../common/exchange_ui.rs"]
mod exchange_ui;
use model::{ButtonStyle, ICONS, Reveal, Store, Task};

const PANEL: &str = "sidebar";

#[derive(Clone)]
struct Draft { existing: Option<u64>, task: Task }
#[derive(Default)]
struct Ui { managing: bool, draft: Option<Draft>, error: Option<String>, notice: Option<String>, exchange: Option<Session<exchange::Portable>>, last_export: Option<String> }
thread_local! { static UI: RefCell<Ui> = RefCell::new(Ui::default()); }

fn short(s: &str) -> String {
    if s.chars().count() <= 150 { s.into() } else { format!("{}…", s.chars().take(150).collect::<String>()) }
}
fn button(view: &mut ViewBuilder, id: &str, label: &str, icon: Option<&str>, tooltip: &str, disabled: bool) {
    view.push(NodeKind::Button(ButtonNode { id: id.into(), label: label.into(), icon: icon.map(str::to_string), tooltip: Some(tooltip.into()), disabled }));
}
fn render() -> api::Result<()> {
    let store = storage::load();
    let mut view = ViewBuilder::column();
    UI.with(|ui| {
        let ui = ui.borrow();
        if let Some(e) = &ui.error { view.toned_text(&short(e), TextStyle::Body, Tone::Error); }
        if let Some(session) = &ui.exchange { session.render(&mut view); return; }
        if let Some(draft) = &ui.draft { render_editor(&mut view, draft); return; }
        if let Some(notice) = &ui.notice { view.toned_text(notice, TextStyle::Body, Tone::Success); }
        if ui.managing {
            if let Some(filename) = &ui.last_export { exchange_ui::render_last_export(&mut view, filename); }
        }
        let store = match &store {
            Ok(s) => s,
            Err(e) => {
                view.toned_text(&short(e), TextStyle::Body, Tone::Error).button("refresh", "Retry", None);
                return;
            }
        };
        if ui.managing { render_manage(&mut view, store); }
        else { render_bar(&mut view, store); }
    });
    api::update_view(PANEL, &view.build())
}
fn render_bar(view: &mut ViewBuilder, store: &Store) {
    view.nested(true, |r| {
        button(r, "add", "", Some("plus"), "Add task", false);
        button(r, "manage", "", Some("settings"), "Manage tasks and appearance", false);
    }).divider();
    if store.tasks.is_empty() { view.text("No tasks. Add one with +.", TextStyle::Muted); }
    view.scrolling(|v| {
        for task in &store.tasks {
            let (label, icon) = match store.button_style {
                ButtonStyle::Icon => ("", Some(task.icon.as_str())),
                ButtonStyle::Label => (task.label.as_str(), None),
                ButtonStyle::IconAndLabel => (task.label.as_str(), Some(task.icon.as_str())),
            };
            button(v, &format!("run-{}", task.id), label, icon, &task.label, false);
        }
    });
}
fn render_manage(view: &mut ViewBuilder, store: &Store) {
    view.nested(true, |r| {
        button(r,"back","",Some("arrow_left"),"Back to task bar",false);
        r.text("Tasks",TextStyle::Heading).spacer();
        button(r,"add","",Some("plus"),"New task",store.tasks.len()>=model::MAX_TASKS);
        button(r,"export","",Some("arrow_up"),"Export tasks",store.tasks.is_empty());
    }).divider();
    view.text("Button style", TextStyle::Muted).select("style", ButtonStyle::OPTIONS, Some(store.button_style.key()));
    view.scrolling(|v| {
        for (index, task) in store.tasks.iter().enumerate() {
            let mut row=api::list_row(&format!("edit-{}",task.id),&task.label,None);
            row.icon=Some(task.icon.clone());
            v.push(NodeKind::ListItem(row));
            let mut menu=vec![("run","Run"),("edit","Edit"),("copy","Duplicate")];
            if index>0 {menu.push(("up","Move up"));}
            if index+1<store.tasks.len(){menu.push(("down","Move down"));}
            menu.push(("delete","Delete"));v.menu(&menu);
        }
    }).divider().text(&format!("{} task(s)",store.tasks.len()),TextStyle::Muted);
}
fn field(view: &mut ViewBuilder, id: &str, title: &str, value: &str) {
    view.text(title, TextStyle::Heading).button(id, &short(value), None);
}
fn render_editor(view: &mut ViewBuilder, draft: &Draft) {
    let t = &draft.task;
    view.text(if draft.existing.is_some() { "Edit task" } else { "New task" }, TextStyle::Heading)
        .text("Click a field to edit it. Save applies the changes.", TextStyle::Muted);
    view.scrolling(|v| {
        field(v, "field-label", "Name", if t.label.is_empty() { "Set name…" } else { &t.label });
        field(v, "field-command", "Executable", if t.command.is_empty() { "Set executable…" } else { &t.command });
        v.nested(true, |r| {r.text("Arguments",TextStyle::Muted).spacer();button(r,"add-arg","",Some("plus"),"Add argument",false);});
        for (i,arg) in t.args.iter().enumerate(){v.nested(true,|r| {r.button(&format!("arg-{i}"),&if arg.is_empty(){"(empty argument)".into()}else{short(arg)},None).spacer();button(r,&format!("remove-arg-{i}"),"",Some("trash"),"Remove argument",false);});}
        field(v, "field-cwd", "Working directory", t.cwd.as_deref().unwrap_or("Current workspace (first root)"));
        v.nested(true, |r| {r.text("Environment",TextStyle::Muted).spacer();button(r,"add-env","",Some("plus"),"Add environment variable",false);});
        for (i,(key,val)) in t.env.iter().enumerate(){v.text(key,TextStyle::Muted).nested(true,|r| {r.button(&format!("env-{i}"),&if val.is_empty(){"(empty value)".into()}else{short(val)},None).spacer();button(r,&format!("remove-env-{i}"),"",Some("trash"),"Remove variable",false);});}
        v.text("Icon", TextStyle::Heading).select("field-icon", ICONS, Some(&t.icon))
            .text("Terminal", TextStyle::Heading).select("field-reveal", Reveal::OPTIONS, Some(t.reveal.key()));
        v.text("Environment values are stored as plaintext. Leave cwd empty for Windows → Linux SSH.", TextStyle::Muted);
    });
    view.nested(true, |r| { r.button("cancel", "Cancel", None).button("save", "Save", Some("check")); });
}
fn draft() -> api::Result<Draft> { UI.with(|ui| ui.borrow().draft.clone().ok_or_else(|| "No active task editor".into())) }
fn set_draft(value: Option<Draft>) { UI.with(|ui| ui.borrow_mut().draft = value); }
fn manage(value: bool) { UI.with(|ui| ui.borrow_mut().managing = value); }
fn prompt(label: &str) -> api::Result<Option<String>> { api::prompt_input(label, None) }
fn edit_field(id: &str) -> api::Result<()> {
    let mut d = draft()?;
    // One native prompt per field, avoiding the host text-input debounce race.
    // Dismissal leaves the previous value intact. Prompts cannot be prefilled.
    let label = match id {
        "field-label" => "New task name",
        "field-command" => "Executable (not a shell command line)",
        "field-args" => "Arguments as JSON array, e.g. [\"--flag\",\"a b\"]",
        "field-cwd" => "Absolute working directory, empty to use first root",
        "field-env" => "Environment as JSON object, e.g. {\"MODE\":\"dev\"}",
        _ => return Ok(()),
    };
    let Some(value) = prompt(label)? else { return Ok(()); };
    match id {
        "field-label" => d.task.label = value,
        "field-command" => d.task.command = value,
        "field-args" => d.task.args = serde_json::from_str(&value).map_err(|e| format!("Expected JSON array of strings: {e}"))?,
        "field-cwd" => d.task.cwd = if value.trim().is_empty() { None } else { Some(value) },
        "field-env" => d.task.env = serde_json::from_str(&value).map_err(|e| format!("Expected JSON object with string values: {e}"))?,
        _ => {},
    }
    set_draft(Some(d));
    Ok(())
}
fn spawn(task: &Task) -> api::Result<()> {
    task.validate()?;
    // No implicit execution, no shell parsing, and no captured workspace.
    // Lathe chooses the active workspace and its first visible root when cwd is None.
    api::spawn_task(&TaskSpec {
        label: task.terminal_label(), command: task.command.clone(), args: task.args.clone(), cwd: task.cwd.clone(),
        env: task.env.clone().into_iter().collect(),
        reveal: match task.reveal { Reveal::Always => TaskReveal::Always, Reveal::NoFocus => TaskReveal::NoFocus, Reveal::Never => TaskReveal::Never },
    })
}
fn clicked(id: &str) -> api::Result<()> {
    if matches!(id,"add-arg"|"add-env") || ["arg-","env-","remove-arg-","remove-env-"].iter().any(|prefix|id.starts_with(*prefix)) {
        let mut d=draft()?;
        match id {
            "add-arg"=>{if let Some(value)=prompt("Argument (one argv element)")?{d.task.args.push(value);}},
            "add-env"=>{if let Some(key)=prompt("Environment variable name")?{if key.is_empty()||key.contains('=')||key.contains('\0')||d.task.env.contains_key(&key){return Err("Invalid or duplicate variable".into());}if let Some(value)=prompt("Environment value")?{d.task.env.insert(key,value);}}},
            _=>{let (kind,index)=id.rsplit_once('-').ok_or("Invalid row")?;let i:usize=index.parse().map_err(|_|"Invalid row index")?;match kind {
                "arg"=>{let value=d.task.args.get_mut(i).ok_or("Stale argument")?;if let Some(s)=api::prompt_input("Argument",Some(value))?{*value=s;}},
                "remove-arg"=>{if i>=d.task.args.len(){return Err("Stale argument".into());}d.task.args.remove(i);},
                "env"=>{let value=d.task.env.values_mut().nth(i).ok_or("Stale variable")?;if let Some(s)=api::prompt_input("Environment value",Some(value))?{*value=s;}},
                "remove-env"=>{let key=d.task.env.keys().nth(i).ok_or("Stale variable")?.clone();d.task.env.remove(&key);},
                _=>return Err("Unknown editor action".into()),
            }}
        }set_draft(Some(d));return Ok(());
    }
    match id {
        "export" => begin_export()?,
        "open-last-export" => open_last_export()?,
        "refresh" => {},
        "manage" => manage(true),
        "back" => manage(false),
        "add" => {
            let s = storage::load()?;
            if s.tasks.len() >= model::MAX_TASKS { return Err("Task limit reached".into()); }
            set_draft(Some(Draft { existing: None, task: Task::blank(s.next_id) }));
        },
        "cancel" => set_draft(None),
        "save" => {
            let d = draft()?;
            let mut s = storage::load()?;
            s.save_task(d.task, d.existing)?;
            storage::save(&s)?;
            set_draft(None);
        },
        field if field.starts_with("field-") => edit_field(field)?,
        _ => {
            let Some((action, id)) = id.split_once('-') else { return Ok(()); };
            let Ok(id) = id.parse::<u64>() else { return Ok(()); };
            let mut s = storage::load()?;
            match action {
                "run" => spawn(s.get(id)?)?,
                "edit" => set_draft(Some(Draft { existing: Some(id), task: s.get(id)?.clone() })),
                "copy" => {
                    let mut task = s.get(id)?.clone();
                    task.label = format!("{} copy", task.label.chars().take(75).collect::<String>());
                    set_draft(Some(Draft { existing: None, task }));
                },
                "up" | "down" => { s.move_task(id, action == "up")?; storage::save(&s)?; },
                "delete" => {
                    let items = [api::PickItem { id: "delete".into(), label: "Delete task".into(), detail: Some(s.get(id)?.label.clone()) }, api::PickItem { id: "cancel".into(), label: "Cancel".into(), detail: None }];
                    if api::quick_pick("Delete task?", &items)?.as_deref() == Some("delete") { s.remove(id)?; storage::save(&s)?; }
                },
                _ => {},
            }
        },
    }
    Ok(())
}
fn selected(id: &str, value: &str) -> api::Result<()> {
    match id {
        "style" => { let mut s = storage::load()?; s.button_style = ButtonStyle::parse(value)?; storage::save(&s)?; },
        "field-icon" => {
            if !ICONS.iter().any(|(name, _)| *name == value) { return Err("Unknown icon".into()); }
            let mut d = draft()?; d.task.icon = value.into(); set_draft(Some(d));
        },
        "field-reveal" => { let mut d = draft()?; d.task.reveal = Reveal::parse(value)?; set_draft(Some(d)); },
        _ => {},
    }
    Ok(())
}
fn on_event(id: &str, event: &ViewEvent) -> api::Result<()> {
    let result = if id.starts_with("exchange-") { exchange_event(id, event) } else if UI.with(|ui| ui.borrow().exchange.is_some()) { Err("Finish or cancel the current exchange first".into()) } else { match event { ViewEvent::Clicked => clicked(id), ViewEvent::Selected(value) => selected(id, value), ViewEvent::MenuChosen(action) if id.starts_with("edit-") && matches!(action.as_str(),"run"|"edit"|"copy"|"up"|"down"|"delete") => clicked(&format!("{}-{}",action,&id[5..])), _ => return Ok(()) } };
    UI.with(|ui| ui.borrow_mut().error = result.err());
    render()
}
struct Sidebar;
impl zed::Extension for Sidebar {
    fn new() -> Self {
        api::register_panel(PANEL, "Sidebar", Some("bolt_outlined"), DockSide::Left).expect("register Sidebar panel");
        api::register_command("import-file", "Import from Active File", import_file).expect("register import");
        api::register_command("export", "Export Tasks", begin_export).expect("register export");
        api::register_command("refresh", "Refresh", render).expect("register Sidebar refresh");
        api::register_command("cancel-pending", "Cancel Pending Operation", cancel_pending).expect("register cancel command");
        api::register_command("open-last-export", "Open Last Export (Local Window)", open_last_export).expect("register export opener");
        api::on_surface_event(|event| match event { SurfaceEvent::ViewShown(id) if id == PANEL => render(), _ => Ok(()) });
        api::on_view_event(|view, id, event| if view == PANEL { on_event(id, event) } else { Ok(()) });
        Self
    }
}
zed::register_extension!(Sidebar);

fn ensure_no_draft() -> api::Result<()> {
    let pending = UI.with(|ui| {
        let ui = ui.borrow();
        Pending::from_state(ui.draft.is_some(), ui.exchange.as_ref().map(|s| s.importing))
    });
    if let Some(p) = pending {
        Err(format!("Pending {}. Use Toggle Sidebar or Sidebar: Cancel Pending Operation in the command palette.", p.label()))
    } else { Ok(()) }
}

fn discard_pending(ui: &mut Ui) -> bool {
    let had_draft = ui.draft.take().is_some();
    let had_exchange = ui.exchange.take().is_some();
    ui.error = None;
    had_draft || had_exchange
}

fn cancel_pending() -> api::Result<()> {
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        if discard_pending(&mut ui) { ui.notice = Some("Pending operation cancelled; no changes saved.".into()); }
    });
    render()
}

fn open_last_export() -> api::Result<()> {
    let filename = UI.with(|ui| ui.borrow().last_export.clone()).ok_or("No export in this IDE session")?;
    exchange_ui::open_export(&filename)
}

pub fn import_file() -> api::Result<()> {
    ensure_no_draft()?;
    storage::load()?;
    let buffer = api::active_buffer()?.ok_or("Open the exchange JSON in a text editor, then invoke Import from Active File")?;
    let entries = exchange::parse(&buffer.text)?;
    UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.error = None; ui.notice = None; ui.exchange = Some(Session::new(entries, true)); });
    render()
}

pub fn begin_export() -> api::Result<()> {
    ensure_no_draft()?;
    let store = storage::load()?;
    if store.tasks.is_empty() { return Err("Nothing to export".into()); }
    let entries = store.tasks.iter().map(exchange::Portable::from).collect();
    UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.error = None; ui.notice = None; ui.exchange = Some(Session::new(entries, false)); });
    render()
}

fn exchange_event(id: &str, event: &ViewEvent) -> api::Result<()> {
    let action = UI.with(|ui| ui.borrow_mut().exchange.as_mut().ok_or("No active exchange")?.event(id, event))?;
    match action {
        Action::Changed => {},
        Action::Cancel => UI.with(|ui| ui.borrow_mut().exchange = None),
        Action::Commit => {
            let session = UI.with(|ui| ui.borrow().exchange.clone()).ok_or("No active exchange")?;
            let entries = session.chosen();
            let notice = if session.importing {
                let (next, count) = exchange::merge(&storage::load()?, &entries)?;
                if count > 0 { storage::save(&next)?; }
                format!("Imported {count}; skipped {} identical. Nothing executed.", entries.len() - count)
            } else {
                let path = exchange::export(entries)?;
                UI.with(|ui| ui.borrow_mut().last_export = Some(path.clone()));
                format!("Exported {path}")
            };
            UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.exchange = None; ui.notice = Some(notice); ui.managing = true; });
        },
    }
    Ok(())
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn cancel_drops_editor_and_keeps_other_ui_state() {
        let mut ui = Ui::default();
        ui.managing = true;
        ui.draft = Some(Draft { existing: None, task: Task::blank(1) });
        ui.last_export = Some("sidebar-export-1.json".into());
        assert!(discard_pending(&mut ui));
        assert!(ui.draft.is_none() && ui.exchange.is_none() && ui.managing);
        assert!(ui.last_export.is_some());
        assert!(!discard_pending(&mut ui));
    }
}
