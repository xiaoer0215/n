use crate::{codex,tool_config_io as io};
use serde_json::{json, Value};
use toml_edit::{DocumentMut,Item};

fn path(file: &str)->Result<std::path::PathBuf,String>{
    let toml=codex::codex_config_path().map_err(|_|"configuration_unreadable")?;
    match file {"config.toml"=>Ok(toml),"auth.json"=>Ok(toml.with_file_name(file)),_=>Err("invalid_file".into())}
}

// Only key-based auth is editable here; never expose unrelated OAuth sessions.
fn check(file:&str,s:&str)->Result<(),String>{
    if s.len()>1024*1024 {return Err("invalid_file".into());}
    if file=="config.toml" {s.parse::<DocumentMut>().map_err(|_|"invalid_file")?;}
    else {
        let v:Value=serde_json::from_str(s).map_err(|_|"invalid_file")?;
        let obj=v.as_object().ok_or("invalid_file")?;
        if obj.keys().any(|k| k!="OPENAI_API_KEY") {return Err("auth_managed".into());}
        if let Some(k)=obj.get("OPENAI_API_KEY"){if !k.is_string() || k.as_str().unwrap().len()>8192 {return Err("invalid_file".into());}}
    }
    Ok(())
}

#[tauri::command]
pub fn codex_native_editor(file:String, text:Option<String>, revision:Option<String>)->Result<Value,String>{
    let path=path(&file)?;
    let original=io::read(&path).map_err(|_|"configuration_unreadable")?;
    let current=original.as_deref().unwrap_or(if file=="auth.json" {"{}"} else {""});
    let rev=io::revision(&[(path.clone(),original.clone())]);
    if let Some(next)=text {
        if revision.as_deref()!=Some(&rev){return Err("file_changed".into());}
        if file=="auth.json" && auth_managed(current)? {return Err("auth_managed".into());}
        check(&file,&next)?;
        let persisted=if file=="auth.json" {
            let mut next_json:Value=serde_json::from_str(&next).map_err(|_|"invalid_file")?;
            let mut old:Value=serde_json::from_str(current).map_err(|_|"configuration_unreadable")?;
            if next_json["OPENAI_API_KEY"]=="••••••••••••" {
                next_json["OPENAI_API_KEY"]=old["OPENAI_API_KEY"].clone();
            }
            check(&file,&serde_json::to_string(&next_json).map_err(|_|"invalid_file")?)?;
            if let Some(key)=next_json.get("OPENAI_API_KEY") {old["OPENAI_API_KEY"]=key.clone();}
            else if let Some(obj)=old.as_object_mut(){obj.remove("OPENAI_API_KEY");}
            serde_json::to_string_pretty(&old).map_err(|_|"invalid_file")?
        }else{next};
        io::commit(&[io::Change{path:path.clone(),original,next:persisted.clone()}]).map_err(|_|"save_failed")?;
        let shown=if file=="auth.json" {redact_auth(&persisted)?}else{persisted.clone()};
        return Ok(json!({"text":shown,"revision":io::revision(&[(path.clone(),Some(persisted))]),"managed":false,"path":path.display().to_string()}));
    }
    let managed=if file=="auth.json" {auth_managed(current)?}else{false};
    let shown=if file=="auth.json" {redact_auth(current)?}else{current.to_owned()};
    Ok(json!({"text":shown,"revision":rev,"managed":managed,"path":path.display().to_string()}))
}

fn auth_managed(s:&str)->Result<bool,String>{
    if s.len()>1024*1024{return Err("invalid_file".into());}
    let v:Value=serde_json::from_str(s).map_err(|_|"configuration_unreadable")?;
    let obj=v.as_object().ok_or("invalid_file")?;
    // The Codex API-key login writer may include an explicit auth_mode marker.
    let key_mode = obj.get("auth_mode").and_then(Value::as_str) == Some("apikey");
    Ok(obj.keys().any(|k|k!="OPENAI_API_KEY" && !(key_mode && k=="auth_mode")))
}

fn redact_auth(s:&str)->Result<String,String>{
    if s.len()>1024*1024{return Err("invalid_file".into());}
    let v:Value=serde_json::from_str(s).map_err(|_|"configuration_unreadable")?;
    v.as_object().ok_or("invalid_file")?;
    let mut shown=serde_json::Map::new();
    if v["OPENAI_API_KEY"].as_str().is_some_and(|s|!s.is_empty()){shown.insert("OPENAI_API_KEY".into(),json!("••••••••••••"));}
    serde_json::to_string_pretty(&Value::Object(shown)).map_err(|_|"configuration_unreadable".into())
}

