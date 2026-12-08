use crate::{exchange, exchange_ui::{self, Action, Pending, Session}};
use crate::{PANEL, pick_profile, profiles::{MAX_PROFILES, Profile, Reveal, Store}, refresh_status, spawn, storage};
use lathe_extension_api::{self as api, ButtonNode, NodeKind, PickItem, TextStyle, Tone, ViewBuilder, ViewEvent};
use std::cell::RefCell;

#[derive(Clone)]
struct Draft {
    existing: Option<u64>,
    profile: Profile,
}

#[derive(Default)]
struct Ui {
    draft: Option<Draft>,
    filter: Option<String>,
    error: Option<String>,
    notice: Option<String>,
    exchange: Option<Session<exchange::Portable>>,
    last_export: Option<String>,
}

thread_local! {
    static UI: RefCell<Ui> = RefCell::new(Ui::default());
}

pub fn short(value: &str, max: usize) -> String {
    if value.chars().count() <= max { value.into() }
    else { format!("{}…", value.chars().take(max.saturating_sub(1)).collect::<String>()) }
}

fn button(view: &mut ViewBuilder, id: &str, label: &str, icon: Option<&str>, disabled: bool) {
    view.push(NodeKind::Button(ButtonNode {
        id: id.into(), label: label.into(), icon: icon.map(str::to_string), tooltip: None, disabled,
    }));
}

pub fn render() -> api::Result<()> {
    let store = storage::load();
    let mut view = ViewBuilder::column();
    UI.with(|ui| {
        let ui = ui.borrow();
        view.text("Run Configurations", TextStyle::Heading)
            .text("Client-global profiles. Run targets the active workspace.", TextStyle::Muted);
        if let Some(error) = &ui.error {
            view.toned_text(&short(error, 500), TextStyle::Body, Tone::Error);
        }
        // An unsaved operation must remain reachable even if the private
        // store later becomes unreadable. Cancel never needs storage.
        if let Some(session) = &ui.exchange { session.render(&mut view); return; }
        if let Some(draft) = &ui.draft { render_editor(&mut view, draft); return; }
        if let Some(notice) = &ui.notice { view.toned_text(notice, TextStyle::Body, Tone::Success); }
        if let Some(filename) = &ui.last_export { exchange_ui::render_last_export(&mut view, filename); }
        let store = match &store {
            Ok(store) => store,
            Err(error) => {
                view.toned_text(&short(error, 500), TextStyle::Body, Tone::Error)
                    .button("refresh", "Retry", None);
                return;
            }
        };
        render_profiles(&mut view, store, ui.filter.as_deref());
    });
    api::update_view(PANEL, &view.build())
}

fn render_profiles(view: &mut ViewBuilder, store: &Store, filter: Option<&str>) {
    if let Some(profile) = store.active() {
        view.text(&format!("[{}] {}", profile.category, profile.label), TextStyle::Body);
        view.nested(true, |r| {
            r.button(&format!("run-{}", profile.id), "Run", Some("play_filled"))
                .button("pick", "Select", None)
                .button(&format!("edit-{}", profile.id), "Edit", None);
        });
    } else {
        view.text("No active profile", TextStyle::Muted);
        button(view, "pick", "Select profile", None, false);
    }
    view.divider().nested(true, |r| {
        button(r, "add", "New", Some("plus"), store.profiles.len() >= MAX_PROFILES);
        r.button("filter", &format!("Category: {}", short(filter.unwrap_or("All"), 24)), None);
    });
    view.button("export", "Export…", None).text("Import: open JSON and use Import from Active File in the command palette.", TextStyle::Muted);
    view.scrolling(|v| {
        for p in store.profiles.iter().filter(|p| filter.is_none_or(|f| f == p.category.as_str())) {
            let mut item = api::list_row(&format!("select-{}", p.id), &p.label,
                Some(&format!("[{}] · {}", p.category, short(&p.command, 100))));
            item.selected = store.active == Some(p.id);
            v.push(NodeKind::ListItem(item));
            v.nested(true, |r| {
                r.button(&format!("manage-edit-{}", p.id), "Edit", None)
                    .button(&format!("copy-{}", p.id), "Clone", None)
                    .button(&format!("delete-{}", p.id), "Delete", None);
            });
        }
    });
    if store.profiles.is_empty() {
        view.text("Create a profile to get started.", TextStyle::Muted);
    } else if !store.profiles.iter().any(|p| filter.is_none_or(|f| f == p.category.as_str())) {
        view.text("No profiles in this category.", TextStyle::Muted);
    }
}

fn field(view: &mut ViewBuilder, id: &str, title: &str, value: &str) {
    view.text(title, TextStyle::Heading).button(id, &short(value, 150), None);
}

