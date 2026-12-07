use crate::{codex, codex_overrides::Overrides, tool_config_io as io};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::Path};
use toml_edit::{value, DocumentMut, Item, Table, TableLike};

const MASK: &str = "••••••••••••";
const LIMIT: usize = 1024 * 1024;
const MARKER: &str = "# ai-helper-provider-options: ";
// These are the exact bindings the existing native writer uses. max_threads is global.
const SCOPED: &[(&str, &str, bool)] = &[
    ("effort", "model_reasoning_effort", false),
    ("context", "model_context_window", false),
    ("threshold", "model_auto_compact_token_limit", false),
    ("subModel", "default_subagent_model", true),
    ("subEffort", "default_subagent_reasoning_effort", true),
    ("threads", "max_concurrent_threads_per_session", true),
];

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftBase {
    pub config: String,
    pub auth: String,
    pub revision: String,
    pub options: Overrides,
    #[serde(default)]
    defaults: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_config: Option<String>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftEdit {
    pub base: DraftBase,
    pub config: String,
    pub auth: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unpacked {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub options: Overrides,
    pub global_changed: bool,
}

fn parse(s: &str) -> Result<DocumentMut, String> {
    if s.len() > LIMIT {
        return Err("invalid_file".into());
    }
    s.parse().map_err(|_| "invalid_file".into())
}
fn checked_url(s: &str) -> Result<String, String> {
    if s.is_empty() {
        return Ok(String::new());
    }
    let u = reqwest::Url::parse(s).map_err(|_| "invalid_url")?;
    if u.scheme() != "https"
        || u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || s.contains('\\')
    {
        return Err("invalid_url".into());
    }
    let trimmed = u.as_str().trim_end_matches('/');
    Ok(format!(
        "{}/v1",
        trimmed.strip_suffix("/v1").unwrap_or(trimmed)
    ))
}
fn field(doc: &DocumentMut, name: &str, nested: bool) -> Result<Value, String> {
    let item = if nested {
        doc.get("agents").and_then(|v| v.get(name))
    } else {
        doc.get(name)
    };
    match item {
        None => Ok(Value::Null),
        Some(item) => item
            .as_str()
            .map(Value::from)
            .or_else(|| item.as_integer().map(Value::from))
            .ok_or_else(|| "invalid_options".into()),
    }
}
fn overrides_as_json(opts: &Overrides) -> Result<Value, String> {
    serde_json::to_value(opts).map_err(|_| "invalid_options".into())
}
fn inherited(doc: &DocumentMut) -> Result<Value, String> {
    let mut defaults = json!({});
    for &(id, name, nested) in SCOPED {
        defaults[id] = field(doc, name, nested)?;
    }
    Ok(defaults)
}

// Publish only the non-credential parts of the native file. Reconstructing values also
// drops inline comments that may contain old keys. The write path always starts at disk.
fn editor_baseline(doc: &DocumentMut) -> DocumentMut {
    fn plain(item: &Item) -> Option<Item> {
        if let Some(s) = item.as_str() {
            return Some(value(s));
        }
        if let Some(n) = item.as_integer() {
            return Some(value(n));
        }
        item.as_bool().map(value)
    }
    let mut out = DocumentMut::new();
    for key in [
        "review_model",
        "approval_policy",
        "sandbox_mode",
        "personality",
        "service_tier",
        "model_verbosity",
        "model_reasoning_summary",
        "web_search",
        "disable_response_storage",
        "project_doc_max_bytes",
        "tool_output_token_limit",
    ] {
        if let Some(v) = doc.get(key).and_then(plain) {
            out.insert(key, v);
        }
    }
    for (group, keys) in [
        (
            "agents",
            &["max_threads", "max_depth", "job_max_runtime_seconds"][..],
        ),
        ("windows", &["sandbox", "sandbox_private_desktop"][..]),
    ] {
        for &key in keys {
            if let Some(v) = doc.get(group).and_then(|t| t.get(key)).and_then(plain) {
                out[group][key] = v;
            }
        }
    }
    if let Some(features) = doc.get("features").and_then(Item::as_table_like) {
        for (key, item) in features.iter() {
            if let Some(flag) = item.as_bool() {
                out["features"][key] = value(flag);
            }
        }
    }
    for (group, key) in [
        ("mcp_servers", "enabled"),
        ("plugins", "enabled"),
        ("projects", "trust_level"),
    ] {
        if let Some(items) = doc.get(group).and_then(Item::as_table_like) {
            for (id, entry) in items.iter() {
                if let Some(v) = entry.get(key).and_then(plain) {
                    out[group][id][key] = v;
                }
            }
        }
    }
    out
}
fn make_projection(
    mut doc: DocumentMut,
    url: &str,
    model: &str,
    opts: &Overrides,
    defaults: &Value,
) -> Result<DocumentMut, String> {
    opts.validate()?;
    if model.len() > 512 || model.chars().any(char::is_control) {
        return Err("invalid_model".into());
    }
    if model.is_empty() {
        doc.remove("model");
    } else {
        doc["model"] = value(model);
    }
    doc["model_provider"] = value("custom");
    let routes = doc
        .entry("model_providers")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or("invalid_file")?;
    let mut route = Table::new();
    route.insert(
        "name",
        value(if opts.remote == Some(true) {
            "OpenAI"
        } else {
            "Custom"
        }),
    );
    route.insert("base_url", value(checked_url(url)?));
    route.insert("wire_api", value("responses"));
    #[cfg(target_os = "macos")]
    route.insert("requires_openai_auth", value(true));
    #[cfg(not(target_os = "macos"))]
    route.insert("env_key", value("CUSTOM_OPENAI_API_KEY"));
    routes.insert("custom", Item::Table(route));
    let options = overrides_as_json(opts)?;
    for &(id, name, nested) in SCOPED {
        let target = if options[id].is_null() {
            &defaults[id]
        } else {
            &options[id]
        };
        if nested && target.is_null() && !doc.contains_key("agents") {
            continue;
        }
        let table = if nested {
            doc.entry("agents")
                .or_insert(Item::Table(Table::new()))
                .as_table_like_mut()
                .ok_or("invalid_file")?
        } else {
            doc.as_table_mut() as &mut dyn TableLike
        };
        match target {
            Value::Null => {
                table.remove(name);
            }
            Value::String(s) => {
                table.insert(name, value(s.as_str()));
            }
            Value::Number(n) => {
                table.insert(name, value(n.as_i64().ok_or("invalid_file")?));
            }
            _ => return Err("invalid_file".into()),
        }
    }
    Ok(doc)
}
fn key_text(s: &str) -> Result<&str, String> {
    if s.len() > 8192 || s.bytes().any(|b| !(33..=126).contains(&b) || b == b';') {
        return Err("invalid_file".into());
    }
    Ok(s)
}
fn project(
    original: Option<&str>,
    revision: String,
    base_url: &str,
    model: &str,
    opts: Overrides,
    key_present: bool,
    api_key: Option<&str>,
    prior: Option<DraftEdit>,
) -> Result<DraftBase, String> {
    let (doc, defaults, revision, prior) = if let Some(prev) = prior {
        let baseline = parse(&prev.base.config)?;
        let values = prev.base.defaults.clone();
        let rev = prev.base.revision.clone();
        prev.unpack()?;
        (baseline, values, rev, Some(prev))
    } else {
        let text = original.unwrap_or("");
        let (meta, body) = if let Some(mark) = text.strip_prefix(MARKER) {
            let (meta, body) = mark.split_once('\n').unwrap_or((mark, ""));
            (Some(meta.trim_end_matches('\r')), body)
        } else {
            (None, text)
        };
        let mut doc = parse(body)?;
        if let Some(meta) = meta {
            crate::codex_overrides::merge(&mut doc, Some(meta), &Overrides::default())?;
        }
        let vals = inherited(&doc)?;
        (editor_baseline(&doc), vals, revision, None)
    };
    let mut projected = make_projection(doc, base_url, model, &opts, &defaults)?;
    let config = projected.to_string();
    let edited_config = if let Some(prev) = prior {
        if prev.merge_globals(&mut projected)? {
            Some(projected.to_string())
        } else {
            None
        }
    } else {
        None
    };
    let key = if let Some(s) = api_key.filter(|s| !s.is_empty()) {
        key_text(s)?
    } else if key_present {
        MASK
    } else {
        ""
    };
    Ok(DraftBase {
        config,
        auth: serde_json::to_string_pretty(&json!({"OPENAI_API_KEY":key}))
            .map_err(|_| "invalid_file")?,
        options: opts,
        defaults,
        revision,
        edited_config,
    })
}

#[tauri::command]
pub fn codex_provider_draft(
    base_url: String,
    model: String,
    options: Option<Overrides>,
    key_present: bool,
    api_key: Option<String>,
    prior: Option<DraftEdit>,
) -> Result<DraftBase, String> {
    let path = codex::codex_config_path().map_err(|_| "configuration_unreadable")?;
    let original = if prior.is_none() {
        io::read(&path).map_err(|_| "configuration_unreadable")?
    } else {
        None
    };
    let revision = io::revision(&[(path, original.clone())]);
    project(
        original.as_deref(),
        revision,
        &base_url,
        &model,
        options.unwrap_or_default(),
        key_present,
        api_key.as_deref(),
        prior,
    )
}

fn forced_group(path: &[&str]) -> bool {
    matches!(path, ["agents"] | ["model_providers"])
}
fn scoped(path: &[&str]) -> bool {
    matches!(
        path,
        ["model"] | ["model_provider"] | ["model_providers", "custom"]
    ) || SCOPED.iter().any(|&(_, name, nested)| {
        if nested {
            path == ["agents", name]
        } else {
            path == [name]
        }
    })
}
fn equal(a: Option<&Item>, b: Option<&Item>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) if a.is_str() => a.as_str() == b.as_str(),
        (Some(a), Some(b)) if a.is_integer() => a.as_integer() == b.as_integer(),
        (Some(a), Some(b)) if a.is_bool() => a.as_bool() == b.as_bool(),
        (Some(a), Some(b)) => a.to_string() == b.to_string(),
        _ => false,
    }
}
// Only explicitly edited keys are considered. Sibling keys can change on disk after the editor opens.
fn merge_level<'a>(
    old: Option<&'a dyn TableLike>,
    new: Option<&'a dyn TableLike>,
    live: &mut dyn TableLike,
    path: &mut Vec<&'a str>,
) -> Result<bool, String> {
    let keys: BTreeSet<_> = old
        .into_iter()
        .flat_map(|t| t.iter())
        .chain(new.into_iter().flat_map(|t| t.iter()))
        .map(|(k, _)| k)
        .collect();
    let mut changed = false;
    for key in keys {
        let a = old.and_then(|t| t.get(key));
        let b = new.and_then(|t| t.get(key));
        path.push(key);
        if !scoped(path) && !equal(a, b) {
            let current = live.get(key);
            let old_table = a.and_then(Item::as_table_like);
            let new_table = b.and_then(Item::as_table_like);
            let group = forced_group(path);
            if group && (a.is_some() && old_table.is_none() || b.is_some() && new_table.is_none()) {
                return Err("invalid_file".into());
            }
            if group
                || old_table.is_some() && new_table.is_some()
                || a.is_none()
                    && new_table.is_some()
                    && current.and_then(Item::as_table_like).is_some()
            {
                let missing = current.is_none();
                if missing && !group && a.is_some() {
                    return Err("file_changed".into());
                }
                let table = live
                    .entry(key)
                    .or_insert(Item::Table(Table::new()))
                    .as_table_like_mut()
                    .ok_or("file_changed")?;
                let subtree = merge_level(old_table, new_table, table, path)?;
                if missing && table.is_empty() {
                    live.remove(key);
                }
                changed |= subtree;
            } else if !equal(current, b) {
                if !equal(current, a) {
                    return Err("file_changed".into());
                }
                if let Some(item) = b {
                    live.insert(key, item.clone());
                } else {
                    live.remove(key);
                }
                changed = true;
            }
        }
        path.pop();
    }
    Ok(changed)
}
impl DraftEdit {
    fn merge_globals(&self, current: &mut DocumentMut) -> Result<bool, String> {
        let old = parse(&self.base.config)?;
        let new = parse(&self.config)?;
        merge_level(
            Some(old.as_table()),
            Some(new.as_table()),
            current.as_table_mut(),
            &mut Vec::new(),
        )
    }
    pub fn unpack(&self) -> Result<Unpacked, String> {
        let doc = parse(&self.config)?;
        let mut old = parse(&self.base.config)?;
        if doc.get("model_provider").and_then(Item::as_str) != Some("custom") {
            return Err("unsupported_existing_config".into());
        }
        let route = doc
            .get("model_providers")
            .and_then(|t| t.get("custom"))
            .and_then(Item::as_table_like)
            .ok_or("invalid_file")?;
        #[cfg(target_os = "macos")]
        let auth_valid = route.get("requires_openai_auth").and_then(Item::as_bool) == Some(true)
            && !route.contains_key("env_key");
        #[cfg(not(target_os = "macos"))]
        let auth_valid = route.get("env_key").and_then(Item::as_str)
            == Some("CUSTOM_OPENAI_API_KEY")
            && !route.contains_key("requires_openai_auth");
        if route.iter().any(|(k, _)| {
            !matches!(
                k,
                "base_url" | "name" | "wire_api" | "env_key" | "requires_openai_auth"
            )
        }) || route.get("wire_api").and_then(Item::as_str) != Some("responses")
            || !auth_valid
            || !matches!(
                route.get("name").and_then(Item::as_str),
                Some("OpenAI" | "Custom")
            )
        {
            return Err("unsupported_existing_config".into());
        }
        let base_url = checked_url(
            route
                .get("base_url")
                .and_then(Item::as_str)
                .ok_or("invalid_url")?,
        )?;
        let model = match doc.get("model") {
            None => "",
            Some(m) => m.as_str().ok_or("invalid_model")?,
        };
        if model.len() > 512 || model.chars().any(char::is_control) {
            return Err("invalid_model".into());
        }
        if self.auth.len() > 16384 {
            return Err("invalid_file".into());
        }
        let auth: Value = serde_json::from_str(&self.auth).map_err(|_| "invalid_file")?;
        let obj = auth.as_object().ok_or("invalid_file")?;
        if obj.keys().any(|k| k != "OPENAI_API_KEY") {
            return Err("invalid_file".into());
        }
        let key = match obj.get("OPENAI_API_KEY") {
            Some(v) => v.as_str().ok_or("invalid_file")?,
            None => "",
        };
        let api_key = if key == MASK {
            None
        } else {
            Some(key_text(key)?.to_string())
        };
        let mut options = overrides_as_json(&self.base.options)?;
        for &(id, k, nested) in SCOPED {
            let next = field(&doc, k, nested)?;
            if next != field(&old, k, nested)? {
                options[id] = next;
            }
        }
        let remote = route.get("name").and_then(Item::as_str) == Some("OpenAI");
        if remote != self.base.options.remote.unwrap_or(false) {
            options["remote"] = json!(remote);
        }
        let options: Overrides = serde_json::from_value(options).map_err(|_| "invalid_options")?;
        options.validate()?;
        let global_changed = self.merge_globals(&mut old)?;
        Ok(Unpacked {
            base_url,
            model: model.to_owned(),
            api_key,
            options,
            global_changed,
        })
    }
    pub fn prepare_globals(&self) -> Result<Option<io::Change>, String> {
        let path = codex::codex_config_path().map_err(|_| "configuration_unreadable")?;
        self.prepare_at(&path)
    }
    fn prepare_at(&self, path: &Path) -> Result<Option<io::Change>, String> {
        if !self.unpack()?.global_changed {
            return Ok(None);
        }
        let original = io::read(path).map_err(|_| "configuration_unreadable")?;
        let raw = original.as_deref().unwrap_or("");
        let (metadata, body) = if raw.starts_with(MARKER) {
            raw.find('\n').map_or((raw, ""), |n| raw.split_at(n + 1))
        } else {
            ("", raw)
        };
        let mut current = parse(body)?;
        if !self.merge_globals(&mut current)? {
            return Ok(None);
        }
        let mut next = metadata.to_owned();
        if !next.is_empty() && !next.ends_with('\n') {
            next.push('\n');
        }
        next.push_str(&current.to_string());
        Ok(Some(io::Change {
            path: path.to_owned(),
            original,
            next,
        }))
    }
}

