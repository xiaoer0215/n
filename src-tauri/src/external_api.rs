use crate::{auth, tool_probe, tools::ToolConfigPayload};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::Write, path::{Path,PathBuf}, time::Duration};

fn hash(s: &str) -> String { format!("{:x}", Sha256::digest(s.as_bytes())) }
fn scopes() -> Result<PathBuf,String> {
    #[cfg(windows)] let base=crate::remembered_login::scope_directory()?;
    #[cfg(not(windows))] let base=dirs::data_local_dir().ok_or("credential_scope_storage")?.join("AI-Helper");
    Ok(base.join("api-key-scopes-v1"))
}
fn root(s:&str)->&str { let s=s.trim_end_matches('/');s.strip_suffix("/v1").unwrap_or(s) }
fn owner(url:&str)->String { hash(&format!("{}\n{}",auth::BASE_URL,root(url))) }
fn endpoint(input:&str)->Result<String,String>{
    let u=reqwest::Url::parse(input.trim()).map_err(|_|"invalid_url")?;
    if u.scheme()!="https" || !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() || u.host_str().is_none() || input.contains('\\') || u.path().split('/').any(|s|matches!(s,"auth"|"oauth")) {return Err("invalid_url".into());}
    static BRANDS:once_cell::sync::Lazy<Vec<String>>=once_cell::sync::Lazy::new(|| {
        let catalog:Value=serde_json::from_str(include_str!("../../brands/versions.json")).expect("valid brand catalog");
        catalog["versions"].as_array().unwrap().iter().flat_map(|brand|["siteUrl","apiUrl"].into_iter().filter_map(|key|brand[key].as_str()).filter_map(|s|reqwest::Url::parse(s).ok()).filter_map(|u|u.host_str().map(|h|h.trim_start_matches("www.").to_owned()))).collect()
    });
    if u.host_str().is_some_and(|h| BRANDS.iter().any(|brand|brand==h.trim_start_matches("www."))) {return Err("use_builtin_endpoint".into());}
    Ok(u.to_string().trim_end_matches('/').into())
}
fn claim(dir:&Path,key:&str,scope:&str)->Result<(),String>{
    std::fs::create_dir_all(dir).map_err(|_|"credential_scope_storage")?;
    let path=dir.join(hash(key));
    // Atomic create, never reassign a credential to another brand or endpoint.
    let mut f=tempfile::NamedTempFile::new_in(dir).map_err(|_|"credential_scope_storage")?;
    f.write_all(scope.as_bytes()).and_then(|_|f.as_file().sync_all()).map_err(|_|"credential_scope_storage")?;
    match f.persist_noclobber(&path) {
        Ok(_)=>Ok(()),
        Err(e) if e.error.kind()==std::io::ErrorKind::AlreadyExists => if std::fs::read_to_string(path).map_err(|_|"credential_scope_storage")? == scope {Ok(())} else {Err("key_scope_mismatch".into())},
        Err(_)=>Err("credential_scope_storage".into())
    }
}
pub fn remember_site_key(key:&str,site_url:&str)->Result<(),String>{
    let site=reqwest::Url::parse(site_url).map_err(|_|"invalid_site_url")?;
    if site.scheme()!="https" || site.host_str().is_none() || !site.username().is_empty() || site.password().is_some() || site.query().is_some() || site.fragment().is_some() || !matches!(site.path(), ""|"/") {return Err("invalid_site_url".into());}
    claim(&scopes()?,key,&format!("site:{}",site.origin().ascii_serialization()))
}
fn saved_scope(key:&str)->Result<Option<String>,String>{
    match std::fs::read_to_string(scopes()?.join(hash(key))){
        Ok(s)=>Ok(Some(s)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err("credential_scope_storage".into())
    }
}
pub fn builtin_key(key:&str)->Result<(),String>{
    let builtin = format!("site:{}", auth::BASE_URL.trim_end_matches('/'));
    if saved_scope(key)?.is_some_and(|scope| scope != builtin) {Err("key_scope_mismatch".into())} else {Ok(())}
}
pub async fn require_saved(url:&str,key:&str)->Result<(),String>{
    if let Some(scope)=saved_scope(key)? {
        if let Ok(u)=endpoint(url){if scope==owner(&u){return Ok(());}}
    }
    crate::api_endpoints::require_builtin(url,key).await
}
fn fresh_for_target(p:&ToolConfigPayload)->Result<(),String>{
    let reject=|url:&str,key:&str| -> Result<(),String>{
        if !key.trim().is_empty() && p.api_key==key.trim() && root(url)!=root(&p.base_url){return Err("key_scope_mismatch".into());}
        Ok(())
    };
    match p.tool_id.as_str(){
        "codex"=>{let c=crate::codex::get_codex_config().map_err(|_|"configuration_unreadable")?;reject(&c.base_url,&c.api_key)},
        "claude_code"=>{let c=crate::claude::get_claude_config().map_err(|_|"configuration_unreadable")?;reject(&c.base_url,&c.api_key)},
        "acciowork"=>{let c=crate::accio::config::load_accio_config();reject(&c.base_url,&c.api_key)},
        "workbuddy"=>{let c=crate::workbuddy::get_workbuddy_config().map_err(|_|"configuration_unreadable")?; reject(&c.base_url,&c.api_key)?;
            for e in c.configured_models {if let Some(k)=e.api_key{reject(&e.url,&k)?;}
                if e.id==p.model && (!e.extra.is_empty() || e.api.as_deref().is_some_and(|v|v!="openai-responses")){return Err("unsupported_existing_config".into());}}
            Ok(())},
        _=>{let c=crate::tools::get_config(&p.tool_id)?; if c.api_key_present && root(&c.base_url)!=root(&p.base_url){
            let saved=ToolConfigPayload{tool_id:p.tool_id.clone(),base_url:c.base_url.clone(),model:c.model,api_key:String::new(),revision:Some(c.revision),context_window:None};
            let key=crate::tools::probe_key(&saved)?;reject(&c.base_url,&key)?;
        }Ok(())}
    }
}
fn profile_scope(p: &ToolConfigPayload) -> String {
    format!("AI-Helper.api.{}", hash(&format!("{}\0{}\0{}\0{}", auth::BASE_URL, p.tool_id, p.base_url, p.model)))
}

fn legacy_credential(p: &ToolConfigPayload) -> Result<String, String> {
    let (url, model, key) = match p.tool_id.as_str() {
        "codex" => { let c = crate::codex::get_codex_config().map_err(|_| "configuration_unreadable")?; (c.base_url, c.model, c.api_key) }
        "claude_code" => { let c = crate::claude::get_claude_config().map_err(|_| "configuration_unreadable")?; (c.base_url, c.model, c.api_key) }
        "workbuddy" => { let c = crate::workbuddy::get_workbuddy_config().map_err(|_| "configuration_unreadable")?; (c.base_url, c.model, c.api_key) }
        "acciowork" => { let c = crate::accio::config::load_accio_config(); (c.base_url, c.model,c.api_key) }
        _ => {
            let c = crate::tools::get_config(&p.tool_id)?;
            if root(&c.base_url) != root(&p.base_url) { return Err("fresh_key_required".into()); }
            let mut selected = p.clone();
            selected.model = c.model.clone();
            selected.revision = Some(c.revision);
            (c.base_url, c.model, crate::tools::probe_key(&selected).map_err(|_| "fresh_key_required")?)
        }
    };
    if key.is_empty() || model != p.model || root(&url) != root(&p.base_url) || saved_scope(&key)?.as_deref() != Some(owner(&p.base_url).as_str()) {
        return Err("fresh_key_required".into());
    }
    Ok(key)
}

#[tauri::command]
pub fn external_api_selection(tool_id: String) -> Result<Value, String> {
    if !crate::tool_registry::catalog().iter().any(|tool| tool.id == tool_id)
        || crate::tools::profile_only(&tool_id)
    {
        return Err("unsupported_tool".into());
    }
    let (url, model) = match tool_id.as_str() {
        "codex" => { let c = crate::codex::get_codex_config().map_err(|_| "configuration_unreadable")?; (c.base_url,c.model) }
        "claude_code" => { let c = crate::claude::get_claude_config().map_err(|_| "configuration_unreadable")?; (c.base_url,c.model) }
        "workbuddy" => { let c = crate::workbuddy::get_workbuddy_config().map_err(|_| "configuration_unreadable")?; (c.base_url,c.model) }
        "acciowork" => { let c = crate::accio::config::load_accio_config(); (c.base_url,c.model) }
        _ => { let c = crate::tools::get_config(&tool_id)?; (c.base_url,c.model) }
    };
    Ok(json!({"address":root(&url),"model":model}))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviousProfile {
    pub base_url: String,
    pub model: String,
}

static PROFILE_WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[tauri::command]
pub async fn external_api_action(
    action: String, mut payload: ToolConfigPayload, saved_model: Option<String>,
    codex_options: Option<crate::codex_overrides::Overrides>, usage_path: Option<String>,
    mut previous: Option<PreviousProfile>, native_draft: Option<crate::provider_native_draft::DraftEdit>,
    claude_options: Option<crate::provider_claude_editor::ClaudeOptions>,
    claude_edit: Option<crate::provider_claude_editor::ClaudeEdit>,
) -> Result<Value,String> {
    if let Some(options)=&codex_options {if payload.tool_id!="codex"{return Err("unsupported_tool".into());}options.validate()?;}
    if let Some(options)=&claude_options {if payload.tool_id!="claude_code"{return Err("unsupported_tool".into());}options.validate()?;}
    if native_draft.is_some() && (action!="edit" || payload.tool_id!="codex") ||
        claude_edit.is_some() && (action!="edit" || payload.tool_id!="claude_code") {return Err("invalid_options".into());}
    if !matches!(action.as_str(),"usage"|"models"|"test"|"save"|"import"|"edit"|"keep"|"forget"|"key_present"|"reveal_key") || !crate::tool_registry::catalog().iter().any(|t|t.id==payload.tool_id) || crate::tools::profile_only(&payload.tool_id){return Err("unsupported_tool".into());}
    if let Some(origin) = previous.as_mut() {
        if action != "edit" || origin.model.len()>512 || origin.model.chars().any(char::is_control) {return Err("invalid_options".into());}
        origin.base_url = endpoint(&origin.base_url)?;
    }
    payload.base_url=endpoint(&payload.base_url)?;
    let scope = profile_scope(&payload);
    if action == "key_present" {
        let stored = crate::remembered_login::store::load(&scope)?;
        let revealable = if let Some(bytes) = &stored {
            let raw = std::str::from_utf8(bytes).map_err(|_| "credential_store_unavailable")?;
            scoped_key(Some(bytes), &owner(&payload.base_url), saved_scope(raw)?.as_deref()).is_ok()
        } else { false };
        let reusable = if stored.is_some() { revealable } else {
            match legacy_credential(&payload) {
                Ok(_) => true,
                Err(e) if e == "fresh_key_required" => false,
                Err(e) => return Err(e),
            }
        };
        return Ok(json!({"reusable": reusable, "revealable": revealable}));
    }
    if action == "reveal_key" {
        let bytes=crate::remembered_login::store::load(&scope)?.ok_or("fresh_key_required")?;
        let expected=owner(&payload.base_url);
        let raw=std::str::from_utf8(&bytes).map_err(|_|"credential_store_unavailable")?;
        let key=scoped_key(Some(&bytes),&expected,saved_scope(raw)?.as_deref())?;
        if auth::is_current_session_secret(&key).await {return Err("key_scope_mismatch".into());}
        return Ok(Value::String(key));
    }
    if action == "forget" {
        let _lock = PROFILE_WRITER.lock().map_err(|_|"save_failed")?;
        crate::remembered_login::store::save(&scope, None)?;
        return Ok(Value::Null);
    }
    let mut source = payload.clone();
    if let Some(model) = saved_model.as_deref() { source.model = model.into(); }
    if action=="edit" {
        if let Some(origin) = previous.as_ref() {
            if root(&origin.base_url) != root(&payload.base_url) && payload.api_key.trim().is_empty() {
                return Err("fresh_key_required".into());
            }
            source.base_url=origin.base_url.clone();
            source.model=origin.model.clone();
        }
    }
    let mut migrated = false;
    if payload.api_key.is_empty() && (matches!(action.as_str(), "test" | "save" | "usage") || saved_model.is_some() || (action=="edit" && previous.is_some())) {
        payload.api_key = match crate::remembered_login::store::load(&profile_scope(&source))? {
            Some(bytes) => std::str::from_utf8(&bytes).map_err(|_| "credential_store_unavailable")?.into(),
            None => { migrated = true; legacy_credential(&source)? }
        };
    }
    let key=payload.api_key.trim();
    if key.is_empty() || key.len()>8192 || key.bytes().any(|b|!(33..=126).contains(&b)) || key.contains(';') || auth::is_current_session_secret(key).await{return Err("fresh_key_required".into());}
    if payload.model.len()>512 || payload.model.chars().any(char::is_control){return Err("invalid_model".into());}
    payload.api_key=key.into();
    // A model-list read with a previously bound key doesn't need the native config file.
    if !matches!(action.as_str(),"models"|"usage") || saved_scope(&payload.api_key)?.as_deref() != Some(owner(&payload.base_url).as_str()) {
        fresh_for_target(&payload)?;
    }
    claim(&scopes()?,&payload.api_key,&owner(&payload.base_url))?;
    if action=="models"{return models(&payload).await;}
    if action=="usage"{return usage(&payload,usage_path.as_deref().unwrap_or("/api/usage/token/")).await;}
    if payload.model.trim().is_empty(){return Err("model_required".into());}
    if action=="test" {
        if migrated {crate::remembered_login::store::save(&scope, Some(payload.api_key.as_bytes()))?;}
        return serde_json::to_value(tool_probe::execute(&payload,&payload.api_key).await?).map_err(|_|"probe_failed".into());
    }
    tokio::task::spawn_blocking(move || {
        let _lock = PROFILE_WRITER.lock().map_err(|_|"save_failed")?;
        let active = match action.as_str() {
            "edit" => match previous.as_ref() {
                Some(old) => {
                    let live = external_api_selection(payload.tool_id.clone())?;
                    profile_is_live(old, &live)
                }
                None => false,
            },
            "keep" => false,
            _ => true,
        };
        let response = json!({"active":active,"baseUrl":payload.base_url,"model":payload.model,"codexOptions":codex_options});
        let globals = native_draft.as_ref().map(|draft| draft.prepare_globals()).transpose()?.flatten();
        let old_scope = previous.as_ref().map(|_| profile_scope(&source)).filter(|old| old != &scope);
        let persist_key = action!="save" || migrated;
        let deploy = || -> Result<(), String> {
            if payload.tool_id=="claude_code" {
                if active {return crate::provider_claude_editor::activate(&payload.base_url,&payload.api_key,&payload.model,claude_options.as_ref(),claude_edit.as_ref());}
                return crate::provider_claude_editor::save_globals(claude_edit.as_ref());
            }
            if !active {
                if let Some(change) = globals {crate::tool_config_io::commit(&[change]).map_err(|_|"file_changed")?;}
                return Ok(());
            }
            if payload.tool_id=="codex" {
                return crate::codex::set_codex_with_globals(root(&payload.base_url).into(),payload.api_key.clone(),Some(payload.model.clone()),codex_options.unwrap_or_default(),globals).map_err(|error| match error {
                    crate::error::AppError::Other(kind) if matches!(kind.as_str(),"auth_managed"|"file_changed") => kind,
                    _ => "save_failed".to_owned()
                });
            }
            save(payload.clone())
        };
        if persist_key {
            edit_credential(&scope, old_scope.as_deref(), payload.api_key.as_bytes(), deploy)?;
        } else {deploy()?;}
        Ok(if action=="edit" {response} else {Value::Null})
    }).await.map_err(|_|"save_failed".to_owned())?
}

fn profile_is_live(old: &PreviousProfile, live: &Value) -> bool {
    live["address"].as_str().is_some_and(|address| !address.is_empty() && root(address)==root(&old.base_url))
        && live["model"].as_str()==Some(&old.model)
}

fn edit_credential(scope:&str, old_scope:Option<&str>, key:&[u8], deploy:impl FnOnce()->Result<(),String>)->Result<(),String>{
    use crate::remembered_login::store;
    let existing=store::load(scope)?;
    if old_scope.is_some() && existing.is_some() {return Err("provider_conflict".into());}
    let original=old_scope.map(store::load).transpose()?.flatten();
    commit_key_edit(scope, old_scope, key, existing.as_deref().map(Vec::as_slice), original.as_deref().map(Vec::as_slice), store::save, deploy)
}

fn commit_key_edit(scope: &str, old_scope: Option<&str>, key: &[u8], existing: Option<&[u8]>,
                   original: Option<&[u8]>, mut save: impl FnMut(&str, Option<&[u8]>) -> Result<(), String>,
                   deploy: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    save(scope,Some(key))?;
    if let Some(old)=old_scope {
        if let Err(e)=save(old,None) {
            save(scope,existing)?;
            return Err(e);
        }
    }
    if let Err(e)=deploy() {
        if let Some(old)=old_scope {save(old,original)?;}
        save(scope,existing)?;
        return Err(e);
    }
    Ok(())
}

fn scoped_key(bytes:Option<&[u8]>, expected_owner:&str, stored_owner:Option<&str>)->Result<String,String>{
    let bytes=bytes.ok_or("fresh_key_required")?;
    let key=std::str::from_utf8(bytes).map_err(|_|"credential_store_unavailable")?.trim();
    if key.is_empty() || key.len()>8192 || key.bytes().any(|b|!(33..=126).contains(&b)) || key.contains(';') {return Err("credential_store_unavailable".into());}
    if stored_owner!=Some(expected_owner){return Err("key_scope_mismatch".into());}
    Ok(key.to_owned())
}

pub async fn import_external_api(payload: ToolConfigPayload) -> Result<(), String> {
    external_api_action("import".into(), payload, None,None,None,None,None,None,None).await.map(|_| ())
}
fn quota(raw:&[u8])->Result<Value,String>{
    let body:Value=serde_json::from_slice(raw).map_err(|_|"usage_unavailable")?;
    let d=&body["data"];
    let used=d["total_used"].as_i64().ok_or("usage_unavailable")?;
    let remaining=d["total_available"].as_i64().ok_or("usage_unavailable")?;
    let unlimited=d["unlimited_quota"].as_bool().ok_or("usage_unavailable")?;
    if body["code"]!=true {return Err("usage_unavailable".into());}
    Ok(json!({"used":used,"remaining":remaining,"unlimited":unlimited}))
}
async fn usage(p:&ToolConfigPayload,path:&str)->Result<Value,String>{
    if path.len()>512 || !path.starts_with('/') || path.contains("//") || !path.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'/'|b'-'|b'_')) {return Err("invalid_url".into());}
    let client=reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(12)).build().map_err(|_|"client_error")?;
    let mut res=client.get(format!("{}{path}",root(&p.base_url))).bearer_auth(&p.api_key).send().await.map_err(|_|"network")?;
    if !res.status().is_success(){return Err(format!("HTTP {}",res.status().as_u16()));}
    let mut data=Vec::new();
    while let Some(chunk)=res.chunk().await.map_err(|_|"network")? {
        if data.len()+chunk.len()>131072 {return Err("usage_unavailable".into());}
        data.extend_from_slice(&chunk);
    }
    quota(&data)
}
async fn models(p:&ToolConfigPayload)->Result<Value,String>{
    let client=reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(15)).build().map_err(|_|"client_error")?;
    let base=root(&p.base_url);
    let gemini=p.tool_id=="gemini_cli";
    let claude=matches!(p.tool_id.as_str(),"claude_code"|"claude_desktop");
    let url=if gemini {format!("{}/v1beta/models",base.trim_end_matches("/v1beta"))} else {format!("{base}/v1/models")};
    let get=||client.get(&url).header("accept","application/json");
    let request=if gemini {get().header("x-goog-api-key",&p.api_key)}else if claude {get().header("x-api-key",&p.api_key).header("anthropic-version","2023-06-01")}else{get().bearer_auth(&p.api_key)};
    let network=|e:reqwest::Error|if e.is_timeout(){"timeout"}else{"network"};
    let mut res=request.send().await.map_err(network)?;
    if claude && matches!(res.status().as_u16(),401|403|405) {
        res=get().bearer_auth(&p.api_key).send().await.map_err(network)?;
    }
    if !res.status().is_success(){return Err(format!("probe:models:{}:http",res.status().as_u16()));}
    let mut bytes=vec![];
    while let Some(chunk)=res.chunk().await.map_err(network)?{if bytes.len()+chunk.len()>1_048_576{return Err("response_too_large".into());} bytes.extend_from_slice(&chunk);}
    let body:Value=serde_json::from_slice(&bytes).map_err(|_|"response")?;
    let rows=body[if gemini{"models"}else{"data"}].as_array().ok_or("response")?;
    let mut ids:Vec<_>=rows.iter().filter_map(|v|v[if gemini{"name"}else{"id"}].as_str()).map(|s|s.strip_prefix("models/").unwrap_or(s)).filter(|s|!s.is_empty() && s.len()<=512 && !s.chars().any(char::is_control) && !s.contains(p.api_key.as_str())).take(2000).collect();
    ids.sort();ids.dedup();Ok(json!(ids))
}
fn save(p:ToolConfigPayload)->Result<(),String>{
    match p.tool_id.as_str(){
        "codex"=>crate::codex::set_codex_config(root(&p.base_url).to_owned(),p.api_key,Some(p.model)).map_err(|_|"save_failed".into()),
        "claude_code"=>crate::claude::set_claude_api_key_config(p.base_url,p.api_key,Some(p.model)).map_err(|_|"save_failed".into()),
        "acciowork"=>{let mut c=crate::accio::config::load_accio_config();c.base_url=p.base_url;c.api_key=p.api_key;c.model=p.model;c.cached_models.clear();c.fallback_official=false;c.prevent_official_leak=true;crate::accio::save_accio_config(&c).map_err(|_|"save_failed".into())},
        "workbuddy"=>crate::workbuddy::set_workbuddy_config(crate::workbuddy::WorkbuddySavePayload{url:p.base_url,api_key:p.api_key,model:p.model,supports_tool_call:true,supports_images:false,supports_reasoning:false,only_reasoning:false,can_disable_thinking:false,use_custom_protocol:false,default_effort:None,supported_efforts:vec![],max_input_tokens:None,max_output_tokens:None}).map_err(|_|"save_failed".into()),
        _=>crate::tools::save_external_config(p)
    }
}

