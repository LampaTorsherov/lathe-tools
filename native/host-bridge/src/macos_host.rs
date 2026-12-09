//! macOS targeted CGEvent backend. Fail closed if Accessibility is unavailable.
use crate::Result;
use serde_json::{Value,json};
use std::{ffi::{c_void,CStr},ptr,time::Instant};
type Ref=*const c_void;
#[link(name="ApplicationServices",kind="framework")]
unsafe extern "C" {
 fn AXIsProcessTrusted()->u8;
 fn AXUIElementCreateSystemWide()->Ref;
 fn AXUIElementCreateApplication(pid:i32)->Ref;
 fn AXUIElementCopyAttributeValue(element:Ref,attr:Ref,value:*mut Ref)->i32;
 fn AXUIElementGetPid(element:Ref,pid:*mut i32)->i32;
 fn CGEventSourceKeyState(state:i32,key:u16)->bool;
 fn CGEventCreateKeyboardEvent(source:Ref,key:u16,down:bool)->Ref;
 fn CGEventSetFlags(event:Ref,flags:u64);
 fn CGEventPostToPid(pid:i32,event:Ref);
}
#[link(name="CoreFoundation",kind="framework")]
unsafe extern "C" {
 fn CFRelease(obj:Ref);
 fn CFStringCreateWithCString(alloc:Ref,s:*const std::ffi::c_char,encoding:u32)->Ref;
 fn CFGetTypeID(obj:Ref)->usize;
 fn CFArrayGetTypeID()->usize;
 fn CFArrayGetCount(obj:Ref)->isize;
}
unsafe extern "C" {fn getppid()->i32;fn proc_pidpath(pid:i32,buffer:*mut c_void,size:u32)->i32;}
struct Obj(Ref);
impl Obj{fn new(p:Ref)->Result<Self>{if p.is_null(){Err("macOS API returned null".into())}else{Ok(Self(p))}}}
impl Drop for Obj{fn drop(&mut self){unsafe{CFRelease(self.0)}}}
fn attr(o:&Obj,name:&CStr)->Result<Obj>{unsafe{let s=Obj::new(CFStringCreateWithCString(ptr::null(),name.as_ptr(),0x08000100))?;let mut v=ptr::null();if AXUIElementCopyAttributeValue(o.0,s.0,&mut v)!=0{return Err("Accessibility attribute unavailable".into());}Obj::new(v)}}
fn guard(pid:i32)->Result<()> {unsafe{
 if AXIsProcessTrusted()==0{return Err("Accessibility permission unavailable; use native keybinding manually".into());}
 let sys=Obj::new(AXUIElementCreateSystemWide())?;let active=attr(&sys,c"AXFocusedApplication")?;let mut p=0;
 if AXUIElementGetPid(active.0,&mut p)!=0||p!=pid{return Err("Lathe is not foreground".into());}
 let app=Obj::new(AXUIElementCreateApplication(pid))?;let windows=attr(&app,c"AXWindows")?;
 if CFGetTypeID(windows.0)!=CFArrayGetTypeID()||CFArrayGetCount(windows.0)!=1{return Err("Expected one accessible Lathe window".into());}let _=attr(&app,c"AXFocusedWindow")?;Ok(())
}}
pub fn dispatch(op:&str)->Result<Value>{unsafe{
 let start=Instant::now();let pid=getppid();let mut buf=[0u8;4096];let n=proc_pidpath(pid,buf.as_mut_ptr().cast(),buf.len() as u32);
 if n<=0{return Err("Cannot identify direct parent".into());}let path=CStr::from_bytes_until_nul(&buf).map_err(|e|e.to_string())?.to_string_lossy();let path=path.to_ascii_lowercase();
 if !path.contains("lathe.app/contents/macos/")||!matches!(path.rsplit('/').next(),Some("lathe"|"lathe-editor"|"zed")){return Err("Unexpected parent application".into());}
 guard(pid)?;let guard_us=start.elapsed().as_micros() as u64;if op=="guard"{return Ok(json!({"guard_us":guard_us,"host_pid":pid,"single_window":true}));}
 let key=if op=="panel"{101}else{109};for k in [54,55,56,57,58,59,60,61,62,101,109]{if CGEventSourceKeyState(1,k){return Err("Physical modifier or function key held".into());}}
 let before=Instant::now();let down=Obj::new(CGEventCreateKeyboardEvent(ptr::null(),key,true))?;let up=Obj::new(CGEventCreateKeyboardEvent(ptr::null(),key,false))?;
 let flags=(1<<17)|(1<<18)|(1<<19);CGEventSetFlags(down.0,flags);CGEventSetFlags(up.0,flags);guard(pid)?;
 CGEventPostToPid(pid,down.0);CGEventPostToPid(pid,up.0);Ok(json!({"guard_us":guard_us,"send_us":before.elapsed().as_micros() as u64,"submitted":true}))
}}
