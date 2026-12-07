use serde_json::{json, Value};
use crate::tools::{merge_object, ToolConfigPayload};

pub fn patch(root: &mut Value, payload: &ToolConfigPayload) -> Result<(), String> {
    if root.as_object().is_some_and(|o| o.is_empty()) {
        *root = json!({"schemaVersion":1,"config":{"providerConfigRules":{"providerRules":[]},"modelConfigRules":{"providerModelRules":[],"manualProviderModelRules":[]}}});
    }
    if root["schemaVersion"] != 1 { return Err("ZCode 配置版本不受支持，未修改原文件".into()); }
    let config = root.get_mut("config").ok_or("ZCode config 缺失")?;
    let rules = config["providerConfigRules"]["providerRules"].as_array_mut().ok_or("ZCode providerRules 必须是数组")?;
    let index = rules.iter().position(|p| p["providerId"] == "ai-helper");
    let entry = if let Some(index) = index { &mut rules[index] } else {
        rules.push(json!({"providerId":"ai-helper", "providerName":"AI-Helper", "config":{}}));
        rules.last_mut().unwrap()
    };
    merge_object(entry, json!({"enabled":true,"config":{"group":"standard-personal","api":{"type":"openai-chat-completions","baseUrl":payload.base_url},"access":{"type":"api-key"}}}))?;
    let provider = &mut entry["config"];
    if !payload.api_key.is_empty() { provider["access"]["apiKey"] = payload.api_key.clone().into(); }
    else if !provider["access"]["apiKey"].as_str().is_some_and(|v| !v.is_empty()) { return Err("首次配置必须填写 API Key".into()); }
    let ids = provider.as_object_mut().ok_or("ZCode provider config 类型无效")?.entry("personalModelIds").or_insert_with(|| json!([]));
    let ids = ids.as_array_mut().ok_or("ZCode personalModelIds 必须是数组")?;
    if !ids.iter().any(|m| m.as_str() == Some(&payload.model)) { ids.push(payload.model.clone().into()); }
    let model_rules = config.get_mut("modelConfigRules").ok_or("ZCode modelConfigRules 缺失")?;
    let manual = model_rules["manualProviderModelRules"].as_array_mut().ok_or("ZCode manualProviderModelRules 必须是数组")?;
    if let Some(rule) = manual.iter_mut().find(|r| r["providerId"] == "ai-helper" && r["modelId"].as_str() == Some(&payload.model)) {
        merge_object(rule, json!({"config":{"enabled":true}}))?;
    } else {
        let rules = model_rules["providerModelRules"].as_array_mut().ok_or("ZCode providerModelRules 必须是数组")?;
        if let Some(rule) = rules.iter_mut().find(|r| r["providerId"] == "ai-helper" && r["modelId"].as_str() == Some(&payload.model)) { merge_object(rule, json!({"config":{"enabled":true}}))?; }
        else { rules.push(json!({"providerId":"ai-helper","modelId":payload.model,"config":{"enabled":true}})); }
    }
    config["defaultModelSelection"] = json!({"providerId":"ai-helper","modelId":payload.model});
    Ok(())
}

pub fn read(root: &Value) -> Result<(String, String, bool), String> {
    if root["schemaVersion"] != 1 { return Err("ZCode 配置版本不受支持".into()); }
    let config = &root["config"];
    let provider = config["providerConfigRules"]["providerRules"].as_array().and_then(|v| v.iter().find(|p| p["providerId"] == "ai-helper")).map(|p| &p["config"]);
    let field = |section: &str, name: &str| provider.and_then(|p| p.get(section)).and_then(|p| p.get(name)).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok((field("api", "baseUrl"), config["defaultModelSelection"]["modelId"].as_str().unwrap_or_default().into(), !field("access", "apiKey").is_empty()))
}
