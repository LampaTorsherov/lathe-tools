use api::{DockSide, PickItem, StatusItem, SurfaceEvent, TaskReveal, TaskSpec, Tone, ViewEvent};
use lathe_extension_api as api;
use zed_extension_api as zed;

mod profiles;
mod storage;
mod exchange;
#[path = "../../../common/exchange_ui.rs"]
mod exchange_ui;
mod ui;
mod probe;
use profiles::{Profile, Reveal, Store};

const PANEL: &str = "run-configurations";

fn update_status(store: &Store) -> api::Result<()> {
    let pending = ui::pending();
    let label = if let Some(p) = pending {
        format!("Run: Pending {}", p.label())
    } else { match store.active() {
        Some(p) => format!("Run: {}", ui::short(&p.label, 30)),
        None => "Run: Select profile".into(),
    }};
    api::set_status_item(Some(&StatusItem {
        label,
        icon: Some("chevron_down".into()),
        tooltip: Some(if pending.is_some() { "Resume or cancel the pending operation" } else { "Run or select a client-global profile" }.into()),
        tone: Tone::Neutral,
    }))
}

fn refresh_status() -> api::Result<()> {
    match storage::load() {
        Ok(store) => update_status(&store),
        Err(_) => api::set_status_item(Some(&StatusItem {
            label: "Run: Storage error".into(),
            icon: Some("chevron_down".into()),
            tooltip: Some("Open Run Configurations to inspect the error".into()),
            tone: Tone::Error,
        })),
    }
}

fn refresh() -> api::Result<()> {
    // Attempt both surfaces, even when one capability has not been granted.
    let status = refresh_status();
    let panel = ui::render();
    status.and(panel)
}

fn pick_pending(pending: exchange_ui::Pending) -> api::Result<()> {
    let items = [
        PickItem { id: "resume".into(), label: format!("Resume {}", pending.label()),
            detail: Some("If hidden, use Toggle Run Configurations in the command palette".into()) },
        PickItem { id: "cancel".into(), label: format!("Cancel pending {}", pending.label()),
            detail: Some("Discard unsaved changes; keep existing profiles".into()) },
    ];
    let choice = api::quick_pick("Pending operation", &items)?;
    // A dismissed picker never changes state. The public API cannot open
    // the dock, so Resume only redraws it and gives the native toggle hint.
    match choice.as_deref() {
        Some("resume") => {
            let result = refresh();
            let _ = api::show_notification(api::NotificationLevel::Info,
                "Continue in Run Configurations. If hidden, use Toggle Run Configurations in the command palette.");
            result
        },
        Some("cancel") => {
            if ui::pending() != Some(pending) { return Err("Pending operation changed. Open the picker again.".into()); }
            ui::cancel_pending()
        },
        _ => Ok(()),
    }
}

fn pick_profile() -> api::Result<()> {
    if let Some(pending) = ui::pending() { return pick_pending(pending); }
    let snapshot = storage::load()?;
    let mut items = Vec::new();
    if let Some(p) = snapshot.active() {
        items.push(PickItem { id: "run".into(), label: format!("Run {}", p.label), detail: Some("Run active in current workspace".into()) });
    }
    items.extend(snapshot.profiles.iter().map(|p| PickItem {
        id: format!("select-{}", p.id),
        label: format!("[{}] {}", p.category, p.label),
        detail: Some(format!("{}{}", ui::short(&p.command, 100),
            if snapshot.active == Some(p.id) { " · Active" } else { "" })),
    }));
    if snapshot.profiles.len() < profiles::MAX_PROFILES {
        items.push(PickItem { id: "new".into(), label: "New configuration".into(), detail: Some("Open editor in Run Configurations dock".into()) });
    }
    items.push(PickItem { id: "probe-panel".into(), label: "Probe: Show Panel (Native)".into(), detail: Some("Toolhelp; no CIM or fixed sleep".into()) });
    items.push(PickItem { id: "probe-panel-lean".into(), label: "Probe: Show Panel (Lean)".into(), detail: Some("No C# compilation; WindowsBase + WMI".into()) });
    items.push(PickItem { id: "probe-debug".into(), label: "Probe: Open Debug Picker".into(), detail: Some("Never confirms or starts a scenario".into()) });
    items.push(PickItem { id: "probe-debug-a".into(), label: "Probe: Debug A (Exact UIA)".into(), detail: Some("Explicitly invoke fixed test scenario A if uniquely verified".into()) });
    items.push(PickItem { id: "probe-debug-b".into(), label: "Probe: Debug B (Exact UIA)".into(), detail: Some("Explicitly invoke fixed test scenario B if uniquely verified".into()) });
    items.push(PickItem { id: "manage".into(), label: "Manage configurations".into(), detail: Some("Use Run Configurations dock".into()) });
    if let Some(id) = api::quick_pick("Run Configurations", &items)? {
        ui::ensure_no_draft()?;
        let mut store = storage::load()?;
        match id.as_str() {
            "run" => {
                let p = snapshot.active().ok_or("No active profile")?;
                if store.active() != Some(p) { return Err("Active profile changed. Open the picker again.".into()); }
                spawn(p)?;
            },
            "new" => {
                ui::begin_new()?;
                refresh()?;
                let _ = api::show_notification(api::NotificationLevel::Info, "New profile ready in Run Configurations dock. Open the dock if hidden.");
            },
            "probe-panel" => probe::show_panel()?,
            "probe-debug" => probe::open_debug()?,
            "probe-panel-lean" => probe::show_panel_lean()?,
            "probe-debug-a" => probe::debug_a()?,
            "probe-debug-b" => probe::debug_b()?,
            "manage" => {
                ui::render()?;
                let _ = api::show_notification(api::NotificationLevel::Info, "Use the Run Configurations dock to manage profiles.");
            },
            _ => {
                let id = id.strip_prefix("select-").ok_or("Unknown picker action")?.parse::<u64>().map_err(|_| "Invalid profile selection")?;
                if store.get(id)? != snapshot.get(id)? { return Err("Profile changed. Open the picker again.".into()); }
                store.select(id)?;
                storage::save(&store)?;
                refresh()?;
            },
        }
    }
    Ok(())
}