fn render_editor(view: &mut ViewBuilder, draft: &Draft) {
    let p = &draft.profile;
    view.text(if draft.existing.is_some() { "Edit profile" } else { "New profile" }, TextStyle::Heading)
        .text("Click a field to edit it; Save commits the draft.", TextStyle::Muted);
    view.scrolling(|v| {
        field(v, "field-label", "Name", if p.label.is_empty() { "Set name…" } else { &p.label });
        field(v, "field-category", "Category", &p.category);
        field(v, "field-command", "Executable", if p.command.is_empty() { "Set executable…" } else { &p.command });
        field(v, "field-args", "Arguments (JSON array)", &serde_json::to_string(&p.args).unwrap_or_default());
        field(v, "field-cwd", "Working directory", p.cwd.as_deref().unwrap_or("Current workspace (first root)"));
        field(v, "field-env", "Environment (JSON object)", &format!("{} variable(s)", p.env.len()));
        v.text("Terminal", TextStyle::Heading).select("field-reveal", Reveal::OPTIONS, Some(p.reveal.key()));
        v.text("Environment is plaintext. For Windows → Linux SSH, leave cwd empty.", TextStyle::Muted);
    });
    view.nested(true, |r| { r.button("cancel", "Cancel", None).button("save", "Save", Some("check")); });
}

fn draft() -> api::Result<Draft> {
    UI.with(|ui| ui.borrow().draft.clone().ok_or_else(|| "No active profile editor".into()))
}

fn set_draft(value: Option<Draft>) {
    UI.with(|ui| ui.borrow_mut().draft = value);
}

fn start_draft(profile: Profile, existing: Option<u64>) -> api::Result<()> {
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        if ui.draft.is_some() || ui.exchange.is_some() { return Err("Finish or cancel the current editor or exchange first".into()); }
        ui.error = None;
        ui.draft = Some(Draft { existing, profile });
        Ok(())
    })
}

pub fn pending() -> Option<Pending> {
    UI.with(|ui| {
        let ui = ui.borrow();
        Pending::from_state(ui.draft.is_some(), ui.exchange.as_ref().map(|s| s.importing))
    })
}

pub fn ensure_no_draft() -> api::Result<()> {
    if let Some(p) = pending() {
        Err(format!("Pending {}. Use the status picker, Toggle Run Configurations, or Cancel Pending Operation.", p.label()))
    } else { Ok(()) }
}

// This is an explicit user action. A hidden panel never implicitly drops
// the review snapshot or draft. No disk reads/writes are needed to discard it.
fn discard_pending(ui: &mut Ui) -> bool {
    let had_draft = ui.draft.take().is_some();
    let had_exchange = ui.exchange.take().is_some();
    ui.error = None;
    had_draft || had_exchange
}

pub fn cancel_pending() -> api::Result<()> {
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        if discard_pending(&mut ui) { ui.notice = Some("Pending operation cancelled; no changes saved.".into()); }
    });
    crate::refresh()
}

pub fn open_last_export() -> api::Result<()> {
    let filename = UI.with(|ui| ui.borrow().last_export.clone()).ok_or("No export in this IDE session")?;
    exchange_ui::open_export(&filename)
}

pub fn begin_new() -> api::Result<()> {
    ensure_no_draft()?;
    if storage::load()?.profiles.len() >= MAX_PROFILES { return Err("Profile limit reached".into()); }
    start_draft(Profile::blank(), None)
}

pub fn begin_edit(profile: Profile) -> api::Result<()> {
    let id = profile.id;
    start_draft(profile, Some(id))
}

fn edit_field(id: &str) -> api::Result<()> {
    let mut d = draft()?;
    let label = match id {
        "field-label" => "New profile name",
        "field-category" => "Category: Run / Test / Coverage / Benchmark / Build / custom",
        "field-command" => "Executable (not a shell command line)",
        "field-args" => "Arguments as JSON array, e.g. [\"--flag\",\"a b\"]",
        "field-cwd" => "Absolute working directory, empty for first root",
        "field-env" => "Environment as JSON object, e.g. {\"MODE\":\"dev\"}",
        _ => return Ok(()),
    };
    let Some(value) = api::prompt_input(label, None)? else { return Ok(()); };
    match id {
        "field-label" => d.profile.label = value,
        "field-category" => d.profile.category = value.trim().into(),
        "field-command" => d.profile.command = value,
        "field-args" => d.profile.args = serde_json::from_str(&value).map_err(|e| format!("Expected JSON array of strings: {e}"))?,
        "field-cwd" => d.profile.cwd = if value.trim().is_empty() { None } else { Some(value) },
        "field-env" => d.profile.env = serde_json::from_str(&value).map_err(|e| format!("Expected JSON object with string values: {e}"))?,
        _ => {},
    }
    set_draft(Some(d));
    Ok(())
}

fn choose_filter(store: &Store) -> api::Result<()> {
    let categories = store.categories();
    let mut items = vec![PickItem { id: "all".into(), label: "All categories".into(), detail: None }];
    items.extend(categories.iter().enumerate().map(|(i, category)| PickItem {
        id: i.to_string(), label: (*category).to_string(), detail: None,
    }));
    if let Some(id) = api::quick_pick("Filter profiles by category", &items)? {
        let filter = if id == "all" { None } else {
            Some(categories.get(id.parse::<usize>().map_err(|_| "Invalid category selection")?)
                .ok_or("Unknown category")?.to_string())
        };
        UI.with(|ui| ui.borrow_mut().filter = filter);
    }
    Ok(())
}

