use lathe_extension_api as api;
use api::{DockSide, PickItem, StatusItem, SurfaceEvent, Tone, ViewEvent};
use zed_extension_api as zed;
mod profiles;
mod storage;
mod exchange;
#[path = "../../../common/exchange_ui.rs"]
mod exchange_ui;
mod ui;
mod host;
mod execution;
mod sidebar;
use profiles::Store;
const PANEL: &str = "run-configurations";

fn update_status(store: &Store) -> api::Result<()> {
    let pending = ui::pending();
    let label = if let Some(p) = pending { format!("Run: Pending {}",p.label()) }
        else { store.active().map(|p|format!("Run: {}",ui::short(&p.label,30))).unwrap_or_else(||"Run: Select profile".into()) };
    api::set_status_item(Some(&StatusItem { label, icon:Some("chevron_up_down".into()),
        tooltip:Some(if pending.is_some(){"Resume or cancel the pending operation"}else{"Run, Debug, Build or select a configuration"}.into()),tone:Tone::Neutral }))
}
fn refresh_status()->api::Result<()> {
    match storage::load(){Ok(s)=>update_status(&s),Err(_)=>api::set_status_item(Some(&StatusItem{label:"Run: Storage error".into(),icon:Some("chevron_up_down".into()),tooltip:Some("Open Run Configurations to inspect the error".into()),tone:Tone::Error}))}
}
fn refresh()->api::Result<()> { let s=refresh_status();let v=ui::render();let b=sidebar::render();s.and(v).and(b) }
fn show_panel()->api::Result<()> { refresh()?;host::reveal_panel() }
// Explicit native Toggle is independent of the global LC, even during a draft.
fn toggle_panel()->api::Result<()> { let update=refresh();host::toggle_panel().and(update) }
fn pick_pending(pending:exchange_ui::Pending)->api::Result<()> {
    let items=[PickItem{id:"resume".into(),label:format!("Resume {} (toggle panel)",pending.label()),detail:Some("Open if hidden, close if visible; draft preserved".into())},PickItem{id:"cancel".into(),label:format!("Cancel pending {}",pending.label()),detail:Some("Discard unsaved changes".into())}];
    match api::quick_pick("Pending operation",&items)?.as_deref(){
        Some("resume")=>{if ui::pending()!=Some(pending){return Err("Pending operation changed".into());}toggle_panel()},Some("cancel")=>{if ui::pending()!=Some(pending){return Err("Pending operation changed".into());}ui::cancel_pending()},_=>Ok(())
    }
}
fn pick_profile()->api::Result<()> {
    if let Some(p)=ui::pending(){return pick_pending(p);}
    let snapshot=storage::load()?;let mut items=Vec::new();
    if let Some(p)=snapshot.active(){
        if p.can_run(){items.push(PickItem{id:"run".into(),label:format!("[Run] {}",p.label),detail:Some(if p.chain==profiles::Chain::Separate{"Native task"}else{"Build then run in one native task"}.into())});}
        if p.debug.is_some(){items.push(PickItem{id:"debug".into(),label:format!("[Debug] {}",p.label),detail:Some("Native debugger · confirm scenario in picker".into())});}
        if p.build.is_some(){items.push(PickItem{id:"build".into(),label:format!("[Build] {}",p.label),detail:Some("Native build task".into())});}
    }
    items.extend(snapshot.profiles.iter().map(|p|PickItem{id:format!("select-{}",p.id),label:if p.category.is_empty(){format!("Select: {}",p.label)}else{format!("Select: [{}] {}",p.category,p.label)},detail:Some(if snapshot.active==Some(p.id){"Active configuration".into()}else{"Select only · does not run".into()})}));
    if snapshot.profiles.len()<profiles::MAX_PROFILES{items.push(PickItem{id:"new".into(),label:"New configuration".into(),detail:None});}
    items.push(PickItem{id:"manage".into(),label:"Manage configurations (toggle panel)".into(),detail:Some("Open if hidden; close if already visible".into())});
    if let Some(choice)=api::quick_pick("Run Configurations",&items)?{
        ui::ensure_no_draft()?;let mut store=storage::load()?;
        match choice.as_str(){
            "run"|"build"|"debug"=>{let p=snapshot.active().ok_or("No active configuration")?;if store.active()!=Some(p){return Err("Active configuration changed; open picker again".into());}match choice.as_str(){"run"=>execution::run(p)?,"build"=>execution::build(p)?,_=>{execution::debug(p)?;ui::render()?;}}},
            "new"=>{ui::begin_new()?;if ui::pending().is_some(){show_panel()?;}},
            "manage"=>toggle_panel()?,
            _=>{let id=choice.strip_prefix("select-").ok_or("Unknown picker action")?.parse().map_err(|_|"Invalid configuration ID")?;if store.get(id)?!=snapshot.get(id)?{return Err("Configuration changed; reopen picker".into());}store.select(id)?;storage::save(&store)?;refresh()?;}
        }
    }Ok(())
}
fn run_active()->api::Result<()>{ui::ensure_no_draft()?;let s=storage::load()?;execution::run(s.active().ok_or("Select a configuration first")?)}
fn build_active()->api::Result<()>{ui::ensure_no_draft()?;let s=storage::load()?;execution::build(s.active().ok_or("Select a configuration first")?)}
fn debug_active()->api::Result<()>{ui::ensure_no_draft()?;let s=storage::load()?;execution::debug(s.active().ok_or("Select a configuration first")?)?;ui::render()}
fn edit_active()->api::Result<()>{let s=storage::load()?;ui::begin_edit(s.active().ok_or("Select a configuration first")?.clone())?;show_panel()}
fn new_profile()->api::Result<()>{ui::begin_new()?;if ui::pending().is_some(){show_panel()?;}Ok(())}
struct Runner;
impl zed::Extension for Runner {
    fn new()->Self {
        api::register_panel(PANEL,"Run Configurations",Some("play_filled"),DockSide::Right).expect("register panel");
        api::register_panel(sidebar::PANEL,"Sidebar",Some("bolt_filled"),DockSide::Left).expect("register Sidebar");
        for (id,title,handler) in [
            ("pick-profile","Run or Select Profile",pick_profile as fn()->api::Result<()>),
            ("run-active","Run Active Profile",run_active),("build-active","Build Active Profile",build_active),("debug-active","Debug Active Profile",debug_active),
            ("edit-active","Edit Active Profile",edit_active),("new-profile","New Configuration",new_profile),("manage","Manage Configurations (Toggle Panel)",toggle_panel),
            ("import-file","Import from Active File",ui::import_file),("import-legacy-sidebar","Import Legacy Sidebar from Active File",ui::import_legacy_sidebar),("export","Export Profiles",ui::begin_export),("refresh","Refresh",refresh),
            ("cancel-pending","Cancel Pending Operation",ui::cancel_pending),("open-last-export","Open Last Export (Local Window)",ui::open_last_export),
            ("cleanup-debug","Clean Generated Debug Scenarios",host::cleanup_debug),
            ("bridge-capabilities","Host Bridge: Capabilities",host::capabilities),("bridge-diagnostics","Host Bridge: Diagnostics",host::report),("bridge-ping","Host Bridge: Benchmark",host::startup),
        ] {api::register_command(id,title,handler).expect("register command");}
        api::on_surface_event(|event|match event{SurfaceEvent::ViewShown(id) if id==PANEL=>{host::shown();refresh()},SurfaceEvent::ViewHidden(id) if id==PANEL=>{host::hidden();Ok(())},SurfaceEvent::ViewShown(id) if id==sidebar::PANEL=>sidebar::render(),SurfaceEvent::StatusItemClicked=>match pick_profile(){Ok(())=>Ok(()),Err(e)=>api::show_notification(api::NotificationLevel::Error,&e)},_=>Ok(())});
        api::on_view_event(|view,id,event:&ViewEvent|if view==PANEL{ui::on_event(id,event)}else if view==sidebar::PANEL{sidebar::on_event(id,event)}else{Ok(())});
        let _=refresh_status();Self
    }
}
zed::register_extension!(Runner);
