//! Installer-only, fixed default keymap setup. The WASM manifest never grants
//! keymap-install. Runtime capabilities reports declaration status read-only.
use crate::{Result, publisher};
use serde_json::{Value, json, Map};
use std::{fs, io::Write, path::{Path, PathBuf}};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const KEYS: [&str; 2] = ["ctrl-alt-shift-f9", "ctrl-alt-shift-f10"];
fn expected() -> [Value; 2] {
    [json!(["extension::TogglePanel",{"extension_id":"lathe-run-configurations","panel":"run-configurations"}]), json!("debugger::Start")]
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status { Present, Missing, Conflict }
impl Status {
    fn name(self) -> &'static str { match self { Self::Present=>"present", Self::Missing=>"missing", Self::Conflict=>"conflict" } }
}
struct Plan { status: [Status; 2], updated: Option<String> }

// serde_json keeps only the last occurrence of a duplicate object key.
// Reject duplicate keys before planning any write, even in unrelated sections.
fn count_keys(value: &Value) -> usize {
    match value {
        Value::Object(m) => m.len() + m.values().map(count_keys).sum::<usize>(),
        Value::Array(a) => a.iter().map(count_keys).sum(),
        _ => 0,
    }
}
fn raw_key_count(clean: &str) -> usize {
    let b=clean.as_bytes(); let mut i=0; let mut count=0;
    while i<b.len() {
        if b[i]!=b'"' { i+=1; continue; }
        i+=1;
        while i<b.len() {
            match b[i] { b'\\'=>i+=2, b'"'=>{i+=1;break;}, _=>i+=1 }
        }
        if b[i..].iter().find(|c| !c.is_ascii_whitespace())==Some(&b':') { count+=1; }
    }
    count
}
fn parse(input: &str) -> Result<(Value,usize,bool)> {
    let text=input.strip_prefix('\u{feff}').unwrap_or(input);
    let (clean,end,trailing)=publisher::normalize(text).map_err(|e|format!("Invalid keymap.json: {e}"))?;
    let value:Value=serde_json::from_str(&clean).map_err(|e|format!("Invalid keymap.json: {e}"))?;
    if raw_key_count(&clean)!=count_keys(&value) {return Err("Duplicate JSON object keys in keymap; merge manually".into());}
    Ok((value,end+input.len()-text.len(),trailing))
}
fn same_chord(part: &str, key: &str) -> bool {
    let mut a=part.to_ascii_lowercase().split('-').map(str::to_string).collect::<Vec<_>>();
    let mut b=key.split('-').collect::<Vec<_>>();
    a.sort_unstable(); b.sort_unstable();
    a.iter().map(String::as_str).eq(b)
}
fn plan(input: &str) -> Result<Plan> {
    if input.len()>MAX_BYTES {return Err("keymap.json too large".into());}
    let (value,end,trailing)=parse(input)?;
    let blocks=value.as_array().ok_or("Expected a keymap array")?;
    let actions=expected(); let mut hits=[0;2]; let mut exact=[0;2];
    for block in blocks {
        let block=block.as_object().ok_or("Expected keymap section object")?;
        let bindings=block.get("bindings").and_then(Value::as_object).ok_or("Expected keymap bindings object")?;
        let global=block.get("context").is_none_or(|v|v.as_str()==Some(""));
        for (binding,action) in bindings {
            for i in 0..KEYS.len() {
                if binding.split_whitespace().any(|part|same_chord(part,KEYS[i])) {
                    hits[i]+=1;
                    if global && binding==KEYS[i] && action==&actions[i] {exact[i]+=1;}
                }
            }
        }
    }
    let status=std::array::from_fn(|i| match (hits[i],exact[i]) {
        (0,0)=>Status::Missing,(1,1)=>Status::Present,_=>Status::Conflict
    });
    if status.contains(&Status::Conflict)||!status.contains(&Status::Missing){return Ok(Plan{status,updated:None});}
    let mut missing=Map::new();
    for i in 0..KEYS.len(){if status[i]==Status::Missing{missing.insert(KEYS[i].into(),actions[i].clone());}}
    let block=json!({"bindings":missing});
    let sep=if blocks.is_empty()||trailing {""}else{","};
    let entry=serde_json::to_string_pretty(&block).map_err(|e|e.to_string())?;
    let updated=format!("{}\n{sep}{entry}\n{}",&input[..end],&input[end..]);
    if updated.len()>MAX_BYTES{return Err("Resulting keymap.json too large".into());}
    let (actual,_,_)=parse(&updated)?;
    let mut intended=blocks.clone(); intended.push(block);
    if actual!=Value::Array(intended){return Err("Keymap merge verification failed".into());}
    Ok(Plan{status,updated:Some(updated)})
}
fn path() -> Result<PathBuf> { Ok(publisher::roots()?.1.join("keymap.json")) }
fn inspect(path: &Path) -> Result<(Option<String>,Plan)> {
    let original=match fs::symlink_metadata(path){
        Ok(_)=>Some(publisher::read_limited(path,MAX_BYTES)?),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,
        Err(e)=>return Err(e.to_string()),
    };
    let plan=plan(original.as_deref().unwrap_or("[]\n"))?;
    Ok((original,plan))
}
fn status_json(plan:&Plan)->Value {
    json!({"f9":plan.status[0].name(),"f10":plan.status[1].name(),"can_install":plan.updated.is_some()})
}
pub fn check()->Result<Value>{let (_,plan)=inspect(&path()?)?;Ok(status_json(&plan))}
pub fn diagnostics()->Value{check().unwrap_or_else(|e|json!({"f9":"unknown","f10":"unknown","error":e}))}
// Deliberate installer command only, with the editor closed. Never called by
// an extension, and never accepts an arbitrary path or arbitrary binding.
pub fn install()->Result<Value>{
    let path=path()?;
    let (original,plan)=inspect(&path)?;
    if plan.status.contains(&Status::Conflict){return Err("Conflicting F9/F10 declarations; merge manually, no changes made".into());}
    let Some(updated)=plan.updated else{return Ok(json!({"changed":false,"f9":"present","f10":"present"}));};
    let backup=if let Some(original)=original {
        Some(publisher::replace_with_backup(&path,&original,&updated)?)
    }else{
        fs::create_dir_all(path.parent().ok_or("No config directory")?).map_err(|e|e.to_string())?;
        // Exclusive creation refuses to overwrite a file created since inspection.
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e|e.to_string())?;
        f.write_all(updated.as_bytes()).and_then(|_|f.sync_all()).map_err(|e|format!("New keymap write failed; inspect {}: {e}",path.display()))?;
        None
    };
    Ok(json!({"changed":true,"f9":"present","f10":"present","backup":backup}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn missing_added_and_repeat_idempotent(){
        let src="[// keep\n{\"bindings\":{\"ctrl-s\":\"workspace::Save\",},},] // eof\n";
        let p=plan(src).unwrap();assert_eq!(p.status,[Status::Missing;2]);
        let out=p.updated.unwrap();assert!(out.contains("// keep")&&out.ends_with("// eof\n")&&out.contains("workspace::Save"));
        let p=plan(&out).unwrap();assert_eq!(p.status,[Status::Present;2]);assert!(p.updated.is_none());
    }
    #[test] fn only_missing_added(){
        let src=json!([{"bindings":{(KEYS[0]):expected()[0]}}]).to_string();
        let p=plan(&src).unwrap();assert_eq!(p.status,[Status::Present,Status::Missing]);
        assert_eq!(plan(&p.updated.unwrap()).unwrap().status,[Status::Present;2]);
    }
    #[test] fn conflicts_never_overwritten(){
        for key in ["ctrl-alt-shift-f9","ctrl-shift-alt-f9","ctrl-alt-shift-f9 a"] {
            let p=plan(&json!([{"bindings":{(key):null}}]).to_string()).unwrap();assert_eq!(p.status[0],Status::Conflict);assert!(p.updated.is_none());
        }
        let p=plan(&json!([{"context":"Editor","bindings":{(KEYS[0]):expected()[0]}}]).to_string()).unwrap();assert_eq!(p.status[0],Status::Conflict);
    }
    #[test] fn invalid_and_duplicates_refused(){
        assert!(plan("[{\"bindings\":{},\"bindings\":{}}]").is_err());
        assert!(plan("not JSON").is_err());assert!(plan("[{\"bindings\":[]}]").is_err());
        assert!(plan("\u{feff}[]").unwrap().updated.unwrap().starts_with('\u{feff}'));
    }
}