const FIELDS:&[(&str,&str)] = &[
    ("subModel","default_subagent_model"),("subEffort","default_subagent_reasoning_effort"),
    ("threads","max_concurrent_threads_per_session"),("effort","model_reasoning_effort"),
    ("context","model_context_window"),("threshold","model_auto_compact_token_limit"),("review","review_model")
];
#[tauri::command]
pub fn codex_edit_fields(text:String, field:Option<String>, value:Option<String>)->Result<Value,String>{
    if text.len()>1024*1024{return Err("invalid_file".into());}
    let mut doc=text.parse::<DocumentMut>().map_err(|_|"invalid_file")?;
    let provider=doc.get("model_provider").and_then(Item::as_str).unwrap_or("custom").to_owned();
    if let Some(f)=field {
        let v=value.as_deref().unwrap_or("").trim();
        if v.len()>512 || v.chars().any(char::is_control){return Err("invalid_file".into());}
        if f=="remote" {
            let item=doc.get_mut("model_providers").and_then(|p|p.get_mut(&provider)).and_then(Item::as_table_like_mut).ok_or("invalid_file")?;
            item.insert("name",toml_edit::value(if v=="true" {"OpenAI"} else {&provider}));
        } else {
            let idx=FIELDS.iter().position(|(id,_)|*id==f).ok_or("invalid_file")?;
            let key=FIELDS[idx].1;
            let entry=if v.is_empty(){None}else if matches!(idx,2|4|5){
                let n=v.parse::<i64>().ok().filter(|n|*n>0).ok_or("invalid_file")?;
                Some(toml_edit::value(n))
            }else{
                Some(toml_edit::value(v))
            };
            if idx<3 && (entry.is_some() || doc.contains_key("agents")) {
                let t=doc.entry("agents").or_insert(Item::Table(toml_edit::Table::new())).as_table_like_mut().ok_or("invalid_file")?;
                if let Some(item)=entry {t.insert(key,item);}else{t.remove(key);}
            }else if idx>=3 {if let Some(item)=entry{doc.insert(key,item);}else{doc.remove(key);}}
        }
    }
    let mut fields=serde_json::Map::new();
    for (idx,(id,key)) in FIELDS.iter().enumerate(){
        let entry=if idx<3 {doc.get("agents").and_then(|t|t.get(key))}else{doc.get(key)};
        let s=entry.and_then(|v|v.as_str().map(str::to_string).or_else(||v.as_integer().map(|n|n.to_string()))).unwrap_or_default();
        fields.insert((*id).into(),json!(s));
    }
    fields.insert("remote".into(),json!(doc.get("model_providers").and_then(|p|p.get(&provider)).and_then(|p|p.get("name")).and_then(Item::as_str)==Some("OpenAI")));
    fields.insert("remoteAvailable".into(),json!(doc.get("model_providers").and_then(|p|p.get(&provider)).and_then(Item::as_table_like).is_some()));
    Ok(json!({"text":doc.to_string(),"fields":fields}))
}

#[test]
fn structured_edits_preserve_native_config(){
    let original="[mcp_servers.example]\ncommand='sample'\n";
    let res=codex_edit_fields(original.into(),Some("threads".into()),Some("4".into())).unwrap();
    let doc=res["text"].as_str().unwrap().parse::<DocumentMut>().unwrap();
    assert_eq!(doc["agents"]["max_concurrent_threads_per_session"].as_integer(),Some(4));
    assert_eq!(doc["mcp_servers"]["example"]["command"].as_str(),Some("sample"));
    assert!(codex_edit_fields(original.into(),Some("threads".into()),Some("0".into())).is_err());
    assert!(codex_edit_fields(original.into(),Some("threads".into()),Some("999999999999999999999".into())).is_err());
    assert!(check("auth.json",r#"{"tokens":{}}"#).is_err());
}

#[test]
fn native_editor_masks_api_keys_and_denies_managed_sessions() {
    assert!(!redact_auth(r#"{"OPENAI_API_KEY":"local-fixture-key"}"#).unwrap().contains("local-fixture-key"));
    let managed=r#"{"tokens":{"access_token":"session-fixture"},"OPENAI_API_KEY":"key-fixture"}"#;
    assert!(auth_managed(managed).unwrap());
    let shown=redact_auth(managed).unwrap();
    assert!(!shown.contains("fixture"));
    assert!(!shown.contains("tokens"));
    assert!(!auth_managed(r#"{"auth_mode":"apikey","OPENAI_API_KEY":"fixture"}"#).unwrap());
    assert!(redact_auth("[]").is_err());
}

#[test]
fn native_editor_context_and_effort_preserve_unrelated_fields() {
    let initial="model='fixture'\n[projects.sample]\ntrust_level='trusted'\n";
    let mut draft=initial.to_owned();
    for (field,value) in [("subEffort","high"),("context","1000000"),("threshold","900000")] {
        draft=codex_edit_fields(draft,Some(field.into()),Some(value.into())).unwrap()["text"].as_str().unwrap().into();
    }
    let doc=draft.parse::<DocumentMut>().unwrap();
    assert_eq!(doc["model_context_window"].as_integer(),Some(1000000));
    assert_eq!(doc["model_auto_compact_token_limit"].as_integer(),Some(900000));
    assert_eq!(doc["agents"]["default_subagent_reasoning_effort"].as_str(),Some("high"));
    assert_eq!(doc["projects"]["sample"]["trust_level"].as_str(),Some("trusted"));
}
