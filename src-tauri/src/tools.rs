use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolConfigState {
    pub tool_id: String,
    pub config_path: String,
    pub config_exists: bool,
    pub api_key_present: bool,
    pub model: String,
    pub base_url: String,
    pub revision: String,
    pub config_paths: Vec<String>,
    pub context_window: Option<u32>,
    pub writable: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolConfigPayload {
    pub tool_id: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub revision: Option<String>,
    pub context_window: Option<u32>,
}

fn home_dir() -> Result<PathBuf, String> {
    dirs::home_dir().ok_or_else(|| "无法获取用户主目录".to_string())
}

fn config_path(tool_id: &str, home: &Path) -> Result<PathBuf, String> {
    match tool_id {
        "opencode" => Ok(home.join(".config/opencode/opencode.json")),
        "pi" => Ok(home.join(".pi/agent/models.json")),
        "kimi_code" => Ok(home.join(".kimi/config.toml")),
        "openclaw" => Ok(home.join(".openclaw/openclaw.json")),
        "codebuddy" => Ok(home.join(".codebuddy/models.json")),
        "gemini_cli" => Ok(home.join(".gemini/settings.json")),
        "zcode" => Ok(home.join(".zcode/v2/provider_config.json")),
        "deepseek_harness" => Ok(home.join(".dsh/cordis.patch.yml")),
        "grok_build" => Ok(home.join(".grok/config.toml")),
        "copilot_cli" => Ok(home.join(".copilot/providers.json")),
        "minimax_code" => Ok(home.join(".minimax/config.yaml")),
        "claude_desktop" => crate::tool_desktop_gateway::paths(home),
        id if profile_only(id) => Err(format!("{} 由客户端账号体系管理，当前没有验证过可写入的原生配置格式", id)),
        _ => Err(format!("工具 {} 暂不支持由 AI-Helper 编辑配置", tool_id)),
    }
}

pub(crate) fn profile_only(id: &str) -> bool {
    id == "antigravity"
}

fn parse_json(content: &str) -> Result<serde_json::Value, String> {
    if content.trim().is_empty() { return Ok(serde_json::json!({})); }
    json5::from_str(content).map_err(|_| "现有配置不是有效 JSON/JSON5，已拒绝覆盖".into())
}

fn patch_json(tool_id: &str, content: &str, payload: &ToolConfigPayload) -> Result<String, String> {
    let mut root = parse_json(content)?;
    if tool_id == "openclaw" && content.contains("$include") {
        return Err("此 OpenClaw 配置使用 $include，请在客户端展开配置后再编辑".into());
    }
    let object = root.as_object_mut().ok_or_else(|| "配置根节点必须是 JSON 对象".to_string())?;
    match tool_id {
        "gemini_cli" => {
            merge_object(&mut root, serde_json::json!({"security":{"auth":{"selectedType":"gemini-api-key"}},"model":{"name":payload.model}}))?;
        }
        "zcode" => crate::tool_zcode::patch(&mut root, payload)?,
        "codebuddy" => {
            let models = object.entry("models").or_insert_with(|| serde_json::json!([])).as_array_mut().ok_or("models 必须是数组")?;
            let index = models.iter().position(|m| m["id"].as_str() == Some(&payload.model));
            let entry = if let Some(index) = index { &mut models[index] } else { models.push(serde_json::json!({"id":payload.model})); models.last_mut().unwrap() };
            merge_object(entry, serde_json::json!({"name":payload.model, "vendor":"AI-Helper", "url":format!("{}/chat/completions", payload.base_url.trim_end_matches('/'))}))?;
            if !payload.api_key.trim().is_empty() { entry["apiKey"] = payload.api_key.clone().into(); }
            else if !entry["apiKey"].as_str().is_some_and(|s| !s.is_empty()) { return Err("首次配置此模型必须填写 API Key".into()); }
            if let Some(available) = object.get_mut("availableModels") {
                let available = available.as_array_mut().ok_or("availableModels 必须是数组")?;
                if !available.iter().any(|v| v.as_str() == Some(&payload.model)) { available.push(payload.model.clone().into()); }
            }
        }
        "opencode" => {
            let providers = object.entry("providers").or_insert_with(|| serde_json::json!({}));
            let provider_map = providers.as_object_mut().ok_or_else(|| "provider 配置必须是对象".to_string())?;
            let entry = provider_map.entry("ai-helper").or_insert_with(|| serde_json::json!({}));
            let provider = entry.as_object_mut().ok_or_else(|| "ai-helper provider 必须是对象".to_string())?;
            provider.insert("package".into(), "@opencode/ai/providers/openai-compatible".into());
            provider.insert("name".into(), "AI-Helper".into());
            let settings = provider.entry("settings").or_insert_with(|| serde_json::json!({}));
            let settings = settings.as_object_mut().ok_or_else(|| "provider.settings 必须是对象".to_string())?;
            settings.insert("baseURL".into(), payload.base_url.clone().into());
            if !payload.api_key.trim().is_empty() {
                settings.insert("apiKey".into(), payload.api_key.clone().into());
            } else if !settings.get("apiKey").and_then(serde_json::Value::as_str).is_some_and(|v| !v.is_empty()) {
                return Err("首次配置必须填写 API Key".into());
            }
            let models = provider.entry("models").or_insert_with(|| serde_json::json!({}));
            let models = models.as_object_mut().ok_or_else(|| "provider.models 必须是对象".to_string())?;
            models.entry(payload.model.clone()).or_insert_with(|| serde_json::json!({"name": payload.model}));
            object.insert("model".into(), format!("ai-helper/{}", payload.model).into());
        }
        "pi" => {
            let providers = object.entry("providers").or_insert_with(|| serde_json::json!({}));
            let provider_map = providers.as_object_mut().ok_or_else(|| "providers 配置必须是对象".to_string())?;
            let provider = provider_map.entry("ai-helper").or_insert_with(|| serde_json::json!({}));
            let provider = provider.as_object_mut().ok_or_else(|| "ai-helper provider 必须是对象".to_string())?;
            provider.insert("baseUrl".into(), payload.base_url.clone().into());
            if !payload.api_key.trim().is_empty() {
                provider.insert("apiKey".into(), payload.api_key.clone().into());
            } else if !provider.get("apiKey").and_then(serde_json::Value::as_str).is_some_and(|v| !v.is_empty()) {
                return Err("首次配置必须填写 API Key".into());
            }
            provider.insert("api".into(), "openai-completions".into());
            let models = provider.entry("models").or_insert_with(|| serde_json::json!([]));
            let models = models.as_array_mut().ok_or_else(|| "provider.models 必须是数组".to_string())?;
            if let Some(existing) = models.iter_mut().find(|m| m["id"].as_str() == Some(&payload.model)) {
                existing["name"] = payload.model.clone().into();
            } else {
                models.push(serde_json::json!({"id": payload.model, "name": payload.model}));
            }
        }
        "openclaw" => {
            if root["agents"]["defaults"]["model"].is_string() {
                let previous = root["agents"]["defaults"]["model"].clone();
                root["agents"]["defaults"]["model"] = serde_json::json!({"primary": previous});
            }
            merge_object(&mut root, serde_json::json!({
                "agents": {"defaults": {"model": {"primary": format!("ai-helper/{}", payload.model)}}},
                "models": {"mode": "merge", "providers": {"ai-helper": {
                    "baseUrl": payload.base_url, "api": "openai-completions"
                }}}
            }))?;
            let provider = &mut root["models"]["providers"]["ai-helper"];
            if !payload.api_key.trim().is_empty() {
                provider["apiKey"] = payload.api_key.clone().into();
            } else if !provider["apiKey"].as_str().is_some_and(|s| !s.is_empty()) {
                return Err("首次配置必须填写 API Key".into());
            }
            let models = provider.as_object_mut().unwrap().entry("models").or_insert_with(|| serde_json::json!([]));
            let models = models.as_array_mut().ok_or("provider.models 必须是数组")?;
            if !models.iter().any(|m| m["id"].as_str() == Some(&payload.model)) {
                models.push(serde_json::json!({"id": payload.model, "name": payload.model}));
            }
            if let Some(allowed) = root["agents"]["defaults"].get_mut("models") {
                let allowed = allowed.as_object_mut().ok_or("agents.defaults.models 必须是对象")?;
                allowed.entry(format!("ai-helper/{}", payload.model)).or_insert_with(|| serde_json::json!({}));
            }
        }
        _ => return Err(format!("工具 {} 暂不支持由 AI-Helper 编辑配置", tool_id)),
    }
    serde_json::to_string_pretty(&root).map_err(|e| format!("序列化配置失败: {e}"))
}

pub(crate) fn merge_object(target: &mut serde_json::Value, patch: serde_json::Value) -> Result<(), String> {
    if let serde_json::Value::Object(patch) = patch {
        let target = target.as_object_mut().ok_or("配置字段类型不兼容，已拒绝覆盖")?;
        for (key, value) in patch {
            if value.is_object() {
                merge_object(target.entry(key).or_insert_with(|| serde_json::json!({})), value)?;
            } else {
                target.insert(key, value);
            }
        }
    }
    Ok(())
}

fn patch_kimi(content: &str, payload: &ToolConfigPayload) -> Result<String, String> {
    use std::str::FromStr;
    let mut doc = if content.trim().is_empty() {
        toml_edit::DocumentMut::new()
    } else {
        toml_edit::DocumentMut::from_str(content)
            .map_err(|_| "现有配置不是有效 TOML，已拒绝覆盖".to_string())?
    };
    doc["providers"].or_insert(toml_edit::table());
    doc["models"].or_insert(toml_edit::table());
    let providers = doc["providers"].as_table_mut().ok_or_else(|| "providers 必须是 TOML 表".to_string())?;
    if !providers.contains_key("ai-helper") {
        providers.insert("ai-helper", toml_edit::table().into());
    }
    let provider = providers.get_mut("ai-helper").and_then(toml_edit::Item::as_table_mut).ok_or_else(|| "providers.ai-helper 必须是 TOML 表".to_string())?;
    provider["type"] = "openai_legacy".into();
    provider["base_url"] = payload.base_url.clone().into();
    if !payload.api_key.trim().is_empty() {
        provider["api_key"] = payload.api_key.clone().into();
    } else if !provider.get("api_key").and_then(toml_edit::Item::as_str).is_some_and(|v| !v.is_empty()) {
        return Err("首次配置必须填写 API Key".into());
    }
    let models = doc["models"].as_table_mut().ok_or_else(|| "models 必须是 TOML 表".to_string())?;
    if !models.contains_key("ai-helper") {
        models.insert("ai-helper", toml_edit::table().into());
    }
    let model = models.get_mut("ai-helper").and_then(toml_edit::Item::as_table_mut).ok_or_else(|| "models.ai-helper 必须是 TOML 表".to_string())?;
    model["provider"] = "ai-helper".into();
    model["model"] = payload.model.clone().into();
    if let Some(context) = payload.context_window {
        if !(1024..=10_000_000).contains(&context) { return Err("上下文窗口必须在 1024 到 10000000 tokens 之间".into()); }
        model["max_context_size"] = i64::from(context).into();
    } else if !model.get("max_context_size").and_then(toml_edit::Item::as_integer).is_some_and(|n| n > 0) {
        return Err("Kimi 配置需要填写模型上下文窗口大小".into());
    }
    doc["default_model"] = "ai-helper".into();
    Ok(doc.to_string())
}

fn companion_path(tool_id: &str, path: &Path) -> Option<PathBuf> {
    match tool_id {
        "pi" | "codebuddy" => Some(path.with_file_name("settings.json")),
        "gemini_cli" => Some(path.with_file_name(".env")),
        "deepseek_harness" => Some(path.with_file_name(".credentials.yaml")),
        _ => None,
    }
}

pub fn get_config(tool_id: &str) -> Result<ToolConfigState, String> {
    if profile_only(tool_id) {
        return Ok(ToolConfigState { tool_id: tool_id.into(), config_path: String::new(), config_exists: false, api_key_present: false, model: String::new(), base_url: String::new(), revision: String::new(), config_paths: vec![], context_window: None, writable: false });
    }
    get_at(tool_id, &resolved_path(tool_id)?)
}

pub fn probe_key(payload: &ToolConfigPayload) -> Result<String, String> {
    probe_key_at(payload, &resolved_path(&payload.tool_id)?)
}

pub fn model_list_key(payload: &ToolConfigPayload) -> Result<String, String> {
    model_list_key_at(payload, &resolved_path(&payload.tool_id)?)
}

fn model_list_key_at(payload: &ToolConfigPayload, path: &Path) -> Result<String, String> {
    let mut request = payload.clone();
    // Model-scoped credentials belong to the saved selection, not the unfinished form.
    if request.api_key.trim().is_empty() {
        request.model = get_at(&request.tool_id, path)?.model;
    }
    probe_key_at(&request, path)
}

fn probe_key_at(payload: &ToolConfigPayload, path: &Path) -> Result<String, String> {
    let files = snapshot(&payload.tool_id, path)?;
    if payload.revision.as_ref().is_some_and(|r| r != &crate::tool_config_io::revision(&files)) {
        return Err("配置已被其他程序修改，请重新读取".into());
    }
    if !payload.api_key.trim().is_empty() { return Ok(payload.api_key.trim().into()); }
    let prior=get_at(&payload.tool_id,path)?;
    let root = |url:&str| url.trim_end_matches('/').trim_end_matches("/v1").to_owned();
    if root(&prior.base_url)!=root(&payload.base_url){return Err("请为所选节点填写新的 API Key".into());}
    let content = files[0].1.as_deref().unwrap_or_default();
    let companion = files.get(1).and_then(|f| f.1.as_deref()).unwrap_or_default();
    if gateway_adapter(&payload.tool_id) {
        let (url, _, key) = native_fields(&payload.tool_id, &files)?;
        fn endpoint_root(url: &str) -> &str {
            let base = url.trim_end_matches('/');
            base.strip_suffix("/v1").unwrap_or(base)
        }
        if key.is_empty() || endpoint_root(&url) != endpoint_root(&payload.base_url) {
            return Err("请为所选节点填写 API Key".into());
        }
        return Ok(key);
    }
    let key: String = match payload.tool_id.as_str() {
        "gemini_cli" => crate::tool_env::value(companion, "GEMINI_API_KEY")?,
        "deepseek_harness" => {
            let secrets: serde_json::Value = serde_yaml_ng::from_str(companion).map_err(|_| "无法读取凭据配置")?;
            secrets["refs"]["AI_HELPER_DSH_API_KEY"].as_str().unwrap_or_default().into()
        }
        "kimi_code" => {
            let doc = content.parse::<toml_edit::DocumentMut>().map_err(|_| "无法读取 TOML 配置")?;
            doc.get("providers").and_then(|p| p.get("ai-helper")).and_then(|p| p.get("api_key")).and_then(toml_edit::Item::as_str).unwrap_or_default().into()
        }
        id => {
            let value = parse_json(content)?;
            let key = match id {
                "opencode" => &value["providers"]["ai-helper"]["settings"]["apiKey"],
                "pi" => &value["providers"]["ai-helper"]["apiKey"],
                "openclaw" => &value["models"]["providers"]["ai-helper"]["apiKey"],
                "codebuddy" => {
                    let settings = parse_json(companion)?;
                    let active = settings["model"].as_str().unwrap_or_default();
                    value["models"].as_array().and_then(|items| items.iter().find(|m| m["id"].as_str() == Some(active))).map(|m| &m["apiKey"]).unwrap_or(&serde_json::Value::Null)
                },
                "zcode" => value["config"]["providerConfigRules"]["providerRules"].as_array().and_then(|items| items.iter().find(|p| p["providerId"] == "ai-helper")).map(|p| &p["config"]["access"]["apiKey"]).unwrap_or(&serde_json::Value::Null),
                _ => return Err("不支持的工具".into()),
            };
            key.as_str().unwrap_or_default().into()
        }
    };
    if key.is_empty() { return Err("请填写或重新选择此模型的 API Key".into()); }
    Ok(key)
}

fn opencode_path(dir: &Path, explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(path) = explicit { return Ok(path); }
    let jsonc = dir.join("opencode.jsonc");
    if jsonc.try_exists().map_err(|e| format!("无法检查 OpenCode 配置: {e}"))? {
        Ok(jsonc)
    } else {
        Ok(dir.join("opencode.json"))
    }
}

fn resolved_path(tool_id: &str) -> Result<PathBuf, String> {
    let home = home_dir()?;
    let env = |key| std::env::var_os(key).filter(|s| !s.is_empty()).map(PathBuf::from);
    let path = match tool_id {
        "minimax_code" => crate::tool_minimax::path(&home, env("MINIMAX_DATA_DIR").or_else(|| env("MAVIS_DATA_DIR")),
            std::env::var("MINIMAX_PROFILE").ok().or_else(|| std::env::var("MAVIS_PROFILE").ok()))?,
        "copilot_cli" => {
            if std::env::var_os("COPILOT_PROVIDER_BASE_URL").is_some_and(|v| !v.is_empty()) {
                return Err("COPILOT_PROVIDER_BASE_URL 将覆盖 providers.json，请先移除此环境变量".into());
            }
            env("COPILOT_PROVIDERS_CONFIG").unwrap_or_else(|| env("COPILOT_HOME").unwrap_or(home.join(".copilot")).join("providers.json"))
        }
        "zcode" => env("ZCODE_DATA_BASE_DIR").unwrap_or(home.clone()).join(".zcode/v2/provider_config.json"),
        "deepseek_harness" => env("DSH_HOME").unwrap_or(home.join(".dsh")).join("cordis.patch.yml"),
        "openclaw" => env("OPENCLAW_CONFIG_PATH").unwrap_or(env("OPENCLAW_STATE_DIR").unwrap_or(home.join(".openclaw")).join("openclaw.json")),
        "pi" => env("PI_CODING_AGENT_DIR").unwrap_or(home.join(".pi/agent")).join("models.json"),
        "codebuddy" => env("CODEBUDDY_CONFIG_DIR").unwrap_or(home.join(".codebuddy")).join("models.json"),
        "opencode" => {
            if std::env::var_os("OPENCODE_CONFIG_CONTENT").is_some() { return Err("OPENCODE_CONFIG_CONTENT 已设置，请先清除内联覆盖配置".into()); }
            opencode_path(&env("XDG_CONFIG_HOME").unwrap_or(home.join(".config")).join("opencode"), env("OPENCODE_CONFIG"))?
        }
        _ => config_path(tool_id, &home)?,
    };
    if tool_id == "kimi_code" && !path.exists() && path.with_extension("json").exists() {
        return Err("检测到 Kimi 旧版 config.json，请先启动 Kimi 完成官方配置迁移".into());
    }
    if tool_id == "zcode" && !path.exists() && path.with_file_name("config.json").exists() {
        return Err("检测到 ZCode 旧版 config.json，请先启动 ZCode 完成官方迁移".into());
    }
    Ok(path)
}

fn snapshot(tool_id: &str, path: &Path) -> Result<Vec<(PathBuf, Option<String>)>, String> {
    let mut files = vec![(path.to_path_buf(), crate::tool_config_io::read(path)?)];
    if tool_id == "claude_desktop" {
        for p in crate::tool_desktop_gateway::companions(path)? { files.push((p.clone(), crate::tool_config_io::read(&p)?)); }
    }
    if let Some(extra) = companion_path(tool_id, path) { files.push((extra.clone(), crate::tool_config_io::read(&extra)?)); }
    Ok(files)
}

fn gateway_adapter(id: &str) -> bool {
    matches!(id, "minimax_code" | "grok_build" | "copilot_cli" | "claude_desktop")
}

fn native_fields(id: &str, files: &[(PathBuf, Option<String>)]) -> Result<(String,String,String),String> {
    let content = files[0].1.as_deref().unwrap_or_default();
    match id {
        "minimax_code" => crate::tool_minimax::read(content),
        "grok_build" => crate::tool_grok::read(content),
        "copilot_cli" => crate::tool_copilot::read(content),
        "claude_desktop" => {
            let (url, model, _) = crate::tool_desktop_gateway::read(files)?;
            Ok((url, model, crate::tool_desktop_gateway::key(files[0].1.as_deref())?))
        }
        _ => Err("不支持的工具".into()),
    }
}

fn get_at(tool_id: &str, path: &Path) -> Result<ToolConfigState, String> {
    let files = snapshot(tool_id, path)?;
    let content = files[0].1.clone().unwrap_or_default();
    let (base_url, model, api_key_present) = if gateway_adapter(tool_id) {
        let (url, model, key) = native_fields(tool_id, &files)?;
        (url, model, !key.is_empty())
    } else if content.trim().is_empty() && !matches!(tool_id, "gemini_cli" | "codebuddy" | "deepseek_harness") {
        (String::new(), String::new(), false)
    } else if tool_id == "deepseek_harness" {
        crate::tool_deepseek::read(&content, files[1].1.as_deref().unwrap_or_default())?
    } else if tool_id == "zcode" {
        crate::tool_zcode::read(&parse_json(&content)?)?
    } else if tool_id == "gemini_cli" {
        let value = parse_json(&content)?;
        let env = files[1].1.as_deref().unwrap_or_default();
        (crate::tool_env::value(env, "GOOGLE_GEMINI_BASE_URL")?, value["model"]["name"].as_str().unwrap_or_default().to_string(), !crate::tool_env::value(env, "GEMINI_API_KEY")?.is_empty())
    } else if tool_id == "codebuddy" {
        let value = parse_json(&content)?;
        let settings = parse_json(files[1].1.as_deref().unwrap_or_default())?;
        let model = settings["model"].as_str().unwrap_or_default();
        let entry = value["models"].as_array().and_then(|models| models.iter().find(|m| m["id"].as_str() == Some(model))).cloned().unwrap_or_default();
        (entry["url"].as_str().unwrap_or_default().trim_end_matches("/chat/completions").to_string(), model.to_string(), entry["apiKey"].as_str().is_some_and(|s| !s.is_empty()))
    } else if tool_id == "kimi_code" {
        let doc = content.parse::<toml_edit::DocumentMut>().map_err(|_| "读取 TOML 失败，未修改配置")?;
        let provider = doc.get("providers").and_then(|v| v.get("ai-helper"));
        let field = |key| provider.and_then(|p| p.get(key)).and_then(toml_edit::Item::as_str).unwrap_or_default().to_string();
        let model = doc.get("models").and_then(|v| v.get("ai-helper")).and_then(|v| v.get("model")).and_then(toml_edit::Item::as_str).unwrap_or_default().to_string();
        (field("base_url"), model, !field("api_key").is_empty())
    } else {
        let value = parse_json(&content)?;
        let provider = if tool_id == "openclaw" { &value["models"]["providers"]["ai-helper"] } else { &value["providers"]["ai-helper"] };
        let settings = if tool_id == "opencode" { &provider["settings"] } else { provider };
        let model = if tool_id == "pi" {
            let settings = parse_json(files[1].1.as_deref().unwrap_or_default())?;
            settings["defaultModel"].as_str().unwrap_or_default().to_string()
        } else if tool_id == "openclaw" {
            value["agents"]["defaults"]["model"]["primary"].as_str().unwrap_or_default().strip_prefix("ai-helper/").unwrap_or_default().to_string()
        } else {
            value["model"].as_str().unwrap_or_default().strip_prefix("ai-helper/").unwrap_or_default().to_string()
        };
        (settings["baseURL"].as_str().or(settings["baseUrl"].as_str()).unwrap_or_default().to_string(), model, settings["apiKey"].as_str().or(settings["api_key"].as_str()).is_some_and(|s| !s.is_empty()))
    };
    let context_window = if tool_id == "kimi_code" && !content.trim().is_empty() {
        content.parse::<toml_edit::DocumentMut>().ok().and_then(|doc| doc.get("models").and_then(|v| v.get("ai-helper")).and_then(|v| v.get("max_context_size")).and_then(toml_edit::Item::as_integer)).and_then(|n| u32::try_from(n).ok())
    } else { None };
    Ok(ToolConfigState { tool_id: tool_id.into(), config_path: path.to_string_lossy().into_owned(), config_exists: files[0].1.is_some(), api_key_present, model, base_url, revision: crate::tool_config_io::revision(&files), config_paths: files.iter().map(|(p,_)| p.to_string_lossy().into_owned()).collect(), context_window, writable: true })
}

pub fn save_config(payload: ToolConfigPayload) -> Result<(), String> {
    let path = resolved_path(&payload.tool_id)?;
    save_at(payload, &path)
}

fn extra_auth_options(path:&Path,raw:&str)->Result<bool,String>{
    fn sensitive(key:&str)->bool{
        let key=key.to_ascii_lowercase().replace(['_','-'],"");
        ["header","cookie","authorization","apikeyhelper","oauth","credentialhelper","authcommand","authprovider"].iter().any(|k|key.contains(k))
    }
    fn json(v:&serde_json::Value)->bool {match v{
        serde_json::Value::Object(o)=>o.iter().any(|(k,v)|sensitive(k)||json(v)),
        serde_json::Value::Array(v)=>v.iter().any(json),_=>false,
    }}
    fn value(v:&toml_edit::Value)->bool{
        v.as_inline_table().is_some_and(|t|t.iter().any(|(k,v)|sensitive(k)||value(v))) || v.as_array().is_some_and(|a|a.iter().any(value))
    }
    fn table(t:&dyn toml_edit::TableLike)->bool{
        t.iter().any(|(k,i)|sensitive(k)|| i.as_table_like().is_some_and(table) || i.as_array_of_tables().is_some_and(|a|a.iter().any(|t|table(t))) || i.as_value().is_some_and(value))
    }
    if raw.trim().is_empty(){return Ok(false);}
    if path.file_name().is_some_and(|s|s==".env"){return Ok(raw.lines().filter_map(|l|l.trim().trim_start_matches("export ").split_once('=')).any(|(k,_)|sensitive(k.trim())));}
    match path.extension().and_then(|e|e.to_str()){
        Some("toml")=>Ok(table(raw.parse::<toml_edit::DocumentMut>().map_err(|_|"configuration_unreadable")?.as_table())),
        Some("yml"|"yaml")=>Ok(json(&serde_yaml_ng::from_str(raw).map_err(|_|"configuration_unreadable")?)),
        Some("json"|"json5")=>Ok(json(&parse_json(raw.trim_start_matches('\u{feff}'))?)),
        _=>Err("unsupported_existing_config".into()),
    }
}

pub fn save_external_config(mut payload:ToolConfigPayload)->Result<(),String>{
    let path=resolved_path(&payload.tool_id)?;
    let files=snapshot(&payload.tool_id,&path)?;
    let revision=crate::tool_config_io::revision(&files);
    if payload.revision.as_ref()!=Some(&revision){return Err("configuration_changed".into());}
    // Adapters merge settings. A pre-existing custom header/helper can add another
    // credential to the client's eventual request even if the new API key is explicit.
    for (path,content) in &files {
        let Some(content)=content else {continue};
        if extra_auth_options(path,content)?{return Err("unsupported_existing_auth_options".into());}
    }
    payload.revision=Some(revision);
    save_at(payload,&path)
}

fn save_at(mut payload: ToolConfigPayload, path: &Path) -> Result<(), String> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().map_err(|_| "配置保存锁异常")?;
    if profile_only(&payload.tool_id) {
        return Err("此工具没有经过验证的原生 API 配置格式，已禁用写入；现有客户端账号和设置不会被改动".into());
    }
    if payload.base_url.trim().is_empty() || payload.model.trim().is_empty() {
        return Err("API 地址和模型均为必填项".into());
    }
    let url = reqwest::Url::parse(payload.base_url.trim()).map_err(|_| "API 地址无效")?;
    if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() { return Err("API 地址必须是无凭据和参数的 HTTP(S) 地址".into()); }
    payload.base_url = payload.base_url.trim().trim_end_matches('/').into();
    payload.api_key = payload.api_key.trim().into();
    payload.model = payload.model.trim().into();
    if !matches!(payload.tool_id.as_str(), "gemini_cli" | "claude_desktop") && !payload.base_url.ends_with("/v1") {
        payload.base_url.push_str("/v1");
    }
    if payload.tool_id == "gemini_cli" { payload.base_url = payload.base_url.trim_end_matches("/v1").into(); }
    let files = snapshot(&payload.tool_id, path)?;
    if payload.revision.as_ref().is_some_and(|r| r != &crate::tool_config_io::revision(&files)) { return Err("配置已被其他程序修改，请重新加载后再保存".into()); }
    let current = files[0].1.as_deref().unwrap_or_default();
    if (payload.tool_id == "codebuddy" || gateway_adapter(&payload.tool_id)) && payload.api_key.is_empty() {
        payload.api_key = probe_key_at(&payload, path)?;
    }
    if payload.tool_id == "deepseek_harness" {
        let (next, secrets) = crate::tool_deepseek::patch(current, files[1].1.as_deref().unwrap_or_default(), &payload)?;
        return crate::tool_config_io::commit(&[
            crate::tool_config_io::Change { path: files[1].0.clone(), original: files[1].1.clone(), next: secrets },
            crate::tool_config_io::Change { path: path.to_path_buf(), original: files[0].1.clone(), next },
        ]);
    }
    if payload.tool_id == "claude_desktop" {
        let changes = crate::tool_desktop_gateway::patch(&files, &payload.base_url, &payload.api_key, &payload.model)?;
        return crate::tool_config_io::commit(&changes);
    }
    let next = match payload.tool_id.as_str() {
        "kimi_code" => patch_kimi(current, &payload)?,
        "grok_build" => crate::tool_grok::patch(current, &payload)?,
        "minimax_code" => crate::tool_minimax::patch(current, &payload)?,
        "copilot_cli" => crate::tool_copilot::patch(current, &payload)?,
        id => patch_json(id, current, &payload)?,
    };
    let mut changes = vec![crate::tool_config_io::Change { path: path.to_path_buf(), original: files[0].1.clone(), next }];
    if payload.tool_id == "pi" || payload.tool_id == "codebuddy" {
        let mut settings = parse_json(files[1].1.as_deref().unwrap_or_default())?;
        let patch = if payload.tool_id == "pi" { serde_json::json!({"defaultProvider":"ai-helper", "defaultModel":payload.model}) } else { serde_json::json!({"model":payload.model}) };
        merge_object(&mut settings, patch)?;
        changes.push(crate::tool_config_io::Change { path: files[1].0.clone(), original: files[1].1.clone(), next: serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())? });
    } else if payload.tool_id == "gemini_cli" {
        let env = files[1].1.as_deref().unwrap_or_default();
        let key = if payload.api_key.trim().is_empty() { crate::tool_env::value(env, "GEMINI_API_KEY")? } else { payload.api_key.clone() };
        if key.is_empty() { return Err("首次配置必须填写 API Key".into()); }
        let next = crate::tool_env::patch(env, &[("GEMINI_API_KEY", key), ("GOOGLE_GEMINI_BASE_URL", payload.base_url.clone()), ("GEMINI_MODEL", payload.model.clone())])?;
        changes.push(crate::tool_config_io::Change { path: files[1].0.clone(), original: files[1].1.clone(), next });
    }
    crate::tool_config_io::commit(&changes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn external_config_detects_auth_options_by_field_not_by_value() {
        for (name,content) in [("a.toml","[provider]\nhttp_headers={Authorization='x'}"),
            ("a.yaml","provider:\n  requestHeaders:\n    Authorization: fixture"),("a.json",r#"{"extra":{"cookie":"fixture"}}"#),
            (".env","export CUSTOM_HEADERS=x")] {
            assert!(super::extra_auth_options(std::path::Path::new(name),content).unwrap());
        }
        assert!(!super::extra_auth_options(std::path::Path::new("models.json"),r#"{"models":["header-test"]}"#).unwrap());
    }
    use super::*;

    fn payload(tool_id: &str) -> ToolConfigPayload {
        ToolConfigPayload { tool_id: tool_id.into(), base_url: "https://api.example.test/v1".into(), api_key: "fixture-key".into(), model: "fixture-model".into(), revision: None, context_window: Some(32768) }
    }

    #[test]
    fn opencode_patch_preserves_unknown_fields_and_merges_model() {
        let input = r#"{"other":{"keep":true},"providers":{"ai-helper":{"custom":7,"settings":{"custom":4},"models":{"old":{"name":"Old"}}}}}"#;
        let output = patch_json("opencode", input, &payload("opencode")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["other"]["keep"], true);
        assert_eq!(value["providers"]["ai-helper"]["custom"], 7);
        assert_eq!(value["providers"]["ai-helper"]["settings"]["custom"], 4);
        assert_eq!(value["providers"]["ai-helper"]["models"]["old"]["name"], "Old");
        assert_eq!(value["providers"]["ai-helper"]["models"]["fixture-model"]["name"], "fixture-model");
    }

    #[test]
    fn pi_patch_rejects_invalid_json_without_replacing_it() {
        assert!(patch_json("pi", "{broken", &payload("pi")).unwrap_err().contains("拒绝覆盖"));
    }

    #[test]
    fn pi_patch_preserves_unknown_provider_settings() {
        let input = r#"{"providers":{"ai-helper":{"timeout":30,"models":[{"id":"old-model","name":"Old"}]},"other":{"baseUrl":"https://other.test"}}}"#;
        let output = patch_json("pi", input, &payload("pi")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["providers"]["ai-helper"]["timeout"], 30);
        assert_eq!(value["providers"]["other"]["baseUrl"], "https://other.test");
        assert_eq!(value["providers"]["ai-helper"]["models"][0]["id"], "old-model");
        assert_eq!(value["providers"]["ai-helper"]["models"][1]["id"], "fixture-model");
    }

    #[test]
    fn kimi_patch_preserves_other_profiles() {
        let input = "[providers.other]\ntype = \"kimi\"\napi_key = \"keep\"\n";
        let output = patch_kimi(input, &payload("kimi_code")).unwrap();
        let doc = output.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(doc["providers"]["other"]["api_key"].as_str(), Some("keep"));
        assert_eq!(doc["providers"]["ai-helper"]["base_url"].as_str(), Some("https://api.example.test/v1"));
    }

    #[test]
    fn kimi_patch_rejects_invalid_toml() {
        let error = patch_kimi("[broken", &payload("kimi_code")).unwrap_err();
        assert!(error.contains("拒绝覆盖"));
    }

    #[test]
    fn config_paths_are_home_relative_and_cross_platform() {
        let fixture_home = Path::new("E:/ai-helper-fixtures/home");
        assert_eq!(config_path("opencode", fixture_home).unwrap(), fixture_home.join(".config/opencode/opencode.json"));
        assert_eq!(config_path("pi", fixture_home).unwrap(), fixture_home.join(".pi/agent/models.json"));
        assert_eq!(config_path("kimi_code", fixture_home).unwrap(), fixture_home.join(".kimi/config.toml"));
        assert_eq!(config_path("grok_build", fixture_home).unwrap(), fixture_home.join(".grok/config.toml"));
        assert_eq!(config_path("minimax_code", fixture_home).unwrap(), fixture_home.join(".minimax/config.yaml"));
    }

    #[test]
    fn profile_tools_cannot_create_fake_client_configs() {
        for id in ["antigravity"] {
            let dir = fixture();
            let error = save_at(payload(id), &dir.path().join("must-not-exist.json")).unwrap_err();
            assert!(error.contains("没有经过验证的原生 API 配置格式"), "{id}: {error}");
            assert!(!dir.path().join("must-not-exist.json").exists(), "{id}");
        }
    }

    #[test]
    fn new_native_adapters_round_trip_and_scope_stored_keys_to_endpoint() {
        for id in ["minimax_code", "copilot_cli", "grok_build", "claude_desktop"] {
            let dir = fixture();
            let path = if id == "claude_desktop" {
                dir.path().join("Claude-3p/configLibrary").join(crate::tool_desktop_gateway::paths(dir.path()).unwrap().file_name().unwrap())
            } else { config_path(id, dir.path()).unwrap() };
            let mut request = payload(id);
            request.model = "claude-sonnet-4-5".into();
            save_at(request.clone(), &path).unwrap();
            let state = get_at(id, &path).unwrap();
            assert!(state.writable && state.api_key_present, "{id}");
            assert_eq!(state.model, request.model, "{id}");
            request.api_key.clear();
            assert_eq!(probe_key_at(&request, &path).unwrap(), "fixture-key");
            request.base_url = "https://elsewhere.test/v1".into();
            assert!(probe_key_at(&request, &path).is_err(), "{id}");
            assert!(save_at(request, &path).is_err(), "{id}");
        }
    }

    #[test]
    fn kimi_can_create_a_first_config_without_touching_user_home() {
        let output = patch_kimi("", &payload("kimi_code")).unwrap();
        let doc = output.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(doc["providers"]["ai-helper"]["api_key"].as_str(), Some("fixture-key"));
        assert_eq!(doc["models"]["ai-helper"]["model"].as_str(), Some("fixture-model"));
        assert!(doc["models"]["ai-helper"].get("max_context_size").and_then(toml_edit::Item::as_integer).is_some_and(|v| v > 0));
    }

    #[test]
    fn saved_profiles_become_the_default_model() {
        let output = patch_json("opencode", "{}", &payload("opencode")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["model"], "ai-helper/fixture-model");
        let output = patch_kimi("", &payload("kimi_code")).unwrap();
        let doc = output.parse::<toml_edit::DocumentMut>().unwrap();
        assert_eq!(doc.get("default_model").and_then(toml_edit::Item::as_str), Some("ai-helper"));
    }

    #[test]
    fn openclaw_configures_provider_and_primary_model() {
        let output = patch_json("openclaw", r#"{"agents":{"defaults":{"workspace":"keep"}},"models":{"providers":{"other":{"models":[]}}}}"#, &payload("openclaw")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(value["agents"]["defaults"]["workspace"], "keep");
        assert_eq!(value["agents"]["defaults"]["model"]["primary"], "ai-helper/fixture-model");
        assert_eq!(value["models"]["providers"]["ai-helper"]["apiKey"], "fixture-key");
        assert!(value["models"]["providers"]["other"].is_object());
    }

    fn fixture() -> tempfile::TempDir {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tool-fixtures");
        std::fs::create_dir_all(&dir).unwrap();
        tempfile::tempdir_in(dir).unwrap()
    }

    #[test]
    fn opencode_paths_respect_override_and_prefer_existing_jsonc() {
        let dir = fixture();
        let json = dir.path().join("opencode.json");
        let jsonc = json.with_extension("jsonc");
        assert_eq!(opencode_path(dir.path(), None).unwrap(), json);
        std::fs::write(&json, "{}").unwrap();
        assert_eq!(opencode_path(dir.path(), None).unwrap(), json);
        std::fs::write(&jsonc, "// active\n{}").unwrap();
        assert_eq!(opencode_path(dir.path(), None).unwrap(), jsonc);
        assert_eq!(opencode_path(dir.path(), Some(json.clone())).unwrap(), json);
    }

    #[test]
    fn saving_pi_switches_defaults_preserves_settings_and_rejects_stale_edits() {
        let dir = fixture();
        let path = dir.path().join("models.json");
        let settings = dir.path().join("settings.json");
        std::fs::write(&settings, r#"{"theme":"keep","defaultModel":"old"}"#).unwrap();
        save_at(payload("pi"), &path).unwrap();
        let state = get_at("pi", &path).unwrap();
        assert_eq!(state.model, "fixture-model");
        assert!(state.api_key_present);
        let saved = parse_json(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(saved["theme"], "keep");
        assert_eq!(saved["defaultProvider"], "ai-helper");
        assert!(dir.path().join("settings.json.ai-helper-before-sync.bak").exists());
        let mut changed = payload("pi");
        changed.model = "second".into();
        changed.api_key.clear();
        save_at(changed, &path).unwrap();
        assert_eq!(get_at("pi", &path).unwrap().model, "second");
        let mut stale = payload("pi");
        stale.revision = Some(state.revision);
        assert!(save_at(stale, &path).is_err());
    }

    #[test]
    fn invalid_companion_does_not_partially_write_models() {
        let dir = fixture();
        let path = dir.path().join("models.json");
        std::fs::write(dir.path().join("settings.json"), "{broken").unwrap();
        assert!(save_at(payload("pi"), &path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn kimi_unrelated_config_reads_without_panicking() {
        let dir = fixture();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "[providers.other]\napi_key = 'keep'\n").unwrap();
        assert!(!get_at("kimi_code", &path).unwrap().api_key_present);
    }

    #[test]
    fn openclaw_preserves_json5_values_and_refuses_includes() {
        let output = patch_json("openclaw", "{ /* comment */ gateway: {port: 1234,}, }", &payload("openclaw")).unwrap();
        assert_eq!(parse_json(&output).unwrap()["gateway"]["port"], 1234);
        assert!(patch_json("openclaw", r#"{"models":{"$include":"providers.json"}}"#, &payload("openclaw")).is_err());
    }

    #[test]
    fn codebuddy_writes_complete_endpoint_and_activates_default() {
        let dir = fixture();
        let path = dir.path().join("models.json");
        save_at(payload("codebuddy"), &path).unwrap();
        let value = parse_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["models"][0]["url"], "https://api.example.test/v1/chat/completions");
        assert_eq!(get_at("codebuddy", &path).unwrap().model, "fixture-model");
        assert!(get_at("codebuddy", &path).unwrap().api_key_present);
    }

    #[test]
    fn probe_reuses_only_the_selected_tools_key_without_exposing_it_in_state() {
        for id in ["opencode", "pi", "kimi_code", "openclaw", "gemini_cli", "codebuddy", "zcode", "deepseek_harness"] {
            let dir = fixture();
            let path = config_path(id, dir.path()).unwrap();
            save_at(payload(id), &path).unwrap();
            let state = get_at(id, &path).unwrap();
            let mut request = payload(id);
            request.api_key.clear();
            request.revision = Some(state.revision);
            assert_eq!(probe_key_at(&request, &path).unwrap(), "fixture-key", "{id}");
            request.revision = Some("stale".into());
            assert!(probe_key_at(&request, &path).is_err());
        }
    }

    #[test]
    fn model_discovery_uses_saved_credentials_with_empty_model_and_never_writes() {
        for id in ["opencode", "pi", "kimi_code", "openclaw", "gemini_cli", "codebuddy", "zcode", "deepseek_harness"] {
            let dir = fixture();
            let path = config_path(id, dir.path()).unwrap();
            save_at(payload(id), &path).unwrap();
            let before = snapshot(id, &path).unwrap();
            let mut request = payload(id);
            request.api_key.clear();
            request.model.clear();
            request.revision = Some(get_at(id, &path).unwrap().revision);
            assert_eq!(model_list_key_at(&request, &path).unwrap(), "fixture-key", "{id}");
            request.api_key = "replacement-key".into();
            assert_eq!(model_list_key_at(&request, &path).unwrap(), "replacement-key", "{id}");
            request.revision = Some("stale".into());
            assert!(model_list_key_at(&request, &path).is_err(), "{id}");
            assert_eq!(snapshot(id, &path).unwrap(), before, "{id}");
        }
    }

    #[test]
    fn codebuddy_model_change_preserves_the_active_key() {
        let dir = fixture();
        let path = config_path("codebuddy", dir.path()).unwrap();
        save_at(payload("codebuddy"), &path).unwrap();
        let mut request = payload("codebuddy");
        request.model = "new-model".into();
        request.api_key.clear();
        assert_eq!(probe_key_at(&request, &path).unwrap(), "fixture-key");
        save_at(request, &path).unwrap();
        let state = get_at("codebuddy", &path).unwrap();
        assert_eq!(state.model, "new-model");
        assert!(state.api_key_present);
    }

    #[test]
    fn gemini_sets_api_auth_environment_and_model_without_losing_other_settings() {
        let dir = fixture();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"ui":{"theme":"keep"}}"#).unwrap();
        std::fs::write(dir.path().join(".env"), "OTHER=keep\n").unwrap();
        save_at(payload("gemini_cli"), &path).unwrap();
        let value = parse_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["security"]["auth"]["selectedType"], "gemini-api-key");
        assert_eq!(value["ui"]["theme"], "keep");
        let state = get_at("gemini_cli", &path).unwrap();
        assert_eq!(state.model, "fixture-model");
        assert!(state.api_key_present);
        assert!(std::fs::read_to_string(dir.path().join(".env")).unwrap().contains("OTHER=keep"));
    }

    #[test]
    fn zcode_uses_current_versioned_schema_and_default_selection() {
        let dir = fixture();
        let path = dir.path().join("provider_config.json");
        save_at(payload("zcode"), &path).unwrap();
        let value = parse_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["config"]["defaultModelSelection"]["providerId"], "ai-helper");
        assert_eq!(value["config"]["providerConfigRules"]["providerRules"][0]["config"]["api"]["type"], "openai-chat-completions");
        assert_eq!(get_at("zcode", &path).unwrap().model, "fixture-model");
        assert!(get_at("zcode", &path).unwrap().api_key_present);
    }

    #[test]
    fn deepseek_writes_provider_patch_and_separate_credential_store() {
        let dir = fixture();
        let path = dir.path().join("cordis.patch.yml");
        save_at(payload("deepseek_harness"), &path).unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("ai-helper"));
        assert!(!content.contains("fixture-key"));
        assert!(std::fs::read_to_string(dir.path().join(".credentials.yaml")).unwrap().contains("fixture-key"));
        let state = get_at("deepseek_harness", &path).unwrap();
        assert_eq!(state.model, "fixture-model");
        assert!(state.api_key_present);
    }

    #[test]
    fn openclaw_supports_string_default_and_model_allowlist() {
        let content = r#"{"agents":{"defaults":{"model":"other/model","models":{"other/model":{}}}}}"#;
        let output = patch_json("openclaw", content, &payload("openclaw")).unwrap();
        let value = parse_json(&output).unwrap();
        assert!(value["agents"]["defaults"]["models"]["ai-helper/fixture-model"].is_object());
        assert!(value["agents"]["defaults"]["models"]["other/model"].is_object());
    }

    #[test]
    fn repeated_saves_preserve_first_backup_and_last_selected_model() {
        for id in ["opencode", "kimi_code", "openclaw", "codebuddy", "gemini_cli", "zcode", "deepseek_harness"] {
            let dir = fixture();
            let path = config_path(id, dir.path()).unwrap();
            save_at(payload(id), &path).unwrap();
            let original = std::fs::read_to_string(&path).unwrap();
            let mut second = payload(id);
            second.model = "second-model".into();
            save_at(second, &path).unwrap();
            let state = get_at(id, &path).unwrap();
            assert_eq!(state.model, "second-model", "{id}");
            let mut third = payload(id);
            third.revision = Some(state.revision);
            save_at(third, &path).unwrap();
            let mut backup = path.as_os_str().to_os_string(); backup.push(".ai-helper-before-sync.bak");
            assert_eq!(std::fs::read_to_string(backup).unwrap(), original, "{id}");
        }
    }
}
