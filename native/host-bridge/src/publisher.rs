//! Revisioned debug scenario publication. Rotate verified definitions of the same profile.
use crate::Result;
use serde_json::{Value, json};


const MAX_BYTES: usize = 2 * 1024 * 1024;
// Lathe v1.28.0 settings_file.rs watches configuration files with a
// 100 ms interval. Give the background watcher and inventory consumer
// a bounded grace period, not a guarantee of native reload completion.
const RELOAD_GRACE_MS: u64 = 200;

fn wait_for_reload(changed: bool) -> u64 {
    if changed {
        std::thread::sleep(std::time::Duration::from_millis(RELOAD_GRACE_MS));
        RELOAD_GRACE_MS
    } else {
        0
    }
}

// Mask comments and trailing commas with spaces without changing offsets. Strings
// and escapes are tracked; serde_json checks the remaining JSON syntax.
fn mask_comments(input: &str) -> Result<Vec<u8>> {
    let b = input.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    let mut string = false;
    while i < b.len() {
        if string {
            match b[i] {
                b'\\' => { i += 2; continue; }
                b'"' => string = false,
                _ => {}
            }
        } else if b[i] == b'"' { string = true; }
        else if b[i..].starts_with(b"//") {
            while i < b.len() && !matches!(b[i], b'\r' | b'\n') { out[i] = b' '; i += 1; }
            continue;
        } else if b[i..].starts_with(b"/*") {
            out[i] = b' '; out[i+1] = b' '; i += 2;
            while i+1 < b.len() && !b[i..].starts_with(b"*/") {
                if !matches!(b[i], b'\r' | b'\n') { out[i] = b' '; } i += 1;
            }
            if i+1 >= b.len() { return Err("Unterminated block comment".into()); }
            out[i] = b' '; out[i+1] = b' '; i += 2; continue;
        }
        i += 1;
    }
    Ok(out)
}
pub(crate) fn normalize(input: &str) -> Result<(String, usize, bool)> {
    let mut out=mask_comments(input)?;
    let mut i;
    let mut string;
    let end = out.iter().rposition(|c| !c.is_ascii_whitespace()).ok_or("Empty debug.json")?;
    if out[end] != b']' { return Err("Expected a top-level debug array".into()); }
    let trailing = out[..end].iter().rfind(|c| !c.is_ascii_whitespace()) == Some(&b',');
    // Mask a trailing comma only when outside a string and followed by a close token.
    string = false; i = 0;
    while i < out.len() {
        if string {
            match out[i] { b'\\' => { i += 2; continue; }, b'"' => string = false, _ => {} }
        } else if out[i] == b'"' { string = true; }
        else if out[i] == b',' {
            if let Some(next) = out[i+1..].iter().find(|c| !c.is_ascii_whitespace()) {
                if matches!(*next, b']' | b'}') {
                    // Reject [,] / {,} rather than turning a malformed empty container into a valid one.
                    let prev = out[..i].iter().rfind(|c| !c.is_ascii_whitespace());
                    if matches!(prev.copied(), Some(b'[' | b'{' | b',')) { return Err("Invalid trailing comma".into()); }
                    out[i] = b' ';
                }
            }
        }
        i += 1;
    }
    Ok((String::from_utf8(out).map_err(|e| e.to_string())?, end, trailing))
}

fn append(input: &str, scenario: &Value) -> Result<Option<String>> {
    if input.len() > MAX_BYTES { return Err("debug.json too large".into()); }
    let (clean, end, trailing) = normalize(input)?;
    let old: Vec<Value> = serde_json::from_str(&clean).map_err(|e| format!("Unsupported or invalid debug.json: {e}"))?;
    if old.iter().any(|v| !v.is_object()) { return Err("Expected an array of scenario objects".into()); }
    let label = scenario.get("label").and_then(Value::as_str).ok_or("Missing scenario label")?;
    let matches: Vec<_> = old.iter().filter(|v| v.get("label").and_then(Value::as_str) == Some(label)).collect();
    if !matches.is_empty() {
        if matches.len() == 1 && matches[0] == scenario { return Ok(None); }
        return Err("Scenario label already exists with different content or duplicates; refusing overwrite".into());
    }
    let entry = serde_json::to_string_pretty(scenario).map_err(|e| e.to_string())?;
    let sep = if old.is_empty() || trailing { "" } else { ",\n" };
    let updated = format!("{}\n{sep}{entry}\n{}", &input[..end], &input[end..]);
    if updated.len() > MAX_BYTES { return Err("Resulting debug.json exceeds size limit".into()); }
    let (check, _, _) = normalize(&updated)?;
    let actual: Vec<Value> = serde_json::from_str(&check).map_err(|e| e.to_string())?;
    let mut expected = old; expected.push(scenario.clone());
    if actual != expected { return Err("Post-merge verification failed".into()); }
    Ok(Some(updated))
}