fn spawn(profile: &Profile) -> api::Result<()> {
    profile.validate()?;
    // Profiles are explicitly client-global, never cached project settings.
    // The host chooses the active workspace at task scheduling time.
    // The explicit Run choice has already been made; no further prompt is awaited.
    api::spawn_task(&TaskSpec {
        label: profile.terminal_label(),
        command: profile.command.clone(),
        args: profile.args.clone(),
        cwd: profile.cwd.clone(),
        env: profile.env.clone().into_iter().collect(),
        reveal: match profile.reveal {
            Reveal::Always => TaskReveal::Always,
            Reveal::NoFocus => TaskReveal::NoFocus,
            Reveal::Never => TaskReveal::Never,
        },
    })
}

fn run_active() -> api::Result<()> {
    ui::ensure_no_draft()?;
    let store = storage::load()?;
    spawn(store.active().ok_or("Select a run profile first")?)
}

fn edit_active() -> api::Result<()> {
    let store = storage::load()?;
    ui::begin_edit(store.active().ok_or("Select a run profile first")?.clone())?;
    refresh()
}

struct Runner;
impl zed::Extension for Runner {
    fn new() -> Self {
        api::register_panel(PANEL, "Run Configurations", Some("play_filled"), DockSide::Right)
            .expect("register runner panel");
        api::register_command("pick-profile", "Run or Select Profile", pick_profile).expect("register profile selector");
        api::register_command("run-active", "Run Active Profile", run_active).expect("register run command");
        api::register_command("edit-active", "Edit Active Profile", edit_active).expect("register edit command");
        api::register_command("import-file", "Import from Active File", ui::import_file).expect("register import");
        api::register_command("export", "Export Profiles", ui::begin_export).expect("register export");
        api::register_command("refresh", "Refresh", refresh).expect("register refresh command");
        api::register_command("cancel-pending", "Cancel Pending Operation", ui::cancel_pending).expect("register cancel command");
        api::register_command("open-last-export", "Open Last Export (Local Window)", ui::open_last_export).expect("register export opener");
        api::register_command("probe-panel", "Probe: Show Panel (Native)", probe::show_panel).expect("register panel probe");
        api::register_command("probe-debug", "Probe: Open Debug Picker", probe::open_debug).expect("register debug probe");
        api::register_command("probe-panel-lean", "Probe: Show Panel (Lean)", probe::show_panel_lean).expect("register lean probe");
        api::register_command("probe-debug-a", "Probe: Debug A (Exact UIA)", probe::debug_a).expect("register exact debug A");
        api::register_command("probe-debug-b", "Probe: Debug B (Exact UIA)", probe::debug_b).expect("register exact debug B");
        api::register_command("probe-startup", "Probe: PowerShell Startup", probe::startup).expect("register startup probe");
        api::register_command("probe-state", "Probe: Panel State", probe::report).expect("register state probe");
        api::on_surface_event(|event| match event {
            SurfaceEvent::ViewShown(id) if id == PANEL => { probe::shown(); refresh() },
            SurfaceEvent::ViewHidden(id) if id == PANEL => { probe::hidden(); Ok(()) },
            SurfaceEvent::StatusItemClicked => pick_profile(),
            _ => Ok(()),
        });
        api::on_view_event(|view, id, event: &ViewEvent| {
            if view == PANEL { ui::on_event(id, event) } else { Ok(()) }
        });
        // Missing initial permission must not prevent the extension loading.
        // Refresh and ViewShown retry after the user grants capabilities.
        let _ = refresh_status();
        Self
    }
}
zed::register_extension!(Runner);