pub(crate) fn import_builtin(mut p: ToolConfigPayload) -> Result<(), String> {
    p.base_url = root(&p.base_url).to_owned();
    save(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inactive_card_save_only_matches_original_endpoint_and_model() {
        let row=PreviousProfile{base_url:"https://a.example.test/v1".into(),model:"a".into()};
        assert!(profile_is_live(&row,&json!({"address":"https://a.example.test/","model":"a"})));
        for live in [json!({"address":"https://b.example.test","model":"a"}),json!({"address":"https://a.example.test","model":"b"}),json!({"address":"","model":"a"})] {
            assert!(!profile_is_live(&row,&live));
        }
    }
    #[test]
    fn failed_deployment_restores_saved_key_across_renames_and_updates() {
        use std::collections::BTreeMap;
        for moved in [false, true] {
            let old = if moved {"old-card"} else {"target-card"};
            let mut keys=BTreeMap::from([(old.to_owned(), b"fixture-a".to_vec())]);
            let before=keys.clone();
            let mut write=|scope:&str, value:Option<&[u8]>| {
                if let Some(v)=value {keys.insert(scope.to_owned(),v.to_vec());} else {keys.remove(scope);}
                Ok(())
            };
            let result=commit_key_edit("target-card",moved.then_some(old),b"fixture-b",
                (!moved).then_some(b"fixture-a".as_slice()),moved.then_some(b"fixture-a".as_slice()), &mut write,
                || Err("file_changed".into()));
            assert_eq!(result, Err("file_changed".into()));
            assert_eq!(keys,before);
        }
    }
    #[tokio::test]
    async fn model_list_uses_expected_headers_and_preserves_http_failure() {
        use std::{io::{BufRead,BufReader},net::TcpListener};
        for statuses in [vec![200],vec![401,200],vec![401,401]] {
            let listener=TcpListener::bind("127.0.0.1:0").unwrap();
            let addr=listener.local_addr().unwrap();
            let success=statuses.last()==Some(&200);
            let fixture=std::thread::spawn(move || {
                for (i,status) in statuses.into_iter().enumerate() {
                    let(mut conn,_)=listener.accept().unwrap();
                    let lines:Vec<_>=BufReader::new(&conn).lines().map(Result::unwrap).take_while(|s|!s.is_empty()).map(|s|s.to_ascii_lowercase()).collect();
                    assert_eq!(lines[0],"get /v1/models http/1.1");
                    assert_eq!(lines.iter().any(|s|s=="x-api-key: fixture-key"),i==0);
                    assert_eq!(lines.iter().any(|s|s=="authorization: bearer fixture-key"),i!=0);
                    let body=if status==200 {r#"{"data":[{"id":"model-b"},{"id":"model-a"},{"id":"model-a"}]}"#}else{"{}"};
                    write!(conn,"HTTP/1.1 {status} Fixture\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
                }
            });
            let p=ToolConfigPayload{tool_id:"claude_code".into(),base_url:format!("http://{addr}/v1"),model:"".into(),api_key:"fixture-key".into(),revision:None,context_window:None};
            let result=models(&p).await;
            if success {assert_eq!(result.unwrap(),json!(["model-a","model-b"]));} else {assert_eq!(result.unwrap_err(),"probe:models:401:http");}
            fixture.join().unwrap();
        }
    }
    #[test]
    fn scope_claims_reject_endpoint_brand_and_site_credentials_without_storing_raw_key() {
        let base=Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tool-fixtures");
        std::fs::create_dir_all(&base).unwrap();
        let dir=tempfile::tempdir_in(base).unwrap();
        let a=owner("https://a.example.test/prefix");
        assert_eq!(a,owner("https://a.example.test/prefix/v1/"));
        let b=owner("https://b.example.test/prefix");
        claim(dir.path(),"fixture-model-key",&a).unwrap();
        claim(dir.path(),"fixture-model-key",&a).unwrap();
        for scope in [&b[..],"site:other"]{assert!(claim(dir.path(),"fixture-model-key",scope).is_err());}
        claim(dir.path(),"fixture-account-key","site:first").unwrap();
        assert!(claim(dir.path(),"fixture-account-key",&a).is_err());
        for e in std::fs::read_dir(dir.path()).unwrap().flatten(){ assert!(!e.file_name().to_string_lossy().contains("fixture")); assert!(!std::fs::read_to_string(e.path()).unwrap().contains("fixture")); }
    }
    #[test]
    fn custom_base_requires_https_and_never_accepts_account_site_or_inline_secrets(){
        for url in ["http://api.example.test","https://k@api.example.test","https://api.example.test/?key=k","https://api.example.test/#k","https://api.example.test/oauth",auth::BASE_URL] { assert!(endpoint(url).is_err(),"{url}"); }
        assert_eq!(endpoint(" https://api.example.test/path/ ").unwrap(),"https://api.example.test/path");
    }
    #[test]
    fn token_usage_parses_new_api_code_and_quota_units(){
        let data=br#"{"code":true,"message":"ok","data":{"total_used":23,"total_available":77,"unlimited_quota":false}}"#;
        assert_eq!(quota(data).unwrap(),json!({"used":23,"remaining":77,"unlimited":false}));
        let unlimited=br#"{"code":true,"data":{"total_used":23,"total_available":0,"unlimited_quota":true}}"#;
        assert_eq!(quota(unlimited).unwrap()["unlimited"],true);
        assert!(quota(br#"{"success":true,"data":{}}"#).is_err());
    }
    #[test]
    fn reveal_requires_a_saved_key_bound_to_the_same_endpoint(){
        let scope="fixture-endpoint-scope";
        assert_eq!(scoped_key(Some(b"fixture-key"),scope,Some(scope)).unwrap(),"fixture-key");
        assert!(scoped_key(Some(b"fixture-key"),scope,Some("other-endpoint")).is_err());
        assert!(scoped_key(None,scope,Some(scope)).is_err());
        assert!(scoped_key(Some(b"\xff"),scope,Some(scope)).is_err());
    }
}
