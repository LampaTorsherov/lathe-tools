use crate::{exchange, exchange_ui::{self, Action, Pending, Session}, execution, host, PANEL, pick_profile, profiles::{BuildSpec, Chain, DebugSpec, MAX_PROFILES, PIN_ICONS, PinAction, Profile, Reveal, Store}, storage};
use lathe_extension_api::{self as api, ButtonNode, Disclosure, NodeKind, PickItem, TextStyle, Tone, ViewBuilder, ViewEvent};
use std::{cell::{Cell, RefCell}, collections::BTreeSet};

#[derive(Clone)]
struct Draft {
    original: Option<Profile>,
    profile: Profile,
    token: u64,
    review: bool,
    go: Option<GoPreset>,
    choosing_preset: bool,
    env_key: String,
}
#[derive(Clone)]
struct GoPreset { package: String, output: String, target: String }
#[derive(Clone)]
enum ExportLocation { Work(String), Selected(String) }
#[derive(Default)]
struct Ui {
    draft: Option<Draft>,
    collapsed: BTreeSet<String>,
    exchange: Option<Session<exchange::Portable>>,
    last_export: Option<ExportLocation>,
}
thread_local! {
    static UI: RefCell<Ui> = RefCell::new(Ui::default());
    static TOKEN: Cell<u64> = const { Cell::new(0) };
}
fn token() -> u64 { TOKEN.with(|t| { let n = t.get().wrapping_add(1); t.set(n); n }) }
impl Draft {
    fn id(&self, name: &str) -> String { format!("draft-{}-{name}", self.token) }
    fn renew(&mut self) { self.token = token(); }
}

pub fn short(value: &str, max: usize) -> String {
    if value.chars().count() <= max { value.into() } else { format!("{}…", value.chars().take(max.saturating_sub(1)).collect::<String>()) }
}
fn button(view: &mut ViewBuilder, id: &str, label: &str, icon: Option<&str>, tip: &str, disabled: bool) {
    view.push(NodeKind::Button(ButtonNode { id:id.into(), label:label.into(), icon:icon.map(str::to_string), tooltip:Some(tip.into()), disabled }));
}
pub fn notice(message: String) { let _ = api::show_notification(api::NotificationLevel::Info, &message); }
pub fn exported(name: String) { UI.with(|ui| ui.borrow_mut().last_export = Some(ExportLocation::Work(name))); }

pub fn render() -> api::Result<()> {
    let mut view = ViewBuilder::column();
    UI.with(|state| {
        let ui = state.borrow();
        if let Some(session) = &ui.exchange { session.render(&mut view); return; }
        if let Some(d) = &ui.draft { render_editor(&mut view,d); return; }
        match storage::load() {
            Ok(store) => render_profiles(&mut view, &store, &ui),
            Err(e) => { view.toned_text(&short(&e,500),TextStyle::Body,Tone::Error).button("refresh","Retry",None); }
        }
    });
    api::update_view(PANEL,&view.build())
}

