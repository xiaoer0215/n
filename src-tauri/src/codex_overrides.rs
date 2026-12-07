use serde::{Deserialize,Serialize};
use serde_json::{Map,Value};
use toml_edit::{DocumentMut,Item,Table};

#[derive(Clone,Default,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Overrides {
    pub sub_model:Option<String>,pub effort:Option<String>,pub sub_effort:Option<String>,
    pub threads:Option<u32>,pub context:Option<u32>,pub threshold:Option<u32>,pub remote:Option<bool>,
}
const FIELDS:[(&str,bool);6]=[("default_subagent_model",true),("model_reasoning_effort",false),("default_subagent_reasoning_effort",true),("max_concurrent_threads_per_session",true),("model_context_window",false),("model_auto_compact_token_limit",false)];
impl Overrides {
    pub fn validate(&self)->Result<(),String>{
        if self.sub_model.as_ref().is_some_and(|s|s.len()>512||s.is_empty()||s.chars().any(char::is_control)) ||
            [&self.effort,&self.sub_effort].into_iter().flatten().any(|v|!matches!(v.as_str(),"minimal"|"low"|"medium"|"high"|"xhigh"|"none")) ||
            self.threads==Some(0)||self.context==Some(0)||self.threshold==Some(0) {return Err("invalid_options".into());}
        Ok(())
    }
    fn values(&self)->[Value;6]{[serde_json::json!(self.sub_model),serde_json::json!(self.effort),serde_json::json!(self.sub_effort),serde_json::json!(self.threads),serde_json::json!(self.context),serde_json::json!(self.threshold)]}
}

// Keep the previous native value for each overridden field. Manual native edits win
// when releasing an override; secrets and unrelated global sections never enter the sidecar.
pub fn merge(doc:&mut DocumentMut,stored:Option<&str>,opts:&Overrides)->Result<String,String>{
    opts.validate()?;
    let old:Map<String,Value>=serde_json::from_str(stored.unwrap_or("{}")).map_err(|_|"configuration_unreadable")?;
    let mut next=Map::new();
    for ((key,nested),wanted) in FIELDS.into_iter().zip(opts.values()) {
        if !old.contains_key(key) && wanted.is_null(){continue;}
        let table=if nested {
            doc.entry("agents").or_insert(Item::Table(Table::new())).as_table_like_mut().ok_or("configuration_unreadable")?
        } else {doc.as_table_mut() as &mut dyn toml_edit::TableLike};
        let current=match table.get(key) {None=>Value::Null,Some(item)=>if let Some(v)=item.as_str(){Value::from(v)}else if let Some(v)=item.as_integer(){Value::from(v)}else{return Err("configuration_unreadable".into())}};
        let base=match old.get(key){Some(pair) if pair["applied"]==current=>pair.get("base").ok_or("configuration_unreadable")?.clone(),_=>current};
        let target=if wanted.is_null(){base}else{
            next.insert(key.into(),serde_json::json!({"applied":wanted,"base":base}));wanted
        };
        if target.is_null(){table.remove(key);}else if let Some(s)=target.as_str(){table.insert(key,toml_edit::value(s));}else if let Some(i)=target.as_i64(){table.insert(key,toml_edit::value(i));}else{return Err("configuration_unreadable".into());}
    }
    if opts.remote==Some(true){doc["model_providers"]["custom"]["name"]=toml_edit::value("OpenAI");}
    serde_json::to_string(&next).map_err(|_|"save_failed".into())
}
#[test]
fn profile_overrides_restore_only_owned_values(){
    let mut doc="model_reasoning_effort='low'\n[mcp_servers.untouched]\ncommand='demo'".parse().unwrap();
    let opts=Overrides{effort:Some("high".into()),threads:Some(3),..Default::default()};
    let prior=merge(&mut doc,None,&opts).unwrap();
    assert_eq!(doc["model_reasoning_effort"].as_str(),Some("high"));
    doc["agents"]["max_concurrent_threads_per_session"]=toml_edit::value(7);
    merge(&mut doc,Some(&prior),&Overrides::default()).unwrap();
    assert_eq!(doc["model_reasoning_effort"].as_str(),Some("low"));
    assert_eq!(doc["agents"]["max_concurrent_threads_per_session"].as_integer(),Some(7));
    assert_eq!(doc["mcp_servers"]["untouched"]["command"].as_str(),Some("demo"));
}
