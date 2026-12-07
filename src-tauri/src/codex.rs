use crate::error::AppError;
use std::path::PathBuf;
use toml_edit::DocumentMut;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct CodexConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub config_exists: bool,
    pub config_path: String,
    pub is_installed: bool,
    pub app_path: Option<String>,
}

pub fn codex_config_path() -> Result<PathBuf, AppError> {
    if let Some(home) = std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(home).join("config.toml"));
    }
    let home = dirs::home_dir()
        .ok_or_else(|| AppError::ConfigNotFound("无法获取用户主目录".to_string()))?;
    Ok(home.join(".codex").join("config.toml"))
}

fn parse_codex_content(
    content: &str,
    config_path: &str,
    config_exists: bool,
    api_key: String,
    is_installed: bool,
    app_path: Option<String>,
) -> CodexConfig {
    let mut base_url = String::new();
    let mut model = String::new();

    if config_exists {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            if let Ok(doc) = trimmed.parse::<DocumentMut>() {
                if let Some(m) = doc.get("model").and_then(|v| v.as_str()) {
                    model = m.to_string();
                } else if let Some(profiles) = doc.get("profiles") {
                    if let Some(thirdparty) = profiles.get("thirdparty") {
                        if let Some(m) = thirdparty.get("model").and_then(|v| v.as_str()) {
                            model = m.to_string();
                        }
                    }
                }

                if let Some(providers) = doc.get("model_providers") {
                    let route = doc.get("model_provider").and_then(|v| v.as_str()).unwrap_or("custom");
                    if let Some(custom) = providers.get(route) {
                        if let Some(url_item) = custom.get("base_url") {
                            if let Some(url_str) = url_item.as_str() {
                                let trimmed_url = url_str.trim_end_matches('/');
                                let stripped =
                                    trimmed_url.strip_suffix("/v1").unwrap_or(trimmed_url);
                                if !stripped.is_empty() {
                                    base_url = format!("{}/", stripped);
                                }
                            }
                        }
                    }
                }
            } else {
                eprintln!(
                    "警告: 配置文件 {} 格式非有效 TOML，使用默认配置载荷",
                    config_path
                );
            }
        }
    }

    CodexConfig {
        base_url,
        api_key,
        model,
        config_exists,
        config_path: config_path.to_string(),
        is_installed,
        app_path,
    }
}

pub fn get_codex_config() -> Result<CodexConfig, AppError> {
    let path = codex_config_path()?;
    let config_exists = path.exists();

    // 检查本地是否已安装 Codex CLI 或 ChatGPT 桌面客户端，或已保存自定义路径
    let codex_cli = crate::app_paths::detect_codex_cli_path();
    let chatgpt_client = crate::app_paths::detect_chatgpt_client_path();
    let saved_paths = crate::app_paths::load_app_paths();

    let has_saved_path = saved_paths
        .codex_cli_path
        .as_deref()
        .is_some_and(|p| !p.is_empty() && std::path::Path::new(p).exists())
        || saved_paths
            .chatgpt_client_path
            .as_deref()
            .is_some_and(|p| !p.is_empty() && std::path::Path::new(p).exists());

    let is_installed = config_exists || codex_cli.exists || chatgpt_client.exists || has_saved_path;

    let app_path = if codex_cli.exists {
        Some(codex_cli.path)
    } else if chatgpt_client.exists {
        Some(chatgpt_client.path)
    } else if has_saved_path {
        saved_paths
            .codex_cli_path
            .or(saved_paths.chatgpt_client_path)
    } else {
        None
    };

    // 仅当配置文件真实存在或应用已确认安装时才提供有效路径，避免未安装时误导呈现虚假路径
    let config_path = if config_exists || is_installed {
        path.display().to_string()
    } else {
        String::new()
    };

    let content = if config_exists {
        std::fs::read_to_string(&path)?
    } else {
        String::new()
    };

    #[cfg(not(target_os = "macos"))]
    let api_key = read_registry_env("CUSTOM_OPENAI_API_KEY").unwrap_or_default();
    #[cfg(target_os = "macos")]
    let api_key = match crate::tool_config_io::read(&path.with_file_name("auth.json")).map_err(AppError::Other)? {
        Some(raw) => serde_json::from_str::<serde_json::Value>(&raw).ok()
            .and_then(|value| value.get("OPENAI_API_KEY")?.as_str().map(str::to_owned)).unwrap_or_default(),
        None => String::new(),
    };
    Ok(parse_codex_content(
        &content,
        &config_path,
        config_exists,
        api_key,
        is_installed,
        app_path,
    ))
}

