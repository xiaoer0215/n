use crate::tools::ToolConfigPayload;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const OWNER: &str = "ai-helper";

fn entries<'a>(doc: &'a Value, key: &str) -> Result<&'a [Value], String> {
    match doc.get(key) {
        Some(v) => v.as_array().map(Vec::as_slice).ok_or_else(|| format!("Copilot {key} 必须是数组")),
        None => Ok(&[]),
    }
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Copilot 条目缺少有效的 {key}"))
}

fn parse(content: &str) -> Result<Value, String> {
    let doc: Value = if content.trim().is_empty() { json!({}) }
        else { serde_json::from_str(content).map_err(|_| "Copilot providers.json 不是有效 JSON，已拒绝覆盖")? };
    if !doc.is_object() { return Err("Copilot providers.json 顶层必须是对象".into()); }
    let mut names = HashSet::new();
    for p in entries(&doc, "providers")? {
        let name = text(p, "name")?;
        text(p, "baseUrl")?;
        if name.contains('/') || !names.insert(name) { return Err("Copilot provider 名称无效或重复".into()); }
        for (k, allowed) in [
            ("type", &["openai", "azure", "anthropic"][..]),
            ("wireApi", &["completions", "responses"][..]),
            ("transport", &["http", "websockets"][..]),
        ] {
            if p.get(k).is_some_and(|v| !v.as_str().is_some_and(|s| allowed.contains(&s))) {
                return Err(format!("Copilot provider.{k} 无效"));
            }
        }
        if p["transport"] == "websockets" && p["wireApi"] != "responses" {
            return Err("Copilot websockets 要求 wireApi 为 responses".into());
        }
        if ["apiKey", "bearerToken", "modelProvider"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_string()))
            || p.get("headers").is_some_and(|v| !v.as_object().is_some_and(|headers| headers.values().all(Value::is_string))) {
            return Err("Copilot provider 认证字段的格式不正确".into());
        }
    }
    let mut ids = HashSet::new();
    for m in entries(&doc, "models")? {
        let provider = text(m, "provider")?;
        if !names.contains(provider) || !ids.insert((provider, text(m, "id")?)) {
            return Err("Copilot 模型引用不存在的 provider 或 ID 重复".into());
        }
        for k in ["maxPromptTokens", "maxOutputTokens", "maxContextWindowTokens"] {
            if m.get(k).is_some_and(|v| !v.as_f64().is_some_and(|n| n.fract() == 0.0 && (0.0..=u32::MAX as f64).contains(&n))) {
                return Err(format!("Copilot {k} 必须是非负整数"));
            }
        }
    }
    Ok(doc)
}

pub fn read(content: &str) -> Result<(String, String, String), String> {
    let doc = parse(content)?;
    let Some(p) = entries(&doc, "providers")?.iter().find(|p| p["name"] == OWNER) else { return Ok(Default::default()); };
    let model = entries(&doc, "models")?.iter().find(|m| m["provider"] == OWNER)
        .and_then(|m| m["id"].as_str()).unwrap_or_default();
    Ok((text(p, "baseUrl")?.into(), model.into(), p["apiKey"].as_str().unwrap_or_default().into()))
}

fn array_mut<'a>(doc: &'a mut Map<String, Value>, key: &str) -> Result<&'a mut Vec<Value>, String> {
    doc.entry(key).or_insert_with(|| json!([])).as_array_mut().ok_or_else(|| format!("Copilot {key} 必须是数组"))
}