fn profile_menu(p: &Profile, store: &Store) -> Vec<(&'static str,&'static str)> {
    let mut menu=vec![("edit","Edit"),("select","Set active")];
    if p.can_run() { menu.push(("run","Run")); }
    if p.debug.is_some() { menu.push(("debug","Debug")); }
    if p.build.is_some() { menu.push(("build","Build")); }
    if let Some(index)=store.pins.iter().position(|pin|pin.profile_id==p.id) {
        menu.extend([("pin","Change pinned action"),("pin-icon","Change pin icon"),("unpin","Unpin from Sidebar")]);
        if index>0 {menu.push(("pin-up","Move pin up"));}
        if index+1<store.pins.len() {menu.push(("pin-down","Move pin down"));}
    } else { menu.push(("pin","Pin to Sidebar")); }
    menu.extend([("copy","Duplicate"),("export","Export"),("delete","Delete")]);
    menu
}
fn tree_profile(v: &mut ViewBuilder, p: &Profile, store: &Store, active: bool, indent: u8) {
    // The host cannot paint a Row as selected or embed buttons in ListItem.
    // Do not paint only the label: a check marks the active profile while
    // the trailing actions remain aligned. Full name remains in the tooltip.
    v.nested(true, |r| {
        let mut row = api::list_row(&format!("select-{}",p.id),&short(&p.label,32),None);
        row.indent=indent; row.selected=false;
        row.icon=Some(if active { "check" } else if p.debug.is_some() { "debug" } else if p.can_run() { "terminal" } else { "tool_hammer" }.into());
        row.tooltip=Some(format!("{}{}{}",p.label,if active {" · Active"}else{""},if store.pin(p.id).is_some(){" · Pinned"}else{""}));
        r.push(NodeKind::ListItem(row));
        r.menu(&profile_menu(p,store));
        r.spacer();
        button(r,&format!("edit-{}",p.id),"",Some("pencil"),"Edit",false);
        button(r,&format!("delete-{}",p.id),"",Some("close"),"Delete",false);
        button(r,&format!("more-{}",p.id),"",Some("ellipsis"),"More actions",false);
    });
}
fn render_profiles(v: &mut ViewBuilder, store: &Store, ui: &Ui) {
    v.nested(true,|r| {
        r.text("Configurations",TextStyle::Heading).spacer();
        button(r,"add","",Some("plus"),"New configuration",store.profiles.len()>=MAX_PROFILES);
        button(r,"import","",Some("arrow_down"),"Import profiles",false);
        button(r,"export","",Some("arrow_up"),"Export profiles",store.profiles.is_empty());
        button(r,"refresh","",Some("rotate_cw"),"Refresh",false);
    });
    v.nested(true,|r| {
        let p=store.active();
        button(r,"pick",&short(p.map(|p|p.label.as_str()).unwrap_or("Select profile"),22),Some("chevron_up_down"),"Select or launch a configuration",false);
        r.spacer();
        if let Some(p)=p {
            if p.can_run() { button(r,&format!("active-run-{}",p.id),"",Some("play_filled"),"Run active profile",false); }
            if p.debug.is_some() { button(r,&format!("active-debug-{}",p.id),"",Some("debug"),"Debug active profile",false); }
            if p.build.is_some() { button(r,&format!("active-build-{}",p.id),"",Some("tool_hammer"),"Build active profile",false); }
        }
    });
    v.nested(true,|r| {
        button(r,"cleanup-debug","Clean Debug",None,"Clean generated debug scenarios",false);
        button(r,"panel-actions","More",Some("ellipsis"),"Panel and host bridge actions",false);
    }).divider();
    if store.profiles.is_empty() { v.text("Create a configuration with +.",TextStyle::Muted); }
    v.scrolling(|v| {
        for p in store.profiles.iter().filter(|p|p.category.is_empty()) { tree_profile(v,p,store,store.active==Some(p.id),0); }
        for (i,cat) in store.categories().into_iter().filter(|c|!c.is_empty()).enumerate() {
            let collapsed=ui.collapsed.contains(cat);
            let mut item=api::list_row(&format!("group-{i}"),cat,None);
            item.disclosure=if collapsed {Disclosure::Collapsed}else{Disclosure::Expanded}; item.icon=Some("folder".into());
            v.push(NodeKind::ListItem(item));
            if !collapsed { for p in store.profiles.iter().filter(|p|p.category==cat) { tree_profile(v,p,store,store.active==Some(p.id),1); } }
        }
    }).divider();
    v.nested(true,|r| {
        r.text(&format!("{} configuration(s)",store.profiles.len()),TextStyle::Muted).spacer();
        if ui.last_export.is_some() { button(r,"open-last-export","",Some("file"),"Open last export (local window)",false); }
    });

}