pub fn prepare_codex_doc(base_url: &str, model: Option<&str>) -> DocumentMut {
    let mut doc = DocumentMut::new();

    let model_str = model.unwrap_or("").trim();
    if !model_str.is_empty() {
        doc["model"] = toml_edit::value(model_str);
    }

    doc["model_provider"] = toml_edit::value("custom");

    let mut custom_table = toml_edit::Table::new();
    custom_table["name"] = toml_edit::value("Custom");
    custom_table["base_url"] = toml_edit::value(base_url);
    custom_table["api"] = toml_edit::value("openai-responses");
    custom_table["env_key"] = toml_edit::value("CUSTOM_OPENAI_API_KEY");

    let mut providers_table = toml_edit::Table::new();
    providers_table["custom"] = toml_edit::Item::Table(custom_table);

    doc["model_providers"] = toml_edit::Item::Table(providers_table);

    doc
}

pub fn set_codex_config(
    url: String,
    api_key: String,
    model: Option<String>,
) -> Result<(), AppError> {
    set_codex_options(url,api_key,model,Default::default())
}
pub fn set_codex_options(url:String,api_key:String,model:Option<String>,options:crate::codex_overrides::Overrides)->Result<(),AppError>{
    set_codex_with_globals(url, api_key, model, options, None)
}

pub(crate) fn set_codex_with_globals(
    url: String,
    api_key: String,
    model: Option<String>,
    options: crate::codex_overrides::Overrides,
    globals: Option<crate::tool_config_io::Change>,
) -> Result<(), AppError> {
    let path = codex_config_path()?;
    let normalized = url.trim_end_matches('/');
    let base_url = format!("{}/v1", normalized);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let (original, basis) = match globals {
        Some(change) if change.path == path => (change.original, change.next),
        Some(_) => return Err(AppError::Other("file_changed".into())),
        None => {
            let original = crate::tool_config_io::read(&path).map_err(AppError::Other)?;
            let basis = original.clone().unwrap_or_default();
            (original, basis)
        }
    };
    let mut doc = merge_provider(&basis, &base_url, model.as_deref())?;
    let previous=read_profile_overrides(original.as_deref().unwrap_or(""))?;
    let next=crate::codex_overrides::merge(&mut doc,Some(&previous),&options).map_err(AppError::Other)?;
    let content=write_profile_overrides(doc.to_string(),&next);
    let change = crate::tool_config_io::Change { path, original, next: content };
    #[cfg(target_os = "macos")]
    {
        let auth_path = change.path.with_file_name("auth.json");
        let original = crate::tool_config_io::read(&auth_path).map_err(AppError::Other)?;
        let next = api_key_auth(original.as_deref(), &api_key)?;
        crate::tool_config_io::commit(&[change, crate::tool_config_io::Change {path:auth_path, original, next}]).map_err(AppError::Other)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let old_key = read_registry_env("CUSTOM_OPENAI_API_KEY")?;
        write_registry_env("CUSTOM_OPENAI_API_KEY", &api_key)?;
        if let Err(e) = crate::tool_config_io::commit(&[change]) {
            write_registry_env("CUSTOM_OPENAI_API_KEY", &old_key)?;
            return Err(AppError::Other(e));
        }
        Ok(())
    }
}

#[cfg(any(test, target_os="macos"))]
fn api_key_auth(original:Option<&str>,key:&str)->Result<String,AppError>{
    let mut auth:serde_json::Value=serde_json::from_str(original.unwrap_or("{}")).map_err(|_|AppError::Other("auth_managed".into()))?;
    let obj=auth.as_object_mut().ok_or_else(||AppError::Other("auth_managed".into()))?;
    if obj.iter().any(|(k,v)|match k.as_str() {
        "OPENAI_API_KEY" => !v.is_string() && !v.is_null(),
        "auth_mode" => v.as_str()!=Some("apikey"),
        _ => true,
    }) {return Err(AppError::Other("auth_managed".into()));}
    obj.insert("OPENAI_API_KEY".into(),serde_json::json!(key));
    serde_json::to_string_pretty(&auth).map_err(|_|AppError::Other("save_failed".into()))
}

