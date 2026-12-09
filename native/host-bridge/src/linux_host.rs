//! X11 only; never inject into XWayland or a remote display.
use crate::Result;
use serde_json::{Value,json};
use x11rb::{connection::Connection, protocol::{xproto::{ConnectionExt,AtomEnum,KEY_PRESS_EVENT,KEY_RELEASE_EVENT},xtest::ConnectionExt as _}};
use std::{fs,time::Instant};
fn err(e:impl std::fmt::Display)->String{e.to_string()}
pub fn dispatch(op:&str)->Result<Value>{
    let start=Instant::now();
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s|s.eq_ignore_ascii_case("wayland")){return Err("Wayland: use the native keybinding manually".into());}
    let display=std::env::var("DISPLAY").map_err(err)?;
    if !display.starts_with(':') && !display.starts_with("unix:"){return Err("Nonlocal X11 display refused".into());}
    let status=fs::read_to_string("/proc/self/status").map_err(err)?;
    let pid:u32=status.lines().find_map(|s|s.strip_prefix("PPid:")).ok_or("Parent PID unavailable")?.trim().parse().map_err(err)?;
    let exe=fs::read_link(format!("/proc/{pid}/exe")).map_err(err)?;
    if exe.file_name().and_then(|s|s.to_str())!=Some("lathe-editor"){return Err("Unexpected parent executable".into());}
    let (conn,screen)=x11rb::connect(None).map_err(err)?;
    if conn.setup().roots.len()!=1{return Err("Multiple X11 screens; use native keybinding manually".into());}
    let root=conn.setup().roots[screen].root;
    let atom=|s:&[u8]|->Result<u32>{let a=conn.intern_atom(true,s).map_err(err)?.reply().map_err(err)?.atom;if a==0{Err("Window manager lacks EWMH properties".into())}else{Ok(a)}};
    let active=atom(b"_NET_ACTIVE_WINDOW")?;let clients=atom(b"_NET_CLIENT_LIST")?;let owner=atom(b"_NET_WM_PID")?;
    let get=|w:u32,a:u32,t:AtomEnum|->Result<Vec<u32>>{let r=conn.get_property(false,w,a,t,0,4096).map_err(err)?.reply().map_err(err)?;if r.bytes_after!=0{return Err("Truncated window property".into());}Ok(r.value32().ok_or("Missing X11 property")?.collect())};
    let guard=||->Result<u32>{let a=get(root,active,AtomEnum::WINDOW)?;if a.len()!=1{return Err("No unique foreground window".into());}let mut ours=Vec::new();for w in get(root,clients,AtomEnum::WINDOW)?{let ids=get(w,owner,AtomEnum::CARDINAL)?;if ids.len()!=1{return Err("Window ownership unavailable".into());}if ids[0]==pid{ours.push(w);}}if ours.as_slice()!=a.as_slice(){return Err("Expected one foreground Lathe window".into());}let mut focus=conn.get_input_focus().map_err(err)?.reply().map_err(err)?.focus;for _ in 0..64{if focus==a[0]{return Ok(focus);}if focus<=1||focus==root{break;}focus=conn.query_tree(focus).map_err(err)?.reply().map_err(err)?.parent;}Err("Keyboard focus is outside Lathe".into())};
    let window=guard()?;let guard_us=start.elapsed().as_micros() as u64;
    if op=="guard"{return Ok(json!({"guard_us":guard_us,"host_pid":pid,"single_window":true}));}
    let first=conn.setup().min_keycode;let count=u16::from(conn.setup().max_keycode)-u16::from(first)+1;
    let mapping=conn.get_keyboard_mapping(first,u8::try_from(count).map_err(err)?).map_err(err)?.reply().map_err(err)?;
    let width=usize::from(mapping.keysyms_per_keycode);if width==0{return Err("Empty keyboard mapping".into());}
    let code=|sym:u32|->Result<u8>{let i=mapping.keysyms.chunks(width).position(|k|k.first()==Some(&sym)).ok_or("Required keysym not mapped")?;Ok(first+u8::try_from(i).map_err(err)?)};
    let keys=[code(0xffe3)?,code(0xffe9)?,code(0xffe1)?,code(if op=="panel"{0xffc6}else{0xffc7})?];
    if conn.query_keymap().map_err(err)?.reply().map_err(err)?.keys.iter().any(|b|*b!=0)||guard()?!=window{return Err("Focus changed or physical key held".into());}
    let before=Instant::now();let mut pressed=Vec::new();
    let send=|kind:u8,key:u8|->Result<()>{conn.xtest_fake_input(kind,key,0,root,0,0,0).map_err(err)?.check().map_err(err)};
    let result=(||->Result<()>{for key in keys{send(KEY_PRESS_EVENT,key)?;pressed.push(key);}while let Some(&key)=pressed.last(){send(KEY_RELEASE_EVENT,key)?;pressed.pop();}Ok(())})();
    for key in pressed.into_iter().rev(){let _=send(KEY_RELEASE_EVENT,key);}result?;conn.flush().map_err(err)?;
    Ok(json!({"guard_us":guard_us,"send_us":before.elapsed().as_micros() as u64,"submitted":true}))
}