fn field(v: &mut ViewBuilder,d:&Draft,key:&str,label:&str,value:&str,placeholder:&str) {
    v.text(label,TextStyle::Muted);
    v.text_input(&d.id(key),value,Some(placeholder));
}
fn args_editor(v: &mut ViewBuilder,d:&Draft,scope:&str,args:&[String]) {
    v.text("Arguments (one value per field)",TextStyle::Muted);
    for (i,arg) in args.iter().enumerate() {
        v.text(&format!("Argument {}",i+1),TextStyle::Muted);
        v.text_input(&d.id(&format!("{scope}-arg-{i}")),arg,Some("Argument (empty allowed)"));
        button(v,&d.id(&format!("remove-{scope}-arg-{i}")),&format!("Remove argument {}",i+1),None,"Remove argument",false);
    }
    button(v,&d.id(&format!("add-{scope}-arg")),"Add argument",Some("plus"),"Add argument",args.len()>=128);
}
fn section(v: &mut ViewBuilder, title: &str) {
    v.divider();
    v.toned_text(title,TextStyle::Heading,Tone::Accent);
}
fn render_editor(v:&mut ViewBuilder,d:&Draft) {
    let p=&d.profile;
    v.text(if d.original.is_some(){"Edit configuration"}else{"New configuration"},TextStyle::Heading);
    if d.choosing_preset {
        v.text("Choose a starting template",TextStyle::Muted);
        for (key,label) in PRESETS {v.button(&d.id(&format!("preset-{key}")),label,None);}
        v.divider().button(&d.id("cancel"),"Cancel",None);
        return;
    }
    if let Some(g)=&d.go {
        v.text("Go application",TextStyle::Heading);
        v.text("Choose a main package and a unique output path. Build, Run and Debug will be generated for the target OS. Enter applies each field.",TextStyle::Muted);
        field(v,d,"go-package","Main package",&g.package,"./cmd/A");
        v.text("Target OS (execution, not IDE)",TextStyle::Muted).select(&d.id("go-target"),&[("windows","Windows"),("posix","Linux / macOS")],if g.target.is_empty(){None}else{Some(g.target.as_str())});
        field(v,d,"go-output","Executable output",&g.output,"e.g. ./debug-a.exe");
        v.nested(true,|r| {r.button(&d.id("cancel"),"Cancel",None);r.button(&d.id("go-apply"),"Create profile",None);});
        return;
    }
    if d.review {
        v.text("Review exact saved values. Go back if the last keystrokes are missing.",TextStyle::Muted);
        v.scrolling(|r| {
            // Explicit snapshot confirmation avoids Save racing the host's debounced text events.
            let value=serde_json::to_value(exchange::Portable::from(p)).unwrap_or_default();
            exchange_ui::render_values(r,&value);
        });
        v.nested(true,|r| {r.button(&d.id("back"),"Back",Some("arrow_left")).spacer().button(&d.id("commit"),"Save",Some("check"));});
        return;
    }
    v.text("Enter applies a text field immediately. Review before saving.",TextStyle::Muted);
    v.scrolling(|v| {
        section(v,"GENERAL");
        field(v,d,"label","Name",&p.label,"Configuration name");
        field(v,d,"category","Category",&p.category,"Optional; empty = root");
        section(v,"RUN");
        field(v,d,"command","Executable",&p.command,"Empty disables Run");
        args_editor(v,d,"run",&p.args);
        section(v,"BUILD");
        v.checkbox(&d.id("build-enabled"),"Enable Build",p.build.is_some());
        if let Some(b)=&p.build {
            field(v,d,"build-command","Build executable",&b.command,"Executable");
            args_editor(v,d,"build",&b.args);
            v.text("Before Run (target OS)",TextStyle::Muted).select(&d.id("chain"),Chain::OPTIONS,Some(p.chain.key()));
            v.text("Build always runs independently; choose Build first to also build when running the executable.",TextStyle::Muted);
        }
        section(v,"DEBUG");
        v.checkbox(&d.id("debug-enabled"),"Enable Debug",p.debug.is_some());
        if let Some(debug)=&p.debug {
            field(v,d,"adapter","DAP adapter",&debug.adapter,"e.g. Delve, CodeLLDB");
            v.select(&d.id("request"),&[("launch","Launch"),("attach","Attach")],Some(&debug.request));
            field(v,d,"program","Program",&debug.program,"Adapter-specific executable or source");
            field(v,d,"mode","Mode",&debug.mode,"Optional adapter mode");
            args_editor(v,d,"debug",&debug.args);
            if p.build.is_some() && debug.request=="launch" { v.checkbox(&d.id("before-launch"),"Build before debugging",debug.before_launch); }
            v.text("Adapter options (advanced)",TextStyle::Muted);
            for (i,(k,val)) in debug.options.iter().enumerate() {
                v.text(&format!("Option {}: {}",i+1,short(k,32)),TextStyle::Body);
                v.text(&short(&val.to_string(),80),TextStyle::Muted);
                button(v,&d.id(&format!("option-{i}")),&format!("Edit option {}",i+1),None,"Edit JSON value",false);
                button(v,&d.id(&format!("remove-option-{i}")),&format!("Remove option {}",i+1),None,"Remove option",false);
            }
            button(v,&d.id("add-option"),"Add option",Some("plus"),"Add typed DAP option",debug.options.len()>=64);
        }
        section(v,"EXECUTION CONTEXT");
        field(v,d,"cwd","Working directory",p.cwd.as_deref().unwrap_or(""),"Current workspace (empty)");
        section(v,"ENVIRONMENT");
        for (i,(key,val)) in p.env.iter().enumerate(){
            v.text(key,TextStyle::Muted);
            v.text_input(&d.id(&format!("env-{i}")),val,Some("Value"));
            button(v,&d.id(&format!("remove-env-{i}")),"Remove variable",None,"Remove variable",false);
        }
        v.text_input(&d.id("env-key"),&d.env_key,Some("New variable name"));
        button(v,&d.id("add-env"),"Add variable",Some("plus"),"Add environment variable",p.env.len()>=128);
        section(v,"TERMINAL");
        v.select(&d.id("reveal"),Reveal::OPTIONS,Some(p.reveal.key()));
        v.text("Common cwd/env apply to all phases. Env and DAP options are plaintext. For SSH leave cwd empty unless compatible with the host.",TextStyle::Muted);
    });
    v.nested(true,|r|{r.button(&d.id("cancel"),"Cancel",None).spacer().button(&d.id("review"),"Review & Save",Some("check"));});
}

