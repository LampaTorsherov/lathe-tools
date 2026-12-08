use lathe_extension_api as api;
use api::{DockSide, PickItem, SurfaceEvent, TaskReveal, TaskSpec, TextStyle, ViewBuilder};
use zed_extension_api as zed;

mod profiles;
use profiles::{Profile, parse_profiles};

const PANEL: &str = "run-configurations";

fn profiles() -> api::Result<Vec<Profile>> {
    let json = api::extension_settings_json()?;
    parse_profiles(json.as_deref())
}

fn run(profile: &Profile) -> api::Result<()> {
    api::spawn_task(&TaskSpec {
        label: profile.label.clone(),
        command: profile.command.clone(),
        args: profile.args.clone(),
        cwd: profile.cwd.clone(),
        env: profile.env.clone().into_iter().collect(),
        reveal: TaskReveal::NoFocus,
    })
}

fn render() -> api::Result<()> {
    let mut view = ViewBuilder::column();
    view.text("Run Configurations (prototype)", TextStyle::Heading)
        .text("Use Run Configurations (prototype): Pick Profile from a source editor.", TextStyle::Body)
        .text("Profiles are defined in extension_settings. No language defaults.", TextStyle::Muted)
        .text("Native Debug and toolbar controls require host API support.", TextStyle::Muted);
    api::update_view(PANEL, &view.build())
}

fn pick_profile() -> api::Result<()> {
    let profiles = profiles()?;
    let items = profiles.iter().map(|p| PickItem {
        id: p.id.clone(),
        label: p.label.clone(),
        detail: Some(p.kind.label().into()),
    }).collect::<Vec<_>>();
    if let Some(id) = api::quick_pick("Run profile", &items)? {
        if let Some(profile) = profiles.iter().find(|p| p.id == id) { run(profile)?; }
    }
    Ok(())
}

struct Runner;
impl zed::Extension for Runner {
    fn new() -> Self {
        api::register_panel(PANEL, "Run Configurations (prototype)", None, DockSide::Right).expect("register runner panel");
        api::register_command("pick-profile", "Pick Profile", pick_profile).expect("register profile command");
        api::on_surface_event(|event| match event {
            SurfaceEvent::ViewShown(id) if id == PANEL => render(),
            _ => Ok(()),
        });
        Self
    }
}
zed::register_extension!(Runner);
