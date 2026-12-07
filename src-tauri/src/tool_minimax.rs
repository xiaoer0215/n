use crate::tools::{merge_object, ToolConfigPayload};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn path(home: &Path, explicit: Option<PathBuf>, profile: Option<String>) -> Result<PathBuf, String> {
    if let Some(dir) = explicit { return Ok(dir.join("config.yaml")); }
    let profile = profile.unwrap_or_default();
    if profile.contains(['/', '\\', ':']) { return Err("MiniMax profile 名无效".into()); }
    let suffix = if profile.is_empty() { String::new() } else { format!("-{profile}") };
    let path = home.join(format!(".minimax{suffix}")).join("config.yaml");
    if !path.is_file() && home.join(format!(".mavis{suffix}")).join("config.yaml").is_file() {
        return Err("请先启动 MiniMax Code 完成旧版目录迁移".into());
    }
    Ok(path)
}

fn parse(content: &str) -> Result<Value,String> {
    if content.trim().is_empty() { return Ok(json!({})); }
    let root: Value = serde_yaml_ng::from_str(content).map_err(|_| "无法解析 MiniMax YAML 配置")?;
    if !root.is_object() { return Err("MiniMax 配置必须是映射".into()); }
    Ok(root)
}

pub fn read(content: &str) -> Result<(String,String,String),String> {
    let root = parse(content)?;
    let opts = &root["custom_provider"]["ai-helper"]["options"];
    Ok((opts["baseURL"].as_str().unwrap_or_default().into(),
        root["defaultModel"].as_str().and_then(|s| s.strip_prefix("custom_provider:ai-helper/")).unwrap_or_default().into(),
        opts["apiKey"].as_str().unwrap_or_default().into()))
}

pub fn patch(content: &str, p: &ToolConfigPayload) -> Result<String,String> {
    let mut root = parse(content)?;
    if p.api_key.is_empty() { return Err("需要 MiniMax Code 节点密钥".into()); }
    merge_object(&mut root, json!({"defaultModel":format!("custom_provider:ai-helper/{}", p.model),
        "custom_provider":{"ai-helper":{"name":"AI-Helper","enabled":true,"kind":"custom","api":"openai-completions",
        "options":{"baseURL":p.base_url,"apiKey":p.api_key,"authMode":"api-key"},
        "models":{(p.model.clone()):{"name":p.model,"enabled":true}}}}}))?;
    serde_yaml_ng::to_string(&root).map_err(|_| "MiniMax 配置编码失败".into())
}