fn draft()->api::Result<Draft>{UI.with(|u|u.borrow().draft.clone().ok_or_else(||"No active configuration editor".into()))}
fn set_draft(d:Option<Draft>){UI.with(|u|u.borrow_mut().draft=d);}
fn start_draft(profile:Profile,original:Option<Profile>)->api::Result<()> {
    ensure_no_draft()?;
    UI.with(|u|{let mut u=u.borrow_mut();u.draft=Some(Draft{profile,original,token:token(),review:false,go:None,choosing_preset:false,env_key:String::new()});}); Ok(())
}
pub fn pending()->Option<Pending>{UI.with(|u|{let u=u.borrow();Pending::from_state(u.draft.is_some(),u.exchange.as_ref().map(|s|s.importing))})}
pub fn ensure_no_draft()->api::Result<()> { if let Some(p)=pending(){Err(format!("Pending {}. Resume or cancel using the status picker.",p.label()))}else{Ok(())} }
fn discard_pending(u:&mut Ui)->bool{let a=u.draft.take().is_some();let b=u.exchange.take().is_some();a||b}
pub fn cancel_pending()->api::Result<()>{if UI.with(|u|discard_pending(&mut u.borrow_mut())) { notice("Pending operation cancelled; no changes saved.".into()); }crate::refresh()}
pub fn open_last_export()->api::Result<()> {
    let location=UI.with(|u|u.borrow().last_export.clone()).ok_or("No export in this IDE session")?;
    match location {
        ExportLocation::Work(f)=>exchange_ui::open_export(&f),
        // Explicit local-window action only; the destination came from the
        // native Save dialog, not the exchange data or a supplied path.
        ExportLocation::Selected(path)=>api::open_location(&path,None,None),
    }
}

const PRESETS: &[(&str,&str)] = &[("custom","Custom command / executable"),("build","Build & Launch"),("debug","Run / Debug"),("attach","Debug Attach"),("go","Go application")];
pub fn begin_new()->api::Result<()> {
    ensure_no_draft()?;
    if storage::load()?.profiles.len()>=MAX_PROFILES{return Err("Profile limit reached".into());}
    let mut p=Profile::blank();p.category.clear();start_draft(p,None)?;
    UI.with(|u|{if let Some(d)=u.borrow_mut().draft.as_mut(){d.choosing_preset=true;}});
    Ok(())
}
fn apply_preset(d:&mut Draft,choice:&str)->api::Result<()> {
    match choice {
        "custom"=>{},
        "build"=>d.profile.build=Some(BuildSpec::default()),
        "debug"=>d.profile.debug=Some(DebugSpec::default()),
        "attach"=>d.profile.debug=Some(DebugSpec{request:"attach".into(),..Default::default()}),
        "go"=>d.go=Some(GoPreset{package:"./cmd/A".into(),output:String::new(),target:String::new()}),
        _=>return Err("Unknown preset".into()),
    }
    d.choosing_preset=false;d.renew();Ok(())
}
pub fn begin_edit(profile:Profile)->api::Result<()>{start_draft(profile.clone(),Some(profile))}

fn go_profile(g:&GoPreset)->api::Result<Profile>{
    let package=g.package.trim(); let output=g.output.trim();
    if package.is_empty() || package.starts_with('-') || output.is_empty() { return Err("Main package and executable output are required".into()); }
    let (chain, executable)=match g.target.as_str(){
        "windows" if output.to_ascii_lowercase().ends_with(".exe") => (Chain::Windows,output.to_string()),
        "windows" => return Err("Windows executable output must end with .exe".into()),
        "posix" => (Chain::Posix,output.to_string()),
        _=>return Err("Choose the target OS".into()),
    };
    // Require explicit relative or absolute paths, avoiding PATH-based lookup.
    if !executable.starts_with("./") && !executable.starts_with(".\\") && !executable.starts_with('/') && !(g.target=="windows" && executable.as_bytes().get(1)==Some(&b':')) { return Err("Use an explicit output path, e.g. ./debug-a.exe or ./debug-a".into()); }
    let mut p=Profile::blank();p.category.clear();p.label=short(&format!("Go: {}",package.trim_start_matches("./")),80);p.command=executable.clone();p.chain=chain;
    p.build=Some(BuildSpec{command:"go".into(),args:vec!["build".into(),"-gcflags=all=-N -l".into(),"-o".into(),output.into(),package.into()]});
    p.debug=Some(DebugSpec{adapter:"Delve".into(),mode:"exec".into(),program:output.into(),before_launch:true,..Default::default()});
    Ok(p)
}

