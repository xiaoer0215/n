use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, BTreeSet}, path::Path, sync::Mutex};
use crate::tool_config_io::{self, Change};

static CLAUDE_WRITE: Mutex<()> = Mutex::new(());
const LIMIT: usize = 1024 * 1024;
const ROLES: [&str; 5] = ["SONNET", "OPUS", "FABLE", "HAIKU", "SUBAGENT"];
const API_KEY: &str = "ANTHROPIC_API_KEY";
const TOKEN: &str = "ANTHROPIC_AUTH_TOKEN";

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClaudeOptions {
    #[serde(default = "default_auth")]
    pub auth_field: String,
    #[serde(default)]
    pub mappings: BTreeMap<String, String>,
}
fn default_auth() -> String { API_KEY.into() }
fn allowed_mapping(key: &str) -> bool {
    key == "CLAUDE_CODE_SUBAGENT_MODEL" || ROLES[..4].iter().any(|r| key == format!("ANTHROPIC_DEFAULT_{r}_MODEL") || key == format!("ANTHROPIC_DEFAULT_{r}_MODEL_NAME"))
}
impl ClaudeOptions {
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.auth_field.as_str(), API_KEY|TOKEN) || self.mappings.iter().any(|(key,value)| !allowed_mapping(key) || value.len()>512 || value.chars().any(char::is_control)) {
            return Err("invalid_file".into())
        }
        Ok(())
    }
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClaudeEdit { pub base:Value, pub edited:Value }