const OVERRIDES_MARKER:&str="# ai-helper-provider-options: ";
fn read_profile_overrides(content:&str)->Result<String,AppError>{
    if let Some(line)=content.lines().next(){
        if let Some(value)=line.strip_prefix(OVERRIDES_MARKER){
            serde_json::from_str::<serde_json::Value>(value).map_err(|_|AppError::Toml("Invalid AI-Helper provider options".into()))?;
            return Ok(value.to_owned());
        }
    }
    Ok("{}".into())
}
fn write_profile_overrides(content:String,options:&str)->String{
    // Only our leading comment is metadata. Similar text inside a multiline TOML string is user data.
    let body=if content.starts_with(OVERRIDES_MARKER){
        content.split_once('\n').map_or("",|(_,rest)|rest)
    }else{&content};
    if options=="{}" {body.to_owned()} else {format!("{OVERRIDES_MARKER}{options}\n{body}")}
}

fn merge_provider(content: &str, base: &str, model: Option<&str>) -> Result<DocumentMut, AppError> {
    let mut doc = content.parse::<DocumentMut>().map_err(|_| AppError::Toml("Invalid config.toml".into()))?;
    let next = prepare_codex_doc(base, model);
    if let Some(m) = next.get("model") { doc["model"] = m.clone(); }
    doc["model_provider"] = next["model_provider"].clone();
    let table = doc.as_table_mut().entry("model_providers").or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
    let providers = table.as_table_like_mut().ok_or_else(|| AppError::Toml("Invalid model_providers".into()))?;
    let mut provider = next["model_providers"]["custom"].clone();
    provider.as_table_mut().unwrap().remove("api");
    provider["wire_api"] = toml_edit::value("responses");
    #[cfg(target_os="macos")]
    {
        provider.as_table_mut().unwrap().remove("env_key");
        provider["requires_openai_auth"] = toml_edit::value(true);
    }
    providers.insert("custom", provider);
    Ok(doc)
}

#[test]
fn switching_keeps_unrelated_codex_settings() {
    let doc = merge_provider("[mcp_servers.sample]\ncommand='demo'\n[model_providers.other]\nname='other'\n", "https://example.test/v1", Some("fixture")).unwrap();
    assert_eq!(doc["mcp_servers"]["sample"]["command"].as_str(), Some("demo"));
    assert_eq!(doc["model_providers"]["other"]["name"].as_str(), Some("other"));
    assert_eq!(doc["model_providers"]["custom"]["wire_api"].as_str(), Some("responses"));
    assert!(merge_provider("model_providers=false", "", None).is_err());
}