fn args_mut<'a>(p:&'a mut Profile,scope:&str)->api::Result<&'a mut Vec<String>> { match scope{"run"=>Ok(&mut p.args),"build"=>Ok(&mut p.build.as_mut().ok_or("No build")?.args),"debug"=>Ok(&mut p.debug.as_mut().ok_or("No debug")?.args),_=>Err("Unknown argument scope".into())} }
fn split_index(s:&str)->api::Result<(&str,usize)>{let(k,i)=s.rsplit_once('-').ok_or("Invalid row")?;Ok((k,i.parse().map_err(|_|"Invalid row index")?))}
fn set_text(p:&mut Profile,key:&str,value:&str)->api::Result<()> {
    if value.chars().count()>2000 || value.contains('\0'){return Err("Field is too long or contains NUL".into());}
    match key {
        "label"=>p.label=value.into(),"category"=>p.category=value.into(),"command"=>p.command=value.into(),
        "cwd"=>p.cwd=if value.trim().is_empty(){None}else{Some(value.into())},
        "build-command"=>p.build.as_mut().ok_or("No build")?.command=value.into(),
        "adapter"=>p.debug.as_mut().ok_or("No debug")?.adapter=value.into(),"program"=>p.debug.as_mut().ok_or("No debug")?.program=value.into(),"mode"=>p.debug.as_mut().ok_or("No debug")?.mode=value.into(),
        _=>{let(k,i)=split_index(key)?;if k=="env" { *p.env.values_mut().nth(i).ok_or("Stale env row")?=value.into(); }
            else {let scope=k.strip_suffix("-arg").ok_or("Unknown input")?;*args_mut(p,scope)?.get_mut(i).ok_or("Stale argument row")?=value.into();}}
    } Ok(())
}
fn edit_event(id:&str,event:&ViewEvent)->api::Result<bool>{
    let mut d=match draft(){Ok(d)=>d,Err(_)=>return Ok(false)};
    let prefix=d.id("");
    let Some(key)=id.strip_prefix(prefix.as_str()) else{return Ok(false);};
    if d.choosing_preset {
        if !matches!(event,ViewEvent::Clicked){return Ok(false);}
        if key=="cancel"{set_draft(None);return Ok(true);}
        let Some(preset)=key.strip_prefix("preset-") else{return Ok(false);};
        apply_preset(&mut d,preset)?;set_draft(Some(d));return Ok(true);
    }
    if let Some(g)=d.go.as_mut(){
        match (key,event){
            ("cancel",ViewEvent::Clicked)=>{set_draft(None);return Ok(true);},
            ("go-apply",ViewEvent::Clicked)=>{d.profile=go_profile(g)?;d.go=None;d.renew();set_draft(Some(d));return Ok(true);},
            ("go-target",ViewEvent::Selected(v))=>{g.target=v.clone();set_draft(Some(d));return Ok(true);},
            ("go-package"|"go-output",ViewEvent::InputChanged(v)|ViewEvent::Submitted(v))=>{if v.len()>2000||v.contains('\0'){return Err("Invalid preset field".into());}if key=="go-package"{g.package=v.clone();}else{g.output=v.clone();}set_draft(Some(d));return Ok(false);},
            _=>return Ok(false),
        }
    }
    if let ViewEvent::InputChanged(value)|ViewEvent::Submitted(value)=event{
        if d.review{return Ok(false);}
        if key=="env-key" { if value.chars().count()>2000||value.contains('\0'){return Err("Invalid variable name".into());} d.env_key=value.clone(); } else { set_text(&mut d.profile,key,value)?; }set_draft(Some(d));return Ok(false); // keep focus on ordinary changes; Enter flushes host input
    }
    if d.review {
        if !matches!(event,ViewEvent::Clicked){return Ok(false);}
        match key {
            "back"=>{d.review=false;d.renew();set_draft(Some(d));},
            "commit"=>{let mut store=storage::load()?;let existing=if let Some(original)=&d.original{if store.get(original.id)?!=original{return Err("Profile changed; cancel and reopen editor".into());}Some(original.id)}else{None};store.save_profile(d.profile,existing)?;storage::save(&store)?;set_draft(None);notice("Configuration saved.".into());},
            _=>return Ok(false),
        } return Ok(true);
    }
    let p=&mut d.profile;
    match (key,event){
        ("cancel",ViewEvent::Clicked)=>{set_draft(None);return Ok(true);},
        ("review",ViewEvent::Clicked)=>{let mut check=p.clone();check.id=check.id.max(1);check.validate()?;if serde_json::to_vec(&check).map_err(|e|e.to_string())?.len()>exchange_ui::MAX_ENTRY{return Err("Profile exceeds 8 KiB; reduce its size".into());}d.review=true;d.renew();set_draft(Some(d));return Ok(true);},
        ("build-enabled",ViewEvent::Toggled(on))=>{if *on {p.build.get_or_insert_with(Default::default);}else{p.build=None;p.chain=Chain::Separate;if let Some(debug)=&mut p.debug{debug.before_launch=false;}}},
        ("debug-enabled",ViewEvent::Toggled(on))=>{if *on{p.debug.get_or_insert_with(Default::default);}else{p.debug=None;}},
        ("before-launch",ViewEvent::Toggled(on))=>p.debug.as_mut().ok_or("No debug")?.before_launch=*on,
        ("chain",ViewEvent::Selected(value))=>p.chain=Chain::parse(value)?,
        ("reveal",ViewEvent::Selected(value))=>p.reveal=Reveal::parse(value)?,
        ("request",ViewEvent::Selected(value))=>{let debug=p.debug.as_mut().ok_or("No debug")?;debug.request=value.clone();if value=="attach"{debug.before_launch=false;}},
        ("add-env",ViewEvent::Clicked)=>{if p.env.len()>=128{return Err("Too many variables".into());}let k=d.env_key.trim();if k.is_empty()||k.contains('=')||k.contains('\0')||p.env.contains_key(k){return Err("Invalid or duplicate variable name".into());}p.env.insert(k.into(),String::new());d.env_key.clear();},
        ("add-option",ViewEvent::Clicked)=>{let opts=&mut p.debug.as_mut().ok_or("No debug")?.options;if opts.len()>=64{return Err("Too many options".into());}let Some(k)=api::prompt_input("Adapter-specific property name",None)? else{return Ok(false);};if k.trim().is_empty()||DebugSpec::reserved(&k)||opts.contains_key(&k){return Err("Invalid, reserved or duplicate option".into());}let Some(value)=api::prompt_input("JSON value (string, number, boolean, array or object)",None)? else{return Ok(false);};opts.insert(k,serde_json::from_str(&value).map_err(|e|e.to_string())?);},
        (key,ViewEvent::Clicked) if key.starts_with("add-")&&key.ends_with("-arg")=>{let scope=&key[4..key.len()-4];let args=args_mut(p,scope)?;if args.len()>=128{return Err("Too many arguments".into());}args.push(String::new());},
        (key,ViewEvent::Clicked) if key.starts_with("remove-")=>{let(kind,i)=split_index(&key[7..])?;match kind{
            "env"=>{let k=p.env.keys().nth(i).ok_or("Stale variable")?.clone();p.env.remove(&k);},
            "option"=>{let opts=&mut p.debug.as_mut().ok_or("No debug")?.options;let k=opts.keys().nth(i).ok_or("Stale option")?.clone();opts.remove(&k);},
            _=>{let scope=kind.strip_suffix("-arg").ok_or("Unknown row")?;let args=args_mut(p,scope)?;if i>=args.len(){return Err("Stale argument".into());}args.remove(i);},}},
        (key,ViewEvent::Clicked) if key.starts_with("option-")=>{let(_,i)=split_index(key)?;let opts=&mut p.debug.as_mut().ok_or("No debug")?.options;let val=opts.values_mut().nth(i).ok_or("Stale option")?;let Some(text)=api::prompt_input("New JSON value",Some(&val.to_string()))? else{return Ok(false);};*val=serde_json::from_str(&text).map_err(|e|e.to_string())?;},
        _=>return Ok(false),
    }
    // Structural changes get new field IDs so queued events cannot edit a different row.
    d.renew();set_draft(Some(d));Ok(true)
}