pub fn patch(content: &str, p: &ToolConfigPayload) -> Result<String, String> {
    let mut doc = parse(content)?;
    let root = doc.as_object_mut().ok_or("Copilot providers.json 顶层必须是对象")?;
    let providers = array_mut(root, "providers")?;
    let existing = providers.iter().position(|v| v["name"] == OWNER);
    let idx = existing.unwrap_or_else(|| {
        providers.push(json!({"name":OWNER}));
        providers.len() - 1
    });
    let provider = providers[idx].as_object_mut().ok_or("Copilot provider 必须是对象")?;
    let same = provider.get("baseUrl").and_then(Value::as_str)
        .is_some_and(|url| url.trim_end_matches('/') == p.base_url.trim_end_matches('/'));
    if existing.is_some() && !same && provider.keys().any(|k| !matches!(k.as_str(), "name" | "baseUrl" | "type" | "wireApi" | "transport" | "apiKey")) {
        return Err("此 Copilot provider 含额外字段，不能自动更改其接口地址".into());
    }
    if provider.get("transport").is_some_and(|v| v == "websockets")
        || provider.get("type").is_some_and(|v| v != "openai")
        || provider.get("wireApi").is_some_and(|v| v != "completions") {
        return Err("ai-helper 同名 provider 已配置为其他协议，已拒绝覆盖".into());
    }
    if p.api_key.trim().is_empty() {
        if !same || !provider.get("apiKey").and_then(Value::as_str).is_some_and(|k| !k.trim().is_empty()) {
            return Err("首次配置或更改 Copilot 接口地址必须填写 API Key".into());
        }
    } else {
        provider.insert("apiKey".into(), json!(p.api_key.trim()));
    }
    provider.insert("baseUrl".into(), json!(p.base_url));
    provider.insert("type".into(), json!("openai"));
    provider.insert("wireApi".into(), json!("completions"));

    // The first managed entry is the editor selection; retain older ids because
    // settings.json may still select one of them as the CLI's default model.
    let models = array_mut(root, "models")?;
    let first = models.iter().position(|v| v["provider"] == OWNER).unwrap_or(models.len());
    let mut model = if let Some(index) = models.iter().position(|v| v["provider"] == OWNER && v["id"] == p.model) {
        models.remove(index)
    } else {
        json!({"id":p.model, "provider":OWNER})
    };
    if let Some(window) = p.context_window {
        if window == 0 || model.get("maxOutputTokens").and_then(Value::as_f64).is_some_and(|n| n >= f64::from(window)) {
            return Err("Copilot 上下文窗口必须大于最大输出".into());
        }
        model["maxContextWindowTokens"] = json!(window);
    }
    models.insert(first, model);
    serde_json::to_string_pretty(&doc).map_err(|_| "序列化 Copilot providers.json 失败".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ToolConfigPayload;
    use serde_json::Value;

    const OTHER: &str = r#"{"providers":[{"name":"other","baseUrl":"https://other.test/v1","apiKey":"other-token"}],"models":[{"id":"other-model","provider":"other"}],"extra":{"keep":true}}"#;

    fn payload(key: &str) -> ToolConfigPayload {
        ToolConfigPayload { tool_id: "copilot_cli".into(), base_url: "https://relay.test/v1".into(), api_key: key.into(), model: "org/model".into(), revision: None, context_window: Some(32768) }
    }

    #[test]
    fn merges_byok_without_touching_other_models_or_activating_them() {
        let before: Value = serde_json::from_str(OTHER).unwrap();
        assert_eq!(read(OTHER).unwrap(), Default::default());
        assert!(patch(OTHER, &payload("")).is_err());
        let updated = patch(OTHER, &payload("fresh")).unwrap();
        let doc: Value = serde_json::from_str(&updated).unwrap();
        assert_eq!(doc["providers"][0], before["providers"][0]);
        assert_eq!(doc["models"][0], before["models"][0]);
        assert_eq!(doc["extra"], before["extra"]);
        assert_eq!(doc["providers"][1]["wireApi"], "completions");
        assert_eq!(doc["models"][1]["maxContextWindowTokens"], 32768);
        assert_eq!(read(&updated).unwrap(), ("https://relay.test/v1".into(), "org/model".into(), "fresh".into()));
        let mut next = payload("");
        next.model = "second".into();
        let second = patch(&updated, &next).unwrap();
        assert_eq!(read(&second).unwrap().1, "second");
        let doc: Value = serde_json::from_str(&second).unwrap();
        assert!(doc["models"].as_array().unwrap().iter().any(|m| m["id"] == "org/model"));
        next.base_url = "https://new.test/v1".into();
        assert!(patch(&second, &next).is_err());
    }

    #[test]
    fn rejects_bad_files_and_does_not_redirect_header_credentials() {
        for text in ["not-json", "[]", "{\"providers\":{},\"models\":[]}", "{\"models\":[{\"id\":\"lost\",\"provider\":\"other\"}]}"] {
            assert!(patch(text, &payload("fresh")).is_err());
        }
        let before = r#"{"providers":[{"name":"ai-helper","baseUrl":"https://old.test","headers":{"Authorization":"old-token"}}]}"#;
        assert!(patch(before, &payload("fresh")).is_err());
        assert!(patch("", &payload("")).is_err());
        assert!(patch("", &payload("fresh")).is_ok());
    }
}
