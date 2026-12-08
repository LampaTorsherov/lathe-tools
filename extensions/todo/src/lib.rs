use lathe_extension_api as api;
use api::{DockSide, SurfaceEvent, TaskReveal, TaskSpec, TextStyle, ViewBuilder, ViewEvent};
use std::cell::RefCell;
use zed_extension_api as zed;

mod markers;
use markers::{Marker, scan, TAGS};

const PANEL: &str = "todo";
const MAX_ROWS: usize = 300;

struct Snapshot {
    path: String,
    absolute: Option<String>,
    markers: Vec<Marker>,
}

thread_local! {
    static SNAPSHOT: RefCell<Option<Snapshot>> = const { RefCell::new(None) };
}

fn render() -> api::Result<()> {
    let mut view = ViewBuilder::column();
    view.text("TODO", TextStyle::Heading)
        .text("Experimental terminal fallback (not the TODO index)", TextStyle::Muted)
        .nested(true, |row| {
            row.button("todo-list", "List", None)
                .button("todo-count", "Count", None);
        })
        .divider()
        .text("Last explicitly scanned file", TextStyle::Heading)
        .text("Use TODO: Scan Active File from the editor.", TextStyle::Muted);

    SNAPSHOT.with(|slot| {
        if let Some(snapshot) = slot.borrow().as_ref() {
            view.text(&snapshot.path, TextStyle::Body)
                .text(&format!("{} markers (snapshot)", snapshot.markers.len()), TextStyle::Muted);
            if snapshot.absolute.is_none() {
                view.text("No absolute local path; use the editor for navigation.", TextStyle::Muted);
            }
            view.scrolling(|list| {
                for (i, marker) in snapshot.markers.iter().take(MAX_ROWS).enumerate() {
                    list.list_item(
                        &format!("marker-{i}"),
                        &format!("{}: {}", marker.line, marker.tag),
                        Some(&marker.text),
                    );
                }
            });
            if snapshot.markers.len() > MAX_ROWS {
                view.text("Only the first 300 markers are shown.", TextStyle::Muted);
            }
        } else {
            view.text("No file scanned.", TextStyle::Muted);
        }
    });
    api::update_view(PANEL, &view.build())
}

fn scan_active() -> api::Result<()> {
    let buffer = api::active_buffer()?.ok_or("Open a source file first")?;
    if buffer.text.len() > 2 * 1024 * 1024 {
        return Err("File is larger than the 2 MiB scan limit".into());
    }
    let path = buffer.path.ok_or("This buffer has no project file path")?;
    let markers = scan(&buffer.text);
    SNAPSHOT.with(|slot| {
        *slot.borrow_mut() = Some(Snapshot {
            path,
            absolute: buffer.abs_path,
            markers,
        });
    });
    render()
}

fn todo_task(action: &str) -> api::Result<()> {
    api::spawn_task(&TaskSpec {
        label: format!("TODO: {action}"),
        command: "todo-tree".into(),
        args: vec![action.into()],
        cwd: None,
        env: vec![("TODO_TREE_TAGS".into(), TAGS.join(","))],
        reveal: TaskReveal::NoFocus,
    })
}

fn on_click(id: &str) -> api::Result<()> {
    match id {
        "todo-list" => todo_task("scan"),
        "todo-count" => todo_task("stats"),
        _ => {
            let Some(index) = id.strip_prefix("marker-").and_then(|s| s.parse::<usize>().ok()) else {
                return Ok(());
            };
            let target = SNAPSHOT.with(|slot| {
                let slot = slot.borrow();
                let snapshot = slot.as_ref()?;
                let marker = snapshot.markers.get(index)?;
                Some((snapshot.absolute.clone()?, marker.line, marker.column))
            });
            let (path, line, column) = target.ok_or("No local navigation target; rescan the active file")?;
            api::open_location(&path, Some(line), Some(column))
        }
    }
}

struct TodoExtension;
impl zed::Extension for TodoExtension {
    fn new() -> Self {
        api::register_panel(PANEL, "TODO", None, DockSide::Left).expect("register panel");
        api::register_command("scan-active-file", "Scan Active File", scan_active).expect("register scan command");
        api::register_command("clear-snapshot", "Clear TODO Snapshot", || {
            SNAPSHOT.with(|slot| *slot.borrow_mut() = None);
            render()
        }).expect("register clear command");
        api::on_surface_event(|event| match event {
            SurfaceEvent::ViewShown(id) if id == PANEL => render(),
            _ => Ok(()),
        });
        api::on_view_event(|view_id, id, event| {
            if view_id == PANEL && matches!(event, ViewEvent::Clicked) {
                on_click(id)
            } else {
                Ok(())
            }
        });
        Self
    }
}
zed::register_extension!(TodoExtension);