fn group(store:&Store,id:&str)->api::Result<String>{let i=id.strip_prefix("group-").ok_or("Unknown category")?.parse::<usize>().map_err(|_|"Invalid category")?;store.categories().into_iter().filter(|c|!c.is_empty()).nth(i).map(str::to_string).ok_or("Category changed".into())}
fn profile_action(store:&mut Store,id:u64,action:&str)->api::Result<()> {
    let p=store.get(id)?.clone();
    match action{
        "select"=>{store.select(id)?;storage::save(store)?;},
        "run"=>execution::run(&p)?,"debug"=>execution::debug(&p)?,"build"=>execution::build(&p)?,
        "edit"=>begin_edit(p)?,
        "more"=>{
            let items=profile_menu(&p,store).into_iter().map(|(id,label)|PickItem{id:id.into(),label:label.into(),detail:None}).collect::<Vec<_>>();
            if let Some(choice)=api::quick_pick(&format!("Actions for {}",p.label),&items)? {
                let mut latest=storage::load()?;
                if latest.get(id)?!=&p{return Err("Configuration changed; reopen actions".into());}
                return profile_action(&mut latest,id,&choice);
            }
        },
        "pin"=>{
            let old=store.pin(id).cloned();
            let items=PinAction::ALL.into_iter().filter(|a|a.available(&p)).map(|a|PickItem{id:a.key().into(),label:a.label().into(),detail:Some(if old.as_ref().is_some_and(|pin|pin.action==a){"Current pinned action"}else{"Pin this action"}.into())}).collect::<Vec<_>>();
            if let Some(choice)=api::quick_pick(&format!("Pin: {}",short(&p.label,60)),&items)? {
                let mut latest=storage::load()?;
                if latest.get(id)?!=&p || latest.pin(id)!=old.as_ref() {return Err("Configuration or pin changed; reopen actions".into());}
                latest.set_pin(id,PinAction::parse(&choice)?)?;storage::save(&latest)?;
                notice("Pinned to Sidebar".into());
            }
        },
        "pin-icon"=>{
            let old=store.pin(id).cloned().ok_or("Profile is not pinned")?;
            let mut items=vec![PickItem{id:"default".into(),label:"Action icon (default)".into(),detail:None}];
            items.extend(PIN_ICONS.iter().map(|(key,label)|PickItem{id:(*key).into(),label:(*label).into(),detail:Some((*key).into())}));
            if let Some(choice)=api::quick_pick(&format!("Sidebar icon: {}",short(&p.label,60)),&items)? {
                let mut latest=storage::load()?;
                if latest.get(id)?!=&p || latest.pin(id)!=Some(&old) {return Err("Configuration or pin changed; reopen actions".into());}
                latest.set_pin_icon(id,if choice=="default"{None}else{Some(choice)})?;storage::save(&latest)?;
            }
        },
        "unpin"=>{store.unpin(id)?;storage::save(store)?;},
        "pin-up"|"pin-down"=>{store.move_pin(id,action=="pin-up")?;storage::save(store)?;},
        "copy"=>{if store.profiles.len()>=MAX_PROFILES{return Err("Profile limit reached".into());}let mut p=p;p.id=0;p.label=format!("{} copy",short(&p.label,74));start_draft(p,None)?;},
        "delete"=>{let items=[PickItem{id:"cancel".into(),label:"Cancel".into(),detail:None},PickItem{id:"delete".into(),label:"Delete configuration".into(),detail:Some(p.label.clone())}];if api::quick_pick("Delete configuration?",&items)?.as_deref()==Some("delete"){let mut latest=storage::load()?;if latest.get(id)?!=&p{return Err("Configuration changed".into());}latest.remove(id)?;storage::save(&latest)?;}},
        "export"=>start_export(vec![exchange::Portable::from(&p)])?,
        _=>return Err("Unknown configuration action".into()),
    } Ok(())
}
fn panel_actions()->api::Result<()> {
    let mut items=vec![
        PickItem{id:"import".into(),label:"Import Profiles".into(),detail:None},
        PickItem{id:"export".into(),label:"Export Profiles".into(),detail:None},
        PickItem{id:"cleanup".into(),label:"Clean Generated Debug Scenarios".into(),detail:None},
        PickItem{id:"refresh".into(),label:"Refresh".into(),detail:None},
        PickItem{id:"pin-labels".into(),label:if storage::load()?.pin_labels{"Sidebar: icons only".into()}else{"Sidebar: icons and names".into()},detail:None},
        PickItem{id:"capabilities".into(),label:"Host Bridge: Capabilities".into(),detail:None},
        PickItem{id:"diagnostics".into(),label:"Host Bridge: Diagnostics".into(),detail:None},
        PickItem{id:"benchmark".into(),label:"Host Bridge: Benchmark".into(),detail:None},
    ];
    if UI.with(|u|u.borrow().last_export.is_some()) {
        items.insert(2,PickItem{id:"open-last-export".into(),label:"Open Last Export (Local Window)".into(),detail:None});
    }
    match api::quick_pick("Run Configurations actions",&items)?.as_deref(){
        Some("import")=>import_panel(),Some("export")=>prepare_export(),
        Some("cleanup")=>host::cleanup_debug(),Some("open-last-export")=>open_last_export(),
        Some("capabilities")=>host::capabilities(),Some("diagnostics")=>host::report(),Some("benchmark")=>host::startup(),
        Some("pin-labels")=>{let mut store=storage::load()?;store.pin_labels=!store.pin_labels;storage::save(&store)},
        Some("refresh")|None=>Ok(()),_=>Err("Unknown panel action".into()),
    }
}
fn main_event(id:&str,event:&ViewEvent)->api::Result<()> {
    ensure_no_draft()?;
    let mut store=storage::load()?;
    if id.starts_with("group-") { let category=group(&store,id)?;UI.with(|u|{let mut u=u.borrow_mut();match event{ViewEvent::Toggled(true)=>{u.collapsed.remove(&category);},ViewEvent::Toggled(false)=>{u.collapsed.insert(category);},ViewEvent::Clicked=>{if !u.collapsed.remove(&category){u.collapsed.insert(category);}},_=>{}}});return Ok(()); }
    if let ViewEvent::MenuChosen(action)=event { let id=id.strip_prefix("select-").ok_or("Invalid menu target")?.parse().map_err(|_|"Invalid profile ID")?;return profile_action(&mut store,id,action); }
    if !matches!(event,ViewEvent::Clicked){return Ok(());}
    match id{
        "add"=>begin_new()?,"pick"=>pick_profile()?,"import"=>import_panel()?,"export"=>prepare_export()?,"open-last-export"=>open_last_export()?,
        "cleanup-debug"=>host::cleanup_debug()?,"panel-actions"=>panel_actions()?,
        "refresh"=>{},
        _=>{let (kind,id)=id.rsplit_once('-').ok_or("Unknown action")?;let id=id.parse::<u64>().map_err(|_|"Invalid profile ID")?;let action=if let Some(a)=kind.strip_prefix("active-"){if store.active!=Some(id){return Err("Active configuration changed".into());}a}else{kind};profile_action(&mut store,id,action)?;},
    } Ok(())
}
pub fn on_event(id:&str,event:&ViewEvent)->api::Result<()> {
    let result=if id.starts_with("exchange-"){exchange_event(id,event).map(|_|true)}else if id.starts_with("draft-"){edit_event(id,event)}else{main_event(id,event).map(|_|true)};
    match result {Ok(false)=>return Ok(()),Ok(true)=>{},Err(e)=>{api::show_notification(api::NotificationLevel::Error,&e)?;return Ok(());}};
    crate::refresh()
}