#[tauri::command]
pub fn codex_provider_unpack(
    base: DraftBase,
    config: String,
    auth: String,
) -> Result<Unpacked, String> {
    DraftEdit { base, config, auth }.unpack()
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = r#"model = 'active-a'
model_provider = 'custom'
review_model = 'baseline'
[model_providers.custom]
base_url = 'https://a.example/v1'
experimental_bearer_token = 'card-a-test-secret'
[agents]
max_threads = 3
[mcp_servers.demo]
enabled = true
args = ['--token', 'private-test-mcp']
[mcp_servers.demo.env]
SECRET = 'private-test-env'
[plugins.demo]
enabled = true
"#;
    fn standby() -> DraftBase {
        project(
            Some(SOURCE),
            "fixture-revision".into(),
            "https://b.example",
            "model-b",
            Overrides {
                effort: Some("high".into()),
                ..Default::default()
            },
            true,
            None,
            None,
        )
        .unwrap()
    }
    fn edit(base: DraftBase) -> DraftEdit {
        DraftEdit {
            config: base
                .edited_config
                .clone()
                .unwrap_or_else(|| base.config.clone()),
            auth: base.auth.clone(),
            base,
        }
    }
    #[test]
    fn inactive_projection_only_displays_selected_card() {
        let draft = edit(standby());
        assert!(!draft.config.contains("a.example"));
        assert!(!draft.config.contains("test-secret"));
        assert!(!draft.config.contains("private-test"));
        let unpacked = draft.unpack().unwrap();
        assert_eq!(unpacked.model, "model-b");
        assert_eq!(unpacked.options.effort.as_deref(), Some("high"));
        assert!(unpacked.api_key.is_none());
        assert!(!unpacked.global_changed);
    }
    #[test]
    fn single_edit_separates_globals_from_provider_fields_and_preserves_new_siblings() {
        let mut draft = edit(standby());
        let mut doc = parse(&draft.config).unwrap();
        doc["model"] = value("edited-model-b");
        doc["model_providers"]["custom"]["base_url"] = value("https://b2.example/v1");
        doc["model_reasoning_effort"] = value("medium");
        doc["agents"]["max_threads"] = value(7);
        draft.config = doc.to_string();
        draft.auth = json!({"OPENAI_API_KEY":"fixture-b-key"}).to_string();
        let params = draft.unpack().unwrap();
        assert_eq!(params.base_url, "https://b2.example/v1");
        assert_eq!(params.model, "edited-model-b");
        assert_eq!(params.options.effort.as_deref(), Some("medium"));
        assert_eq!(params.options.threads, None);
        assert_eq!(params.api_key.as_deref(), Some("fixture-b-key"));
        let mut disk = parse(SOURCE).unwrap();
        disk["features"]["sibling"] = value(true);
        draft.merge_globals(&mut disk).unwrap();
        assert_eq!(disk["agents"]["max_threads"].as_integer(), Some(7));
        assert_eq!(disk["features"]["sibling"].as_bool(), Some(true));
        assert_eq!(disk["model"].as_str(), Some("active-a"));
        assert_eq!(
            disk["model_providers"]["custom"]["experimental_bearer_token"].as_str(),
            Some("card-a-test-secret")
        );
        assert!(disk.to_string().contains("private-test-env"));
        disk["agents"]["max_threads"] = value(12);
        assert_eq!(draft.merge_globals(&mut disk).unwrap_err(), "file_changed");
    }
    #[test]
    fn reopening_after_basic_field_edit_carries_pending_global_changes() {
        let mut draft = edit(standby());
        let mut doc = parse(&draft.config).unwrap();
        doc["review_model"] = value("pending-review");
        draft.config = doc.to_string();
        let rebuilt = project(
            None,
            String::new(),
            "https://b.example",
            "b-revised",
            Overrides::default(),
            true,
            None,
            Some(draft),
        )
        .unwrap();
        let mut disk = parse(SOURCE).unwrap();
        let edit = edit(rebuilt);
        assert_eq!(edit.unpack().unwrap().model, "b-revised");
        assert!(edit.merge_globals(&mut disk).unwrap());
        assert_eq!(disk["review_model"].as_str(), Some("pending-review"));
    }
    #[test]
    fn unsupported_route_and_auth_shapes_are_rejected() {
        let mut d = edit(standby());
        d.auth = json!({"tokens":{}}).to_string();
        assert!(d.unpack().is_err());
        d.auth = d.base.auth.clone();
        let mut doc = parse(&d.config).unwrap();
        doc["model_providers"]["custom"]["experimental_bearer_token"] = value("fixture");
        d.config = doc.to_string();
        assert!(d.unpack().is_err());
    }
}