// The request and target are fixed locations. Resolve the real default Lathe
// data directory, not arbitrary paths supplied by the request or CLI.
pub(crate) fn roots() -> Result<(std::path::PathBuf, std::path::PathBuf)> {
    use std::{path::PathBuf, env};
    let path = |name: &str| env::var_os(name).filter(|s| !s.is_empty()).map(PathBuf::from).ok_or_else(|| format!("{name} unavailable"));
    #[cfg(windows)] let (data, config) = (path("LOCALAPPDATA")?.join("Lathe"), path("APPDATA")?.join("Lathe"));
    #[cfg(target_os="linux")] let (data, config) = {
        let home = path("HOME")?;
        let data = if let Ok(p)=path("FLATPAK_XDG_DATA_HOME") { p.join("lathe") } else { path("XDG_DATA_HOME").ok().filter(|p|p.is_absolute()).unwrap_or_else(||home.join(".local/share")).join("lathe-data") };
        let config = path("FLATPAK_XDG_CONFIG_HOME").or_else(|_|path("XDG_CONFIG_HOME")).ok().filter(|p|p.is_absolute()).unwrap_or_else(||home.join(".config")).join("lathe");
        (data,config)
    };
    #[cfg(target_os="macos")] let (data,config) = {let home=path("HOME")?;(home.join("Library/Application Support/Lathe"),home.join(".config/lathe"))};
    if !data.is_absolute() || !config.is_absolute() { return Err("Lathe standard paths are not absolute".into()); }
    Ok((data.join("extensions"),config))
}
pub(crate) fn read_limited(path: &std::path::Path, max: usize) -> Result<String> {
    use std::{fs,io::Read};
    if !fs::symlink_metadata(path).map_err(|e|format!("{}: {e}",path.display()))?.file_type().is_file() { return Err("Expected a regular file, not a symlink".into()); }
    let f=fs::File::open(path).map_err(|e|e.to_string())?;
    let mut s=String::new();f.take(max as u64+1).read_to_string(&mut s).map_err(|e|e.to_string())?;
    if s.len()>max { return Err("File exceeds size limit".into()); }
    Ok(s)
}
fn staged_scenario(text:&str)->Result<Value>{
    let v:Value=serde_json::from_str(text).map_err(|e|e.to_string())?;
    let label=v.get("label").and_then(Value::as_str).ok_or("Missing label")?;
    if !(label.starts_with("LT-") || label.starts_with("[Lathe Tools] ")) || label.chars().count()>128 || label.chars().any(char::is_control) { return Err("Invalid managed scenario identity".into()); }
    if v.get("adapter").and_then(Value::as_str).is_none_or(|a|a.trim().is_empty()) || !matches!(v.get("request").and_then(Value::as_str),Some("launch"|"attach")) { return Err("Invalid adapter or request".into()); }
    Ok(v)
}
// Only standard installation and config paths are accepted; no caller-supplied paths.
pub(crate) fn installed_roots() -> Result<(std::path::PathBuf,std::path::PathBuf)> {
    use std::fs;
    let (root,config)=roots()?;
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let installed=root.join("installed/lathe-run-configurations/native");
    let installed=fs::canonicalize(installed).map_err(|e|format!("Expected standard installation: {e}"))?;
    let exe=fs::canonicalize(exe).map_err(|e|e.to_string())?;
    if exe.parent().and_then(|p|p.parent())!=Some(installed.as_path()) { return Err("Nonstandard Lathe data directory; export and merge manually".into()); }
    Ok((root,config))
}