fn prepare_import_text(text:&str)->api::Result<()> {
    ensure_no_draft()?;storage::load()?;
    let entries=exchange::parse(text)?;
    UI.with(|u|{u.borrow_mut().exchange=Some(Session::new(entries,true));});
    Ok(())
}
// View events have no editor delegate in Lathe 1.28.0. On Windows choose
// a saved JSON file explicitly; elsewhere use the native text prompt.
// Never cache a last active editor or fall back to a different file silently.
fn import_panel()->api::Result<()> {
    ensure_no_draft()?;storage::load()?;
    let text=match zed_extension_api::current_platform().0 {
        zed_extension_api::Os::Windows => host::choose_import_file()?,
        _ => api::prompt_input("Paste compact exchange JSON", None)?,
    };
    if let Some(text)=text { prepare_import_text(&text)?; }
    Ok(())
}
fn prepare_import()->api::Result<()> {
    ensure_no_draft()?;storage::load()?;
    let buffer=api::active_buffer()?.ok_or("Open the exchange JSON in a text editor, then invoke Import from Active File")?;
    prepare_import_text(&buffer.text)
}
pub fn import_file()->api::Result<()> {prepare_import()?;crate::refresh()?;host::reveal_panel()}
pub fn import_legacy_sidebar()->api::Result<()> {
    ensure_no_draft()?;storage::load()?;
    let buffer=api::active_buffer()?.ok_or("Open the legacy Sidebar export JSON in a text editor")?;
    let entries=exchange::parse_legacy_sidebar(&buffer.text)?;
    UI.with(|u|u.borrow_mut().exchange=Some(Session::new(entries,true)));
    crate::refresh()?;host::reveal_panel()
}
fn start_export(entries:Vec<exchange::Portable>)->api::Result<()> {if entries.is_empty(){return Err("Nothing to export".into());}UI.with(|u|{let mut u=u.borrow_mut();u.exchange=Some(Session::new(entries,false));});Ok(())}
fn prepare_export()->api::Result<()>{ensure_no_draft()?;let store=storage::load()?;start_export(store.profiles.iter().map(exchange::Portable::from).collect())}
pub fn begin_export()->api::Result<()>{prepare_export()?;crate::refresh()?;host::reveal_panel()}
fn exchange_event(id:&str,event:&ViewEvent)->api::Result<()> {
    let action=UI.with(|u|u.borrow_mut().exchange.as_mut().ok_or("No active exchange")?.event(id,event))?;
    match action{
        Action::Changed=>{},Action::Cancel=>UI.with(|u|u.borrow_mut().exchange=None),
        Action::Commit=>{
            let session=UI.with(|u|u.borrow().exchange.clone()).ok_or("No exchange")?;
            let entries=session.chosen();
            let msg=if session.importing {
                let(next,count)=exchange::merge(&storage::load()?,&entries)?;
                if count>0 { storage::save(&next)?; }
                format!("Imported {count}; skipped {} existing. Nothing executed.",entries.len()-count)
            } else if matches!(zed_extension_api::current_platform().0, zed_extension_api::Os::Windows) {
                let text=exchange::encode(entries)?;
                let Some(path)=host::choose_export_file(&text)? else { return Ok(()); };
                UI.with(|u|u.borrow_mut().last_export=Some(ExportLocation::Selected(path.clone())));
                format!("Exported {path}")
            } else {
                let path=exchange::export(entries)?;
                exported(path.clone());
                format!("Exported {}",exchange_ui::export_path(&path).unwrap_or(path))
            };
            UI.with(|u|u.borrow_mut().exchange=None);
            notice(msg);
        },
    }Ok(())
}
#[cfg(test)]
mod tests{use super::*;
    #[test] fn cancel_preserves_other_state(){let mut u=Ui::default();u.exchange=Some(Session::new(vec![exchange::Portable::from(&Profile::blank())],true));u.collapsed.insert("Test".into());u.last_export=Some(ExportLocation::Work("test.json".into()));assert!(discard_pending(&mut u));assert!(u.exchange.is_none()&&u.collapsed.contains("Test")&&u.last_export.is_some());assert!(!discard_pending(&mut u));}
    #[test] fn go_preset_generates_real_build_run_debug(){let g=GoPreset{package:"./cmd/A".into(),output:"./debug-a.exe".into(),target:"windows".into()};let mut p=go_profile(&g).unwrap();p.id=1;p.validate().unwrap();assert_eq!(p.chain,Chain::Windows);assert_eq!(p.command,"./debug-a.exe");assert_eq!(p.build.unwrap().args,vec!["build","-gcflags=all=-N -l","-o","./debug-a.exe","./cmd/A"]);assert!(p.debug.unwrap().before_launch);}
    #[test] fn input_updates_only_named_field(){let mut p=Profile::blank();p.args.push("old".into());set_text(&mut p,"run-arg-0","a b").unwrap();assert_eq!(p.args,["a b"]);assert!(set_text(&mut p,"run-arg-1","x").is_err());}
}