#[test]
fn provider_options_live_in_the_existing_codex_file(){
    let mut content=write_profile_overrides("model = 'base'\n".into(),r#"{"model_reasoning_effort":{"applied":"high","base":"low"}}"#);
    assert!(content.contains("model = 'base'"));
    assert!(content.contains(OVERRIDES_MARKER));
    assert_eq!(read_profile_overrides(&content).unwrap(),r#"{"model_reasoning_effort":{"applied":"high","base":"low"}}"#);
    content=write_profile_overrides(content,"{}");
    assert!(!content.contains(OVERRIDES_MARKER));
}

#[cfg(target_os = "windows")]
fn read_registry_env(name: &str) -> Result<String, AppError> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu
        .open_subkey("Environment")
        .map_err(|e| AppError::Registry(e.to_string()))?;
    Ok(env.get_value(name).unwrap_or_default())
}

#[cfg(not(target_os = "windows"))]
fn read_registry_env(name: &str) -> Result<String, AppError> {
    Ok(std::env::var(name).unwrap_or_default())
}

#[cfg(target_os = "windows")]
fn write_registry_env(name: &str, value: &str) -> Result<(), AppError> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (env, _) = hkcu
        .create_subkey("Environment")
        .map_err(|e| AppError::Registry(e.to_string()))?;
    env.set_value(name, &value.to_string())
        .map_err(|e| AppError::Registry(e.to_string()))?;
    std::env::set_var(name, value);
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn write_registry_env(name: &str, value: &str) -> Result<(), AppError> {
    std::env::set_var(name, value);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mac_api_key_auth_replaces_key_and_preserves_oauth() {
        let next=api_key_auth(Some(r#"{"auth_mode":"apikey","OPENAI_API_KEY":"fixture-a"}"#),"fixture-b").unwrap();
        let saved:serde_json::Value=serde_json::from_str(&next).unwrap();
        assert_eq!(saved["auth_mode"],"apikey");
        assert_eq!(saved["OPENAI_API_KEY"],"fixture-b");
        assert!(api_key_auth(Some(r#"{"tokens":{"access_token":"fixture"},"auth_mode":"chatgpt"}"#),"fixture-b").is_err());
        assert!(api_key_auth(Some("invalid"),"fixture-b").is_err());
    }

    #[test]
    fn test_parse_codex_content_empty_string() {
        let cfg = parse_codex_content(
            "",
            "C:/path/config.toml",
            true,
            "test-key".to_string(),
            true,
            None,
        );
        assert_eq!(cfg.config_path, "C:/path/config.toml");
        assert!(cfg.config_exists);
        assert!(cfg.is_installed);
        assert_eq!(cfg.base_url, "");
        assert_eq!(cfg.api_key, "test-key");
        assert_eq!(cfg.model, "");
    }

    #[test]
    fn test_parse_codex_content_whitespace_only() {
        let cfg = parse_codex_content(
            "   \r\n\t  ",
            "C:/path/config.toml",
            true,
            "".to_string(),
            true,
            None,
        );
        assert_eq!(cfg.config_path, "C:/path/config.toml");
        assert!(cfg.config_exists);
        assert_eq!(cfg.base_url, "");
        assert_eq!(cfg.api_key, "");
        assert_eq!(cfg.model, "");
    }

    #[test]
    fn test_parse_codex_content_malformed_toml() {
        let cfg = parse_codex_content(
            "[invalid toml syntax",
            "C:/path/config.toml",
            true,
            "".to_string(),
            true,
            None,
        );
        assert_eq!(cfg.config_path, "C:/path/config.toml");
        assert!(cfg.config_exists);
        assert_eq!(cfg.base_url, "");
        assert_eq!(cfg.model, "");
    }

    #[test]
    fn test_parse_codex_content_valid_toml() {
        let raw = r#"
model = "o3-mini"

[model_providers.custom]
name = "Custom"
base_url = "https://api.openai.com/v1"
"#;
        let cfg = parse_codex_content(
            raw,
            "C:/path/config.toml",
            true,
            "test-key".to_string(),
            true,
            None,
        );
        assert_eq!(cfg.model, "o3-mini");
        assert_eq!(cfg.base_url, "https://api.openai.com/");
        assert_eq!(cfg.api_key, "test-key");
    }

    #[test]
    fn test_prepare_codex_doc_with_model() {
        let doc = prepare_codex_doc("https://api.example.com/v1", Some("o1"));
        assert_eq!(doc["model"].as_str(), Some("o1"));
        assert_eq!(doc["model_provider"].as_str(), Some("custom"));
        assert_eq!(
            doc["model_providers"]["custom"]["base_url"].as_str(),
            Some("https://api.example.com/v1")
        );
        assert_eq!(
            doc["model_providers"]["custom"]["api"].as_str(),
            Some("openai-responses")
        );
        assert_eq!(
            doc["model_providers"]["custom"]["env_key"].as_str(),
            Some("CUSTOM_OPENAI_API_KEY")
        );
    }

    #[test]
    fn test_prepare_codex_doc_without_model() {
        let doc = prepare_codex_doc("https://api.example.com/v1", None);
        assert!(doc.get("model").is_none());
        assert_eq!(doc["model_provider"].as_str(), Some("custom"));
        assert_eq!(
            doc["model_providers"]["custom"]["base_url"].as_str(),
            Some("https://api.example.com/v1")
        );
    }
}
