//! A second native panel of the runner, not an independent task store.
use crate::{execution, profiles::PinAction, storage, ui};
use lathe_extension_api::{self as api, ButtonNode, NodeKind, TextStyle, Tone, ViewBuilder, ViewEvent};

pub const PANEL: &str = "pinned-configurations";
const LABEL_CHARS: usize = 20;

// Keep the vertical launcher usable in a narrow user-resized dock. The
// dock's physical width is owned by Lathe, not by the extension API.
fn pin_label(name: &str, show_names: bool) -> String {
    if show_names { ui::short(name, LABEL_CHARS) } else { String::new() }
}

pub fn render() -> api::Result<()> {
    let mut view=ViewBuilder::column();
    match storage::load() {
        Err(e)=>{view.toned_text(&ui::short(&e,500),TextStyle::Body,Tone::Error);view.button("refresh","Retry",None);},
        Ok(store)=>{
            if store.pins.is_empty() {view.text("No pins yet.",TextStyle::Muted);}
            else {
                let pending=ui::pending().is_some();
                view.scrolling(|v| {
                    for pin in &store.pins {
                        // The store validates pin references on load.
                        let Ok(p)=store.get(pin.profile_id) else {continue;};
                        let available=pin.action.available(p);
                        let label=pin_label(&p.label,store.pin_labels);
                        v.push(NodeKind::Button(ButtonNode {
                            id:format!("pin-{}-{}",pin.action.key(),p.id), label,
                            icon:Some(pin.icon().into()),
                            tooltip:Some(format!("{}: {}{}",pin.action.label(),p.label,if !available{" (unavailable; change pinned action)"}else if pending{" (finish pending operation first)"}else{""})),
                            disabled:pending||!available,
                        }));
                    }
                });
            }
        },
    }
    api::update_view(PANEL,&view.build())
}

fn handle(id:&str,event:&ViewEvent)->api::Result<()> {
    if !matches!(event,ViewEvent::Clicked){return Ok(());}
    if id=="refresh" {return crate::refresh();}
    ui::ensure_no_draft()?;
    let (action,id)=id.strip_prefix("pin-").and_then(|s|s.rsplit_once('-')).ok_or("Unknown Sidebar action")?;
    let action=PinAction::parse(action)?;
    let id=id.parse::<u64>().map_err(|_|"Invalid pinned profile ID")?;
    let store=storage::load()?;
    let pin=store.pin(id).ok_or("Pin was removed; refresh Sidebar")?;
    if pin.action!=action {return Err("Pin action changed; refresh Sidebar".into());}
    let profile=store.get(id)?;
    if !action.available(profile){return Err("Pinned action is unavailable; change it in Run Configurations".into());}
    // Click invokes the explicitly pinned action on the latest saved profile.
    // Do not change the active profile; never run from rendering or lifecycle.
    match action {
        PinAction::Run=>execution::run(profile)?,
        PinAction::Build=>execution::build(profile)?,
        PinAction::Debug=>execution::debug(profile)?,
    }
    crate::refresh()
}

pub fn on_event(id:&str,event:&ViewEvent)->api::Result<()> {
    if let Err(e)=handle(id,event){api::show_notification(api::NotificationLevel::Error,&e)?;}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_labels_keep_short_names_and_allow_icon_only() {
        assert_eq!(pin_label("Go: cmd/A", true), "Go: cmd/A");
        assert_eq!(pin_label("Go: cmd/A", false), "");
        let label = pin_label("А very long configuration name", true);
        assert_eq!(label.chars().count(), LABEL_CHARS);
        assert!(label.ends_with('…'));
    }
}
