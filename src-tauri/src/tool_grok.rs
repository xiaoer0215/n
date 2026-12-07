use crate::tools::ToolConfigPayload;
use toml_edit::{DocumentMut, Item, TableLike};

const PROFILE: &str = "ai-helper";

fn parse(content: &str) -> Result<DocumentMut, String> {
    content.parse().map_err(|_| "Grok config.toml 不是有效 TOML，已拒绝覆盖".into())
}

fn field<'a>(table: &'a dyn TableLike, key: &str) -> Result<Option<&'a str>, String> {
    table.get(key).map(|item| {
        item.as_str().map(str::trim).ok_or_else(|| format!("Grok {key} 必须是字符串"))
    }).transpose()
}

fn child<'a>(table: &'a mut dyn TableLike, key: &str) -> Result<&'a mut dyn TableLike, String> {
    if !table.contains_key(key) {
        table.insert(key, toml_edit::table());
    }
    table.get_mut(key).and_then(Item::as_table_like_mut)
        .ok_or_else(|| format!("Grok {key} 必须是表"))
}

fn active(doc: &DocumentMut) -> Result<Option<&dyn TableLike>, String> {
    if !doc.contains_key("models") && !doc.contains_key("model") {
        return Ok(None);
    }
    let profile = doc.get("models").and_then(Item::as_table_like)
        .and_then(|t| t.get("default")).and_then(Item::as_str)
        .filter(|name| !name.trim().is_empty()).ok_or("Grok 缺少 models.default")?;
    let table = doc.get("model").and_then(Item::as_table_like)
        .and_then(|t| t.get(profile)).and_then(Item::as_table_like)
        .ok_or("Grok 默认 profile 没有对应的 model 表")?;
    for key in ["model", "base_url", "name", "api_backend"] {
        if field(table, key)?.unwrap_or_default().is_empty() {
            return Err(format!("Grok 默认 profile 缺少 {key}"));
        }
    }
    if !table.get("context_window").and_then(Item::as_integer).is_some_and(|n| n > 0) {
        return Err("Grok context_window 必须是正整数".into());
    }
    if [field(table, "api_key")?, field(table, "env_key")?].into_iter().flatten().all(str::is_empty) {
        return Err("Grok 默认 profile 缺少 api_key 或 env_key".into());
    }
    Ok(Some(table))
}

pub fn read(content: &str) -> Result<(String, String, String), String> {
    let doc = parse(content)?;
    let Some(t) = active(&doc)? else { return Ok(Default::default()); };
    // env_key is resolved by Grok, not by the desktop application.
    Ok((field(t, "base_url")?.unwrap_or_default().into(), field(t, "model")?.unwrap_or_default().into(), field(t, "api_key")?.unwrap_or_default().into()))
}

pub fn patch(content: &str, p: &ToolConfigPayload) -> Result<String, String> {
    let mut doc = parse(content)?;
    active(&doc)?;
    let profiles = child(doc.as_table_mut(), "model")?;
    let t = child(profiles, PROFILE)?;
    let old_url = field(t, "base_url")?.unwrap_or_default();
    let same = old_url.trim_end_matches('/') == p.base_url.trim_end_matches('/');
    if p.api_key.trim().is_empty() {
        if !same || [field(t, "api_key")?, field(t, "env_key")?].into_iter().flatten().all(str::is_empty) {
            return Err("首次配置或更改 Grok 接口地址必须填写 API Key".into());
        }
    } else {
        if !same && t.iter().any(|(k, _)| !matches!(k, "model" | "base_url" | "name" | "api_backend" | "api_key" | "env_key" | "context_window")) {
            return Err("此 Grok profile 包含额外字段，请在客户端确认后更改地址".into());
        }
        t.remove("env_key");
        t.insert("api_key", toml_edit::value(p.api_key.trim()));
    }
    let window = p.context_window.map(i64::from).or_else(|| t.get("context_window").and_then(Item::as_integer)).unwrap_or(500_000);
    if window <= 0 { return Err("Grok context_window 必须是正整数".into()); }
    t.insert("name", toml_edit::value("AI-Helper"));
    t.insert("model", toml_edit::value(p.model.as_str()));
    t.insert("base_url", toml_edit::value(p.base_url.as_str()));
    t.insert("api_backend", toml_edit::value("responses"));
    t.insert("context_window", toml_edit::value(window));
    child(doc.as_table_mut(), "models")?.insert("default", toml_edit::value(PROFILE));
    active(&doc)?;
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ToolConfigPayload;

    const OTHER: &str = "# keep me\n[models]\ndefault='other'\n[model.other]\nmodel='other-model'\nbase_url='https://other.test/v1'\napi_key='other-token'\nname='Other'\napi_backend='responses'\ncontext_window=64000\n[mcp_servers.local]\nargs=['a']\n";

    fn payload(key: &str) -> ToolConfigPayload {
        ToolConfigPayload { tool_id: "grok_build".into(), base_url: "https://relay.test/v1".into(), api_key: key.into(), model: "x/model.v2".into(), context_window: None, revision: None }
    }

    #[test]
    fn preserves_other_profile_comments_and_mcp() {
        assert_eq!(read(OTHER).unwrap().1, "other-model");
        assert!(patch(OTHER, &payload("")).is_err());
        let updated = patch(OTHER, &payload("fresh")).unwrap();
        let doc = updated.parse::<toml_edit::DocumentMut>().unwrap();
        assert!(updated.contains("# keep me"));
        assert_eq!(doc["models"]["default"].as_str(), Some("ai-helper"));
        assert_eq!(doc["model"]["ai-helper"]["api_backend"].as_str(), Some("responses"));
        assert_eq!(doc["model"]["ai-helper"]["context_window"].as_integer(), Some(500_000));
        assert_eq!(doc["model"]["other"]["api_key"].as_str(), Some("other-token"));
        assert!(doc.get("mcp_servers").is_some());
        assert_eq!(read(&updated).unwrap(), ("https://relay.test/v1".into(), "x/model.v2".into(), "fresh".into()));
        assert_eq!(read(&patch(&updated, &payload("")).unwrap()).unwrap().2, "fresh");
        let mut changed = payload("");
        changed.base_url = "https://new.test/v1".into();
        assert!(patch(&updated, &changed).is_err());
    }

    #[test]
    fn preserves_env_reference_only_for_the_same_endpoint() {
        let doc = patch("", &payload("fresh")).unwrap().replace("api_key = \"fresh\"", "env_key = \"GROK_FIXTURE_UNUSED_KEY\"");
        assert!(read(&doc).unwrap().2.is_empty());
        assert!(patch(&doc, &payload("")).unwrap().contains("GROK_FIXTURE_UNUSED_KEY"));
        let mut next = payload("");
        next.base_url = "https://new.test/v1".into();
        assert!(patch(&doc, &next).is_err());
        next.api_key = "replacement".into();
        let updated = patch(&doc, &next).unwrap();
        assert!(!updated.contains("env_key"));
        assert_eq!(read(&updated).unwrap().2, "replacement");
    }

    #[test]
    fn rejects_broken_file_but_accepts_official_mode() {
        for text in ["oops = [", "[models]\ndefault='lost'", "model='conflict'"] {
            assert!(patch(text, &payload("fresh")).is_err());
        }
        assert_eq!(read("[mcp_servers.local]\nargs=[]").unwrap(), Default::default());
        assert!(patch("", &payload("")).is_err());
        assert!(patch("", &payload("fresh")).is_ok());
    }
}
