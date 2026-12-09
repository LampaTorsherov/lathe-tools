use lathe_extension_api as api;
use api::{ButtonNode, DockSide, NodeKind, SurfaceEvent, TaskReveal, TaskSpec, TextStyle, Tone, ViewBuilder, ViewEvent};
use zed_extension_api as zed;
use std::cell::{Cell, RefCell};
use exchange_ui::{Action, Pending, Session};

mod model;
mod storage;
mod exchange;
#[path = "../../../common/exchange_ui.rs"]
mod exchange_ui;
use model::{ButtonStyle, ICONS, Reveal, Store, Task};

const PANEL: &str = "sidebar";

#[derive(Clone)]
struct Draft { original: Option<Task>, task: Task, token: u64, review: bool, env_key: String }
impl Draft {
    fn new(task: Task, original: Option<Task>) -> Self { Self { original, task, token: next_token(), review: false, env_key: String::new() } }
    fn id(&self, field: &str) -> String { format!("draft-{}-{field}",self.token) }
    fn renew(&mut self) { self.token=next_token(); }
}
fn next_token()->u64 { TOKEN.with(|t| { let n=t.get().wrapping_add(1);t.set(n);n }) }
#[derive(Default)]
struct Ui { managing: bool, draft: Option<Draft>, exchange: Option<Session<exchange::Portable>>, last_export: Option<String> }
thread_local! { static TOKEN: Cell<u64> = const { Cell::new(0) }; static UI: RefCell<Ui> = RefCell::new(Ui::default()); }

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
        if let Some(session) = &ui.exchange { session.render(&mut view); return; }
        if let Some(draft) = &ui.draft { render_editor(&mut view, draft); return; }
        if ui.managing {
            if let Some(filename) = &ui.last_export { let _ = filename; view.button("open-last-export", "Open last export (local window)", Some("file")); }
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
fn field(v: &mut ViewBuilder, d:&Draft, id: &str, title: &str, value: &str, placeholder:&str) {
    v.text(title,TextStyle::Muted).text_input(&d.id(id),value,Some(placeholder));
}
fn render_editor(v:&mut ViewBuilder,d:&Draft){
    let t=&d.task;
    v.text(if d.original.is_some(){"Edit task"}else{"New task"},TextStyle::Heading);
    if d.review {
        v.text("Review exact values before saving.",TextStyle::Muted);
        v.scrolling(|v| exchange_ui::render_values(v,&serde_json::to_value(exchange::Portable::from(t)).unwrap_or_default()));
        v.nested(true,|r| {r.button(&d.id("back"),"Back",None);r.button(&d.id("commit"),"Save",Some("check"));});
        return;
    }
    v.scrolling(|v| {
        field(v,d,"label","Name",&t.label,"Task name");
        field(v,d,"command","Executable",&t.command,"Executable, not a command line");
        v.text("Arguments",TextStyle::Heading);
        for (i,arg) in t.args.iter().enumerate(){
            v.text(&format!("Argument {}",i+1),TextStyle::Muted);
            v.text_input(&d.id(&format!("arg-{i}")),arg,Some("Argument (empty allowed)"));
            button(v,&d.id(&format!("remove-arg-{i}")),&format!("Remove argument {}",i+1),None,"Remove argument",false);
        }
        button(v,&d.id("add-arg"),"Add argument",Some("plus"),"Add argv element",t.args.len()>=128);
        v.divider();field(v,d,"cwd","Working directory",t.cwd.as_deref().unwrap_or(""),"Current workspace (empty)");
        v.text("Environment",TextStyle::Heading);
        for (i,(key,val)) in t.env.iter().enumerate(){
            v.text(key,TextStyle::Muted);
            v.text_input(&d.id(&format!("env-{i}")),val,Some("Value"));
            button(v,&d.id(&format!("remove-env-{i}")),"Remove variable",None,"Remove variable",false);
        }
        v.text_input(&d.id("env-key"),&d.env_key,Some("New variable name"));
        button(v,&d.id("add-env"),"Add variable",Some("plus"),"Add environment variable",t.env.len()>=128);
        v.divider().text("Icon",TextStyle::Muted).select(&d.id("icon"),ICONS,Some(&t.icon));
        v.text("Terminal",TextStyle::Muted).select(&d.id("reveal"),Reveal::OPTIONS,Some(t.reveal.key()));
        v.text("Enter applies a field. Environment values are stored as plaintext.",TextStyle::Muted);
    });
    v.nested(true,|r| {r.button(&d.id("cancel"),"Cancel",None);r.button(&d.id("review"),"Review & Save",Some("check"));});
}
fn draft() -> api::Result<Draft> { UI.with(|ui| ui.borrow().draft.clone().ok_or_else(|| "No active task editor".into())) }
fn set_draft(value: Option<Draft>) { UI.with(|ui| ui.borrow_mut().draft = value); }
fn manage(value: bool) { UI.with(|ui| ui.borrow_mut().managing = value); }
fn notice(message:&str) { let _=api::show_notification(api::NotificationLevel::Info,message); }
fn index(key:&str)->api::Result<(&str,usize)>{let(k,i)=key.rsplit_once('-').ok_or("Invalid field")?;Ok((k,i.parse().map_err(|_|"Invalid row index")?))}
fn draft_event(id:&str,event:&ViewEvent)->api::Result<bool>{
    let mut d=match draft(){Ok(d)=>d,Err(_)=>return Ok(false)};
    let prefix=d.id("");let Some(key)=id.strip_prefix(prefix.as_str()) else{return Ok(false);};
    if d.review {
        match (key,event){
            ("back",ViewEvent::Clicked)=>{d.review=false;d.renew();set_draft(Some(d));},
            ("commit",ViewEvent::Clicked)=>{let mut s=storage::load()?;let existing=if let Some(original)=&d.original{if s.get(original.id)?!=original{return Err("Task changed; reopen editor".into());}Some(original.id)}else{None};s.save_task(d.task,existing)?;storage::save(&s)?;set_draft(None);notice("Task saved.");},
            _=>return Ok(false),
        }return Ok(true);
    }
    let t=&mut d.task;
    if let ViewEvent::InputChanged(value)|ViewEvent::Submitted(value)=event {
        if value.chars().count()>2000||value.contains('\0'){return Err("Field too long or contains NUL".into());}
        match key {
            "label"=>t.label=value.clone(),"command"=>t.command=value.clone(),"cwd"=>t.cwd=if value.trim().is_empty(){None}else{Some(value.clone())},"env-key"=>d.env_key=value.clone(),
            _=>{let(k,i)=index(key)?;match k{"arg"=>*t.args.get_mut(i).ok_or("Stale argument")?=value.clone(),"env"=>*t.env.values_mut().nth(i).ok_or("Stale environment row")?=value.clone(),_=>return Ok(false)}}
        }
        set_draft(Some(d));return Ok(false);
    }
    match (key,event) {
        ("cancel",ViewEvent::Clicked)=>{set_draft(None);return Ok(true);},
        ("review",ViewEvent::Clicked)=>{t.validate()?;if serde_json::to_vec(t).map_err(|e|e.to_string())?.len()>exchange_ui::MAX_ENTRY{return Err("Task exceeds 8 KiB".into());}d.review=true;},
        ("icon",ViewEvent::Selected(v))=>{if !ICONS.iter().any(|(k,_)|*k==v.as_str()){return Err("Unknown icon".into());}t.icon=v.clone();},
        ("reveal",ViewEvent::Selected(v))=>t.reveal=Reveal::parse(v)?,
        ("add-arg",ViewEvent::Clicked)=>{if t.args.len()>=128{return Err("Too many arguments".into());}t.args.push(String::new());},
        ("add-env",ViewEvent::Clicked)=>{let k=d.env_key.trim();if t.env.len()>=128||k.is_empty()||k.contains('=')||k.contains('\0')||t.env.contains_key(k){return Err("Invalid or duplicate environment name, or limit reached".into());}t.env.insert(k.into(),String::new());d.env_key.clear();},
        (key,ViewEvent::Clicked) if key.starts_with("remove-")=>{let(k,i)=index(&key[7..])?;match k{"arg"=>{if i>=t.args.len(){return Err("Stale argument".into());}t.args.remove(i);},"env"=>{let k=t.env.keys().nth(i).ok_or("Stale environment row")?.clone();t.env.remove(&k);},_=>return Ok(false)}},
        _=>return Ok(false),
    }
    d.renew();set_draft(Some(d));Ok(true)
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
    match id {
        "export" => begin_export()?,
        "open-last-export" => open_last_export()?,
        "refresh" => {},
        "manage" => manage(true),
        "back" => manage(false),
        "add" => {
            let s = storage::load()?;
            if s.tasks.len() >= model::MAX_TASKS { return Err("Task limit reached".into()); }
            set_draft(Some(Draft::new(Task::blank(s.next_id),None)));
        },
        _ => {
            let Some((action, id)) = id.split_once('-') else { return Ok(()); };
            let Ok(id) = id.parse::<u64>() else { return Ok(()); };
            let mut s = storage::load()?;
            match action {
                "run" => spawn(s.get(id)?)?,
                "edit" => set_draft(Some(Draft::new(s.get(id)?.clone(),Some(s.get(id)?.clone())))),
                "copy" => {
                    let mut task = s.get(id)?.clone();
                    task.label = format!("{} copy", task.label.chars().take(75).collect::<String>());
                    set_draft(Some(Draft::new(task,None)));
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
        _ => {},
    }
    Ok(())
}
fn on_event(id: &str, event: &ViewEvent) -> api::Result<()> {
    let result=if id.starts_with("exchange-"){exchange_event(id,event).map(|_|true)}else if id.starts_with("draft-"){draft_event(id,event)}else if UI.with(|ui| {let ui=ui.borrow();ui.exchange.is_some()||ui.draft.is_some()}) {Ok(false)}else{match event {ViewEvent::Clicked=>clicked(id).map(|_|true),ViewEvent::Selected(value)=>selected(id,value).map(|_|true),ViewEvent::MenuChosen(action) if id.starts_with("edit-")&&matches!(action.as_str(),"run"|"edit"|"copy"|"up"|"down"|"delete")=>clicked(&format!("{}-{}",action,&id[5..])).map(|_|true),_=>Ok(false)}};
    match result {Ok(true)=>render(),Ok(false)=>Ok(()),Err(e)=>api::show_notification(api::NotificationLevel::Error,&e)}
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
    had_draft || had_exchange
}

fn cancel_pending() -> api::Result<()> {
    if UI.with(|ui|discard_pending(&mut ui.borrow_mut())) { notice("Pending operation cancelled; no changes saved."); }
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
    UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.exchange = Some(Session::new(entries, true)); });
    render()
}

pub fn begin_export() -> api::Result<()> {
    ensure_no_draft()?;
    let store = storage::load()?;
    if store.tasks.is_empty() { return Err("Nothing to export".into()); }
    let entries = store.tasks.iter().map(exchange::Portable::from).collect();
    UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.exchange = Some(Session::new(entries, false)); });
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
            let message = if session.importing {
                let (next, count) = exchange::merge(&storage::load()?, &entries)?;
                if count > 0 { storage::save(&next)?; }
                format!("Imported {count}; skipped {} identical. Nothing executed.", entries.len() - count)
            } else {
                let path = exchange::export(entries)?;
                UI.with(|ui| ui.borrow_mut().last_export = Some(path.clone()));
                format!("Exported {}",exchange_ui::export_path(&path).unwrap_or(path))
            };
            UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.exchange = None; ui.managing = true; });
            notice(&message);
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
        ui.draft = Some(Draft::new(Task::blank(1),None));
        ui.last_export = Some("sidebar-export-1.json".into());
        assert!(discard_pending(&mut ui));
        assert!(ui.draft.is_none() && ui.exchange.is_none() && ui.managing);
        assert!(ui.last_export.is_some());
        assert!(!discard_pending(&mut ui));
    }
}