// A revision label is generated from the exact serialized native scenario
// excluding label. Never classify merely by the LT- prefix. Edited scenarios,
// arbitrary user labels and old probe fixtures are deliberately excluded.
fn managed_identity(v:&Value)->Option<(u64,&str)> {
    if v.get("adapter").and_then(Value::as_str).is_none_or(|a|a.trim().is_empty())||!matches!(v.get("request").and_then(Value::as_str),Some("launch"|"attach")){return None;}
    let label=v.get("label")?.as_str()?;
    let (identity,name)=if let Some(rest)=label.strip_prefix("LT-") {
        rest.split_once(' ')?
    } else {
        let (name,identity)=label.strip_prefix("[Lathe Tools] ")?.rsplit_once(" · ")?;
        (identity,name)
    };
    let (id,hash)=identity.split_once('-')?;
    let n=id.parse::<u64>().ok()?;
    if n==0||n.to_string()!=id||hash.len()!=16||name.is_empty()||label.chars().any(char::is_control) {return None;}
    let mut content=v.clone();content.as_object_mut()?.remove("label");
    let bytes=serde_json::to_vec(&content).ok()?;
    let actual=bytes.iter().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3));
    if format!("{actual:016x}")==hash {Some((n,label))}else{None}
}
fn managed_label(v:&Value)->Option<&str> {
    managed_identity(v).map(|(_,label)|label)
}
fn candidates(input:&str)->Result<Vec<String>> {
    let(clean,_,_)=normalize(input)?;
    let entries:Vec<Value>=serde_json::from_str(&clean).map_err(|e|e.to_string())?;
    let mut seen=std::collections::BTreeSet::new();
    let mut result=Vec::new();
    for e in &entries {
        if let Some(label)=managed_label(e) {
            // Duplicate identities are ambiguous; fail instead of deleting either.
            if !seen.insert(label){return Err("Duplicate generated scenario label; inspect debug.json manually".into());}
            if entries.iter().filter(|v|v.get("label").and_then(Value::as_str)==Some(label)).count()!=1{return Err("Ambiguous generated scenario label".into());}
            result.push(label.to_string());
        }
    }
    Ok(result)
}
// Remove only exact reviewed generated scenario objects and redundant outer
// commas. Preserve bytes of retained objects, outside comments and whitespace.
fn remove_selected(input:&str, labels:&[String])->Result<Option<String>> {
    if labels.is_empty(){return Ok(None);}
    let allowed=candidates(input)?;
    let selected:std::collections::BTreeSet<_>=labels.iter().map(String::as_str).collect();
    if selected.len()!=labels.len()||labels.iter().any(|l|!allowed.contains(l)){return Err("Cleanup selection changed; review again".into());}
    let(clean,_,_)=normalize(input)?;
    let entries:Vec<Value>=serde_json::from_str(&clean).map_err(|e|e.to_string())?;
    if entries.iter().any(|v|!v.is_object()){return Err("Expected scenario objects".into());}
    let masked=mask_comments(input)?;
    let mut ranges=Vec::new();let mut commas=Vec::new();let mut depth=0usize;let mut quoted=false;let mut escaped=false;let mut start=0;
    for (i,&c) in masked.iter().enumerate(){
        if quoted { if escaped{escaped=false;}else if c==b'\\'{escaped=true;}else if c==b'"'{quoted=false;}continue; }
        match c {
            b'"'=>quoted=true,
            b'{'|b'['=>{if depth==1{start=i;}depth+=1;},
            b'}'|b']'=>{depth=depth.checked_sub(1).ok_or("Invalid nesting")?;if depth==1{ranges.push((start,i+1));}},
            b',' if depth==1=>commas.push(i),_=>{},
        }
    }
    if ranges.len()!=entries.len(){return Err("Cannot locate scenario ranges".into());}
    let mut keep=Vec::new();let mut remove=Vec::new();let mut expected=Vec::new();
    for (i,e) in entries.into_iter().enumerate(){if managed_label(&e).is_some_and(|l|selected.contains(l)){remove.push(ranges[i]);}else{keep.push(i);expected.push(e);}}
    // Between two retained entries, keep the first comma following the former.
    let mut keep_commas=std::collections::BTreeSet::new();
    for pair in keep.windows(2){let end=ranges[pair[0]].1;let next=ranges[pair[1]].0;let comma=commas.iter().copied().find(|c|*c>=end&&*c<next).ok_or("Missing separator")?;keep_commas.insert(comma);}
    for comma in commas {if !keep_commas.contains(&comma){remove.push((comma,comma+1));}}
    remove.sort_unstable();let mut out=String::new();let mut prev=0;
    for (a,b) in remove {if a<prev{return Err("Overlapping cleanup ranges".into());}out.push_str(&input[prev..a]);prev=b;}
    out.push_str(&input[prev..]);
    let(clean,_,_)=normalize(&out)?;let actual:Vec<Value>=serde_json::from_str(&clean).map_err(|e|e.to_string())?;
    if actual!=expected{return Err("Cleanup verification failed".into());}
    Ok(Some(out))
}
pub fn cleanup_list()->Result<Value>{
    let(_,config)=installed_roots()?;
    Ok(json!({"labels":candidates(&read_limited(&config.join("debug.json"),MAX_BYTES)?)?}))
}
pub fn cleanup()->Result<Value>{
    let(root,config)=installed_roots()?;
    let request=root.join("work/lathe-run-configurations/debug-cleanup-request.json");
    let labels:Vec<String>=serde_json::from_str(&read_limited(&request,MAX_BYTES)?).map_err(|e|e.to_string())?;
    let path=config.join("debug.json");let original=read_limited(&path,MAX_BYTES)?;
    let Some(updated)=remove_selected(&original,&labels)? else{return Ok(json!({"removed":0}));};
    let backup=replace_with_backup(&path,&original,&updated)?;
    Ok(json!({"removed":labels.len(),"backup":backup}))
}
// A confirmed publication supersedes completed revisions of the same stable
// local profile ID. Never remove by name or prefix alone. Validate collisions
// before planning any removal; commit the final JSONC only once.
fn rotate(input: &str, scenario: &Value) -> Result<(Option<String>, usize)> {
    let (profile_id, label) = managed_identity(scenario).ok_or("Invalid managed scenario revision")?;
    if input.len() > MAX_BYTES { return Err("debug.json too large".into()); }
    let (clean, _, _) = normalize(input)?;
    let entries: Vec<Value> = serde_json::from_str(&clean).map_err(|e| e.to_string())?;
    if entries.iter().any(|v| !v.is_object()) { return Err("Expected an array of scenario objects".into()); }
    let matches: Vec<_> = entries.iter().filter(|v| v.get("label").and_then(Value::as_str) == Some(label)).collect();
    if !matches.is_empty() && (matches.len() != 1 || matches[0] != scenario) {
        return Err("Scenario label already exists with different content or duplicates; refusing overwrite".into());
    }
    let obsolete: Vec<String> = entries.iter().filter_map(|v| {
        let (id, old_label) = managed_identity(v)?;
        (id == profile_id && old_label != label).then(|| old_label.to_string())
    }).collect();
    let removed = obsolete.len();
    let pruned = remove_selected(input, &obsolete)?;
    let updated = append(pruned.as_deref().unwrap_or(input), scenario)?;
    Ok((updated.or(pruned), removed))
}
pub fn publish() -> Result<Value> {
    let (root,config)=installed_roots()?;
    let request=root.join("work/lathe-run-configurations/debug-publish-request.json");
    let scenario=staged_scenario(&read_limited(&request,32768)?)?;
    let label=scenario["label"].as_str().ok_or("Missing label")?;
    // Existing global file only. Native Open Debug Tasks can create it.
    let path=config.join("debug.json");
    let metadata=std::fs::symlink_metadata(&path).map_err(|e|format!("{}: {e}; open global debug.json using native Open Debug Tasks first",path.display()))?;
    if !metadata.file_type().is_file(){return Err("Global debug.json is not a regular file".into());}
    let read=||read_limited(&path,MAX_BYTES);
    let original=read()?;
    let (updated, removed) = rotate(&original, &scenario)?;
    let Some(updated) = updated else {
        return Ok(json!({"path":path,"label":label,"changed":false,"removed":0,"reload_grace_ms":wait_for_reload(false)}));
    };
    let backup=replace_with_backup(&path,&original,&updated)?;
    // Sleep in the short-lived native process only after a successful commit.
    // No input injection here: the subsequent picker operation guards the
    // foreground window again. Unchanged and failed publications never wait.
    let reload_grace_ms = wait_for_reload(true);
    Ok(json!({"path":path,"backup":backup,"label":label,"changed":true,"removed":removed,"reload_grace_ms":reload_grace_ms}))
}
pub(crate) fn replace_with_backup(path:&std::path::Path,original:&str,updated:&str)->Result<std::path::PathBuf>{
    use std::{fs::{self,OpenOptions},io::Write,time::{SystemTime,UNIX_EPOCH}};
    let metadata=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !metadata.file_type().is_file(){return Err("Configuration is not a regular file".into());}
    let read=||read_limited(path,MAX_BYTES);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let suffix = format!("{}.{}", std::process::id(), stamp);
    let name = path.file_name().and_then(|n| n.to_str()).ok_or("Invalid configuration filename")?;
    let backup = path.with_file_name(format!("{name}.lathe-tools-{suffix}.bak"));
    let temp = path.with_file_name(format!("{name}.lathe-tools-{suffix}.tmp"));
    fn write_new(path: &std::path::Path, contents: &str, permissions: fs::Permissions) -> Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
        f.set_permissions(permissions).map_err(|e| e.to_string())?;
        f.write_all(contents.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    }
    write_new(&backup, original, metadata.permissions())?;
    let replace = (|| {
        write_new(&temp, updated, metadata.permissions())?;
        // Optimistic comparison, not a cross-editor transaction. Close debug.json before testing.
        if read()? != original { return Err("Configuration changed during publication; no replacement performed".into()); }
        fs::rename(&temp, &path).map_err(|e| format!("Atomic replacement failed: {e}"))?;
        Ok::<(), String>(())
    })();
    if replace.is_err() { let _ = fs::remove_file(&temp); }
    replace?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reload_grace_only_for_changed_publication() {
        assert_eq!(wait_for_reload(false), 0);
        let start = std::time::Instant::now();
        assert_eq!(wait_for_reload(true), RELOAD_GRACE_MS);
        assert!(start.elapsed() >= std::time::Duration::from_millis(RELOAD_GRACE_MS));
    }
    fn generated()->Value {
        let mut v=json!({"adapter":"Delve","program":"./app","request":"launch"});
        let bytes=serde_json::to_vec(&v).unwrap();let hash=bytes.iter().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3));
        v["label"]=json!(format!("LT-1-{hash:016x} App"));v
    }
    #[test] fn cleanup_only_exact_generated_values(){
        let a=generated();let label=a["label"].as_str().unwrap().to_string();let mut edited=a.clone();edited["label"]=json!(format!("{} edited",label));edited["program"]=json!("other");
        let text=format!("[// keep\n {}, /* keep also */ {}, {{\"label\":\"User\"}},]",a,edited);
        assert_eq!(candidates(&text).unwrap(),vec![label.clone()]);
        let out=remove_selected(&text,&[label]).unwrap().unwrap();assert!(out.contains("// keep")&&out.contains("/* keep also */")&&out.contains("User"));assert!(candidates(&out).unwrap().is_empty());
    }
    #[test] fn cleanup_recognizes_new_and_legacy_revision_labels(){
        let old=generated();let old_label=old["label"].as_str().unwrap().to_string();
        let identity=old_label.strip_prefix("LT-").unwrap().split_once(' ').unwrap().0;
        let new_label=format!("[Lathe Tools] App · {identity}");
        let mut new=old.clone();new["label"]=json!(new_label);
        assert!(staged_scenario(&new.to_string()).is_ok());
        let mut edited=new.clone();edited["program"]=json!("other");
        assert!(managed_label(&edited).is_none());
        let text=format!("[{},{}]",old,new);
        assert_eq!(candidates(&text).unwrap(),vec![old_label,new_label]);
    }
    #[test] fn cleanup_empty_array_and_ambiguous(){
        let a=generated();let label=a["label"].as_str().unwrap().to_string();
        let src=format!("[{}, /* preserve */ ]",a);let out=remove_selected(&src,&[label.clone()]).unwrap().unwrap();assert!(out.contains("/* preserve */"));
        assert!(remove_selected(&format!("[{},{}]",a,a),&[label]).is_err());
    }
    fn revision(id: u64, name: &str, program: &str, legacy: bool) -> Value {
        let mut v = json!({"adapter":"Delve","program":program,"request":"launch"});
        let bytes = serde_json::to_vec(&v).unwrap();
        let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h,b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3));
        v["label"] = json!(if legacy { format!("LT-{id}-{hash:016x} {name}") } else { format!("[Lathe Tools] {name} · {id}-{hash:016x}") });
        v
    }
    #[test]
    fn rotation_preserves_other_profiles_user_entries_and_edited_definitions() {
        let a = revision(1,"Old name","a",true);
        let b = revision(1,"App","b",false);
        let other = revision(2,"App","a",false);
        let mut edited = revision(1,"App","c",false);
        edited["program"] = json!("user edit");
        let user = json!({"label":"LatheProbe-A","program":"manual"});
        let next = revision(1,"New name","d",false);
        let input = format!("[// keep top\n{}, /* keep middle */ {}, {}, {}, {},] // eof\n",a,b,other,edited,user);
        let (output, removed) = rotate(&input,&next).unwrap();
        assert_eq!(removed,2);
        let output = output.unwrap();
        assert!(output.contains("// keep top") && output.contains("/* keep middle */") && output.ends_with("// eof\n"));
        let actual: Vec<Value> = serde_json::from_str(&normalize(&output).unwrap().0).unwrap();
        assert_eq!(actual,vec![other,edited,user,next.clone()]);
        assert_eq!(rotate(&output,&next).unwrap(),(None,0));
    }
    #[test]
    fn rotation_cleans_old_revisions_when_current_already_exists() {
        let old = revision(1,"App","old",true);
        let current = revision(1,"App","new",false);
        let (out, removed) = rotate(&format!("[{},{}]", old,current),&current).unwrap();
        assert_eq!(removed,1);
        let out = out.unwrap();
        let actual: Vec<Value> = serde_json::from_str(&normalize(&out).unwrap().0).unwrap();
        assert_eq!(actual,vec![current]);
    }
    #[test]
    fn rotation_refuses_conflicts_duplicates_and_unverified_target() {
        let old = revision(1,"App","old",true);
        let next = revision(1,"App","new",false);
        let mut conflict = next.clone(); conflict["program"] = json!("manual edit");
        assert!(rotate(&format!("[{},{}]",old,conflict),&next).is_err());
        assert!(rotate(&format!("[{},{}]",old,old),&next).is_err());
        assert!(rotate(&format!("[{},{}]",next,next),&next).is_err());
        assert!(rotate("[]",&conflict).is_err());
        assert!(rotate("[",&next).is_err());
    }
    fn scenario() -> Value { json!({"label": "LT-1-test", "program": "test"}) }
    #[test]
    fn preserves_jsonc_and_existing_values() {
        let src = "[ // keep this\n {\"label\":\"A\",\"program\":\"http://a/*b*/\",}, // trailing\n] // eof\n";
        let result = append(src, &scenario()).unwrap().unwrap();
        assert!(result.starts_with(&src[..src.rfind(']').unwrap()]));
        assert!(result.ends_with("] // eof\n"));
        assert_eq!(append(&result, &scenario()).unwrap(), None);
    }
    #[test]
    fn handles_empty_and_no_trailing_comma() {
        for input in ["[]", "[/* hi */]", "[{\"label\":\"A\"} // tail\n]"] {
            let updated = append(input, &scenario()).unwrap().unwrap();
            assert_eq!(append(&updated, &scenario()).unwrap(), None);
        }
    }
    #[test]
    fn rejects_conflicts_and_malformed() {
        assert!(append(&"[{\"label\":\"LT-1-test\"}]".to_string(), &scenario()).is_err());
        for input in ["[", "[, ]", "[/*", "[3]", "[{},,]", "{}"] { assert!(append(input, &scenario()).is_err(), "{input}"); }
    }
}
