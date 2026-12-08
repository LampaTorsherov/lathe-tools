use api::{DockSide, PickItem, StatusItem, SurfaceEvent, TaskReveal, TaskSpec, Tone, ViewEvent};
use lathe_extension_api as api;
use zed_extension_api as zed;

mod profiles;
mod storage;
mod ui;
use profiles::{Profile, Reveal, Store};

const PANEL: &str = "run-configurations";

fn update_status(store: &Store) -> api::Result<()> {
    let label = match store.active() {
        Some(p) => format!("Run: #{} {}", p.id, ui::short(&p.label, 30)),
        None => "Run: Select profile".into(),
    };
    api::set_status_item(Some(&StatusItem {
        label,
        icon: Some("play_filled".into()),
        tooltip: Some("Select a client-global run profile (does not run it)".into()),
        tone: Tone::Neutral,
    }))
}

fn refresh_status() -> api::Result<()> {
    match storage::load() {
        Ok(store) => update_status(&store),
        Err(_) => api::set_status_item(Some(&StatusItem {
            label: "Run: Storage error".into(),
            icon: Some("play_filled".into()),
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

fn pick_profile() -> api::Result<()> {
    ui::ensure_no_draft()?;
    let mut store = storage::load()?;
    if store.profiles.is_empty() {
        return Err("No profiles. Add one in the Run Configurations dock panel.".into());
    }
    let items = store.profiles.iter().map(|p| PickItem {
        id: p.id.to_string(),
        label: format!("[{}] {}", p.category, p.label),
        detail: Some(format!("#{} · {}{}", p.id, ui::short(&p.command, 100),
            if store.active == Some(p.id) { " · Active" } else { "" })),
    }).collect::<Vec<_>>();
    if let Some(id) = api::quick_pick("Select run profile (client-global)", &items)? {
        store.select(id.parse::<u64>().map_err(|_| "Invalid profile selection")?)?;
        storage::save(&store)?;
        refresh()?;
    }
    Ok(())
}

fn spawn(profile: &Profile) -> api::Result<()> {
    profile.validate()?;
    // Profiles are explicitly client-global, never cached project settings.
    // The host chooses the active workspace at task scheduling time.
    // No picker or prompt is awaited between the Run action and task scheduling.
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
    ui::render()
}

struct Runner;
impl zed::Extension for Runner {
    fn new() -> Self {
        api::register_panel(PANEL, "Run Configurations", Some("play_filled"), DockSide::Right)
            .expect("register runner panel");
        api::register_command("pick-profile", "Select Profile", pick_profile).expect("register profile selector");
        api::register_command("run-active", "Run Active Profile", run_active).expect("register run command");
        api::register_command("edit-active", "Edit Active Profile", edit_active).expect("register edit command");
        api::register_command("refresh", "Refresh", refresh).expect("register refresh command");
        api::on_surface_event(|event| match event {
            SurfaceEvent::ViewShown(id) if id == PANEL => refresh(),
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
