use serde_json::{json, Value};
use crate::tools::{merge_object, ToolConfigPayload};

const ROW: &str = "llm-pi-ai-ai-helper";
const KEY: &str = "AI_HELPER_DSH_API_KEY";

fn yaml(content: &str, empty: Value) -> Result<Value, String> {
    if content.trim().is_empty() { return Ok(empty); }
    serde_yaml_ng::from_str(content).map_err(|_| "DeepSeek 配置不是有效的普通 YAML，未覆盖文件".into())
}

fn provider(rows: &[Value]) -> Option<&Value> {
    rows.iter().filter_map(|r| r.get("insert").and_then(Value::as_array)).flatten().find(|r| r["id"] == ROW)
}

pub fn patch(content: &str, credentials: &str, payload: &ToolConfigPayload) -> Result<(String, String), String> {
    let mut patch = yaml(content, json!([]))?;
    let rows = patch.as_array_mut().ok_or("DeepSeek patch 必须是数组")?;
    let mut entry = provider(rows).cloned().unwrap_or_else(|| json!({"id":ROW,"name":"@deepseek-ai/dsh-llm-pi-ai/provider","config":{}}));
    merge_object(&mut entry, json!({"config":{"provider":"ai-helper","displayName":"AI-Helper","apiKeyEnv":KEY,"api":"openai-completions","baseURL":payload.base_url}}))?;
    let models = entry["config"].as_object_mut().ok_or("DeepSeek provider 类型无效")?.entry("models").or_insert_with(|| json!([])).as_array_mut().ok_or("DeepSeek models 必须是数组")?;
    if !models.iter().any(|m| m["id"].as_str() == Some(&payload.model)) { models.push(json!({"id":payload.model})); }
    let mut replaced = false;
    for row in rows.iter_mut() {
        if let Some(inserts) = row.get_mut("insert").and_then(Value::as_array_mut) {
            if let Some(existing) = inserts.iter_mut().find(|r| r["id"] == ROW) { *existing = entry.clone(); replaced = true; }
        }
    }
    if !replaced { rows.push(json!({"insert":[entry]})); }
    let default = json!({"id":"agent-default-model","config":{"provider":"ai-helper","model":payload.model}});
    if let Some(row) = rows.iter_mut().find(|r| r["id"] == "agent-default-model") { merge_object(row, default)?; }
    else { rows.push(default); }
    let mut secrets = yaml(credentials, json!({}))?;
    let refs = secrets.as_object_mut().ok_or("DeepSeek credentials 必须是对象")?.entry("refs").or_insert_with(|| json!({})).as_object_mut().ok_or("DeepSeek refs 必须是对象")?;
    if !payload.api_key.is_empty() { refs.insert(KEY.into(), payload.api_key.clone().into()); }
    else if !refs.get(KEY).and_then(Value::as_str).is_some_and(|s| !s.is_empty()) { return Err("首次配置必须填写 API Key".into()); }
    Ok((serde_yaml_ng::to_string(&patch).map_err(|_| "序列化 DeepSeek patch 失败")?, serde_yaml_ng::to_string(&secrets).map_err(|_| "序列化 DeepSeek credentials 失败")?))
}

pub fn read(content: &str, credentials: &str) -> Result<(String, String, bool), String> {
    let patch = yaml(content, json!([]))?;
    let rows = patch.as_array().ok_or("DeepSeek patch 必须是数组")?;
    let entry = provider(rows);
    let base = entry.and_then(|r| r["config"]["baseURL"].as_str()).unwrap_or_default();
    let model = rows.iter().find(|r| r["id"] == "agent-default-model").and_then(|r| r["config"]["model"].as_str()).unwrap_or_default();
    let secrets = yaml(credentials, json!({}))?;
    Ok((base.into(), model.into(), secrets["refs"][KEY].as_str().is_some_and(|s| !s.is_empty())))
}