fn clicked(id: &str) -> api::Result<()> {
    match id {
        "export" => begin_export()?,
        "open-last-export" => open_last_export()?,
        "refresh" => {},
        "cancel" => set_draft(None),
        "save" => {
            let d = draft()?;
            let mut store = storage::load()?;
            store.save_profile(d.profile, d.existing)?;
            storage::save(&store)?;
            set_draft(None);
        },
        field if field.starts_with("field-") => edit_field(field)?,
        _ => {
            ensure_no_draft()?;
            let mut store = storage::load()?;
            match id {
                "add" => {
                    if store.profiles.len() >= MAX_PROFILES { return Err("Profile limit reached".into()); }
                    start_draft(Profile::blank(), None)?;
                },
                "pick" => pick_profile()?,
                "filter" => choose_filter(&store)?,
                _ => {
                    let (action, id) = id.rsplit_once('-').ok_or("Unknown profile action")?;
                    let id = id.parse::<u64>().map_err(|_| "Invalid profile ID")?;
                    match action {
                        "select" => { store.select(id)?; storage::save(&store)?; },
                        "run" => {
                            // Reject stale Run buttons rather than running a changed selection.
                            if store.active != Some(id) { return Err("Active profile changed. Select again before running.".into()); }
                            spawn(store.get(id)?)?;
                        },
                        "edit" | "manage-edit" => begin_edit(store.get(id)?.clone())?,
                        "copy" => {
                            if store.profiles.len() >= MAX_PROFILES { return Err("Profile limit reached".into()); }
                            let mut p = store.get(id)?.clone();
                            p.id = 0;
                            p.label = format!("{} copy", p.label.chars().take(75).collect::<String>());
                            start_draft(p, None)?;
                        },
                        "delete" => {
                            let items = [
                                PickItem { id: "delete".into(), label: "Delete profile".into(), detail: Some(store.get(id)?.label.clone()) },
                                PickItem { id: "cancel".into(), label: "Cancel".into(), detail: None },
                            ];
                            if api::quick_pick("Delete profile?", &items)?.as_deref() == Some("delete") {
                                store.remove(id)?;
                                storage::save(&store)?;
                            }
                        },
                        _ => return Err("Unknown profile action".into()),
                    }
                },
            }
        },
    }
    Ok(())
}

pub fn on_event(id: &str, event: &ViewEvent) -> api::Result<()> {
    let result = if id.starts_with("exchange-") { exchange_event(id, event) } else if UI.with(|ui| ui.borrow().exchange.is_some()) { Err("Finish or cancel the current exchange first".into()) } else { match event {
        ViewEvent::Clicked => clicked(id),
        ViewEvent::Selected(value) if id == "field-reveal" => (|| {
            let mut d = draft()?;
            d.profile.reveal = Reveal::parse(value)?;
            set_draft(Some(d));
            Ok(())
        })(),
        _ => return Ok(()),
    }};
    UI.with(|ui| ui.borrow_mut().error = result.err());
    let status = refresh_status();
    let panel = render();
    status.and(panel)
}

pub fn import_file() -> api::Result<()> {
    ensure_no_draft()?;
    storage::load()?;
    let buffer = api::active_buffer()?.ok_or("Open the exchange JSON in a text editor, then invoke Import from Active File")?;
    let entries = exchange::parse(&buffer.text)?;
    UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.error = None; ui.notice = None; ui.exchange = Some(Session::new(entries, true)); });
    let result = crate::refresh();
    let _ = api::show_notification(api::NotificationLevel::Info, "Import ready for review. If the dock is hidden, use Toggle Run Configurations. The status picker can cancel the pending import.");
    result
}

pub fn begin_export() -> api::Result<()> {
    ensure_no_draft()?;
    let store = storage::load()?;
    if store.profiles.is_empty() { return Err("Nothing to export".into()); }
    let entries = store.profiles.iter().map(exchange::Portable::from).collect();
    UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.error = None; ui.notice = None; ui.exchange = Some(Session::new(entries, false)); });
    crate::refresh()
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
            UI.with(|ui| { let mut ui = ui.borrow_mut(); ui.exchange = None; ui.notice = Some(notice); });
        },
    }
    Ok(())
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn cancel_drops_import_and_keeps_other_ui_state() {
        let mut ui = Ui::default();
        ui.exchange = Some(Session::new(vec![exchange::Portable::from(&Profile::blank())], true));
        ui.filter = Some("Test".into());
        ui.last_export = Some("run-configurations-export-1.json".into());
        ui.error = Some("previous error".into());
        assert!(discard_pending(&mut ui));
        assert!(ui.exchange.is_none() && ui.draft.is_none() && ui.error.is_none());
        assert_eq!(ui.filter.as_deref(), Some("Test"));
        assert!(ui.last_export.is_some());
        assert!(!discard_pending(&mut ui));
    }
}