fn route_env(k: &str) -> bool {
    k.starts_with("ANTHROPIC_") || k.starts_with("AWS_") || k.starts_with("VERTEX_REGION_") ||
    matches!(k,"CLAUDE_CODE_SUBAGENT_MODEL"|"CLAUDE_CODE_OAUTH_TOKEN"|"CLAUDE_CODE_OAUTH_REFRESH_TOKEN"|"CLAUDE_CODE_OAUTH_SCOPES"|"CLAUDE_CODE_API_KEY_HELPER_TTL_MS"|"CLAUDE_CODE_USE_BEDROCK"|"CLAUDE_CODE_USE_VERTEX"|"CLAUDE_CODE_USE_FOUNDRY"|"CLAUDE_CODE_USE_GATEWAY"|"CLAUDE_CODE_USE_MANTLE"|"CLAUDE_CODE_USE_ANTHROPIC_AWS"|"CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD") ||
    (k.starts_with("CLAUDE_CODE_SKIP_") && k.ends_with("_AUTH"))
}
fn split(value:&Value) -> Result<(Value,ClaudeOptions),String> {
    let mut global=value.as_object().cloned().ok_or("invalid_file")?;
    global.remove("model");
    global.remove("apiKeyHelper");
    let mut opts=ClaudeOptions { auth_field:default_auth(), mappings:BTreeMap::new() };
    if let Some(env)=global.get_mut("env") {
        let env=env.as_object_mut().ok_or("invalid_file")?;
        if env.contains_key(TOKEN) {opts.auth_field=TOKEN.into();}
        for (k,v) in env.iter() {
            if allowed_mapping(k) {
                if let Some(s)=v.as_str() {opts.mappings.insert(k.clone(),s.into());}
            }
        }
        env.retain(|k,_|!route_env(k));
        if env.is_empty() {global.remove("env");}
    }
    Ok((Value::Object(global),opts))
}
fn parse_file(original: Option<&str>) -> Result<Value,String>{
    match original {
        Some(content) if content.len()<=LIMIT => serde_json::from_str(content).map_err(|_|"invalid_file".into()),
        Some(_) => Err("invalid_file".into()),
        None => Ok(json!({})),
    }
}
fn read(path:&Path) -> Result<Value,String>{
    parse_file(tool_config_io::read(path).map_err(|_|"load_failed")?.as_deref())
}
fn path() -> Result<std::path::PathBuf,String>{
    crate::claude::claude_config_path().map_err(|_|"load_failed".into())
}
#[tauri::command]
pub fn claude_provider_snapshot(active:bool) -> Result<Value,String> {
    let (base,options)=split(&read(&path()?)?)?;
    Ok(json!({"base":base,"options":if active {Some(options)} else {None}}))
}
fn merge(base:Option<&Value>,edited:Option<&Value>,live:Option<&Value>)->Result<Option<Value>,String>{
    if base==edited || edited==live {return Ok(live.cloned());}
    if base==live {return Ok(edited.cloned());}
    if let (Some(new),Some(current))=(edited.and_then(Value::as_object),live.and_then(Value::as_object)){
        if base.is_none() || base.is_some_and(Value::is_object){
            let old=base.and_then(Value::as_object);
            let mut out=current.clone();
            let keys:BTreeSet<_>=new.keys().chain(old.into_iter().flat_map(|map|map.keys())).collect();
            for k in keys{
                match merge(old.and_then(|m|m.get(k)),new.get(k),current.get(k))? {
                    Some(v)=>{out.insert(k.to_string(),v);}
                    None=>{out.remove(k);}
                }
            }
            return Ok(Some(Value::Object(out)))
        }
    }
    Err("file_changed".into())
}
fn install(mut doc:Value,url:&str,key:&str,model:&str,options:&ClaudeOptions)->Result<Value,String>{
    options.validate()?;
    doc["model"]=model.into();
    if doc.get("env").is_none(){doc["env"]=json!({});}
    let env=doc["env"].as_object_mut().ok_or("invalid_file")?;
    env.insert("ANTHROPIC_BASE_URL".into(),url.into());
    env.insert(options.auth_field.clone(),key.into());
    env.insert("ANTHROPIC_MODEL".into(),model.into());
    for (k,v) in &options.mappings { if !v.is_empty() {env.insert(k.clone(),v.clone().into());} }
    Ok(doc)
}
fn save_at(path:&Path,edit:Option<&ClaudeEdit>,activation:Option<(&str,&str,&str,&ClaudeOptions)>)->Result<(),String>{
    let _guard=CLAUDE_WRITE.lock().map_err(|_|"save_failed")?;
    let original=tool_config_io::read(path).map_err(|_|"load_failed")?;
    let live=parse_file(original.as_deref())?;
    let (globals,_)=split(&live)?;
    let mut result=if let Some(e)=edit {
        for v in [&e.base,&e.edited] {
            if v.to_string().len()>LIMIT || split(v)?.0 != *v {return Err("invalid_file".into());}
        }
        merge(Some(&e.base),Some(&e.edited),Some(&globals))?.ok_or("invalid_file")?
    }else{globals};
    if let Some((url,key,model,options))=activation{
        result=install(result,url,key,model,options)?;
    }else{
        for k in ["model","apiKeyHelper"] { if let Some(value)=live.get(k){ result[k]=value.clone();} }
        if let Some(env)=live.get("env").and_then(Value::as_object) {
            let route:Map<_,_>=env.iter().filter(|(k,_)|route_env(k)).map(|(k,v)|(k.clone(),v.clone())).collect();
            if !route.is_empty() {
                if result.get("env").is_none(){result["env"]=json!({});}
                result["env"].as_object_mut().ok_or("invalid_file")?.extend(route);
            }
        }
    }
    if live==result{return Ok(());}
    let next=serde_json::to_string_pretty(&result).map_err(|_|"save_failed")?+"\n";
    if next.len()>LIMIT{return Err("invalid_file".into());}
    let change=Change{path:path.to_owned(),original:original.clone(),next};
    tool_config_io::commit(&[change]).map_err(|_|{
        if tool_config_io::read(path).ok().is_some_and(|now|now!=original){
            "file_changed".into()
        }else{"save_failed".into()}
    })
}
pub fn save_globals(edit:Option<&ClaudeEdit>)->Result<(),String>{
    if let Some(e)=edit {if e.base!=e.edited {save_at(&path()?,Some(e),None)?;}}
    Ok(())
}
pub fn activate(url:&str,key:&str,model:&str,options:Option<&ClaudeOptions>,edit:Option<&ClaudeEdit>)->Result<(),String>{
    let defaults=ClaudeOptions{auth_field:default_auth(),mappings:BTreeMap::new()};
    save_at(&path()?,edit,Some((url,key,model,options.unwrap_or(&defaults))))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn standby_global_edit_preserves_active_route_and_switch_updates_mapping() {
        let d=tempfile::tempdir().unwrap();
        let p=d.path().join("settings.json");
        let live=json!({"model":"active","env":{"ANTHROPIC_AUTH_TOKEN":"test-a","ANTHROPIC_DEFAULT_OPUS_MODEL":"opus-a","TEAM":"x"},"language":"en"});
        fs::write(&p,serde_json::to_vec(&live).unwrap()).unwrap();
        let base=split(&live).unwrap().0;
        let change=ClaudeEdit {base:base.clone(),edited:json!({"language":"fr","env":{"TEAM":"x"}})};
        let mut external=live.clone(); external["other"]=true.into();
        fs::write(&p,serde_json::to_vec(&external).unwrap()).unwrap();
        save_at(&p,Some(&change),None).unwrap();
        let keep=read(&p).unwrap();
        assert_eq!(keep["env"]["ANTHROPIC_AUTH_TOKEN"],"test-a");assert_eq!(keep["language"],"fr");assert_eq!(keep["other"],true);
        let opts=ClaudeOptions{auth_field:default_auth(),mappings:BTreeMap::from([("ANTHROPIC_DEFAULT_SONNET_MODEL".into(),"sonnet-b[1m]".into())])};
        save_at(&p,None,Some(("https://b.invalid","test-b","b",&opts))).unwrap();
        let b=read(&p).unwrap();
        assert_eq!(b["env"]["ANTHROPIC_API_KEY"],"test-b"); assert!(b["env"].get(TOKEN).is_none());assert!(b["env"].get("ANTHROPIC_DEFAULT_OPUS_MODEL").is_none());
        assert_eq!(b["env"]["ANTHROPIC_DEFAULT_SONNET_MODEL"],"sonnet-b[1m]");assert_eq!(b["env"]["TEAM"],"x");assert_eq!(b["other"],true);
        let conflict=ClaudeEdit{base,edited:json!({"language":"es","env":{"TEAM":"x"}})};
        assert_eq!(save_at(&p,Some(&conflict),None).unwrap_err(),"file_changed");
        assert_eq!(b,read(&p).unwrap());
    }
}
