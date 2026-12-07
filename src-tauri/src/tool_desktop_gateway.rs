//! Native 3P config contract: CC Switch `claude_desktop_config.rs` (dc5145da).
//! Use a separate AI-Helper profile; never edit the currently selected foreign profile.
use crate::tool_config_io::Change;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PROFILE_ID: &str = "11e7eb09-ee27-4809-a83b-af456af057d7";
const PROFILE_FILE: &str = "11e7eb09-ee27-4809-a83b-af456af057d7.json";
const CONFIG: &str = "claude_desktop_config.json";
type Snapshot = [(PathBuf, Option<String>)];

#[cfg(any(windows, test))]
fn windows_root(local: &Path) -> Result<PathBuf, String> {
    let mut candidates = vec![local.to_owned()];
    // Outside the MSIX container, the redirected copy is visible under LocalCache.
    let cache = local.join("Packages/Claude_pzs8sxrjxfjjc/LocalCache");
    candidates.extend([cache.join("Roaming"), cache.join("Local")]);
    let has_state = |root: &PathBuf| {
        root.join("Claude").join(CONFIG).exists()
            || root.join("Claude-3p").join(CONFIG).exists()
            || root.join("Claude-3p/configLibrary/_meta.json").exists()
    };
    let mut active: Vec<_> = candidates.iter().filter(|root| has_state(root)).collect();
    if active.is_empty() {
        active.extend(candidates.iter().filter(|root| root.join("Claude-3p").is_dir() || root.join("Claude").is_dir()));
    }
    match active.as_slice() {
        [] => Ok(local.to_owned()),
        [root] => Ok((*root).clone()),
        _ => Err("检测到多份 Claude Desktop 用户目录，请先确认实际使用的配置再保存".into()),
    }
}

pub(crate) fn paths(home: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)]
    let root = {
        let local = (dirs::home_dir().as_deref() == Some(home))
            .then(|| std::env::var_os("LOCALAPPDATA")).flatten()
            .filter(|v| !v.is_empty()).map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Local"));
        windows_root(&local)?
    };
    #[cfg(target_os = "macos")]
    let root = home.join("Library/Application Support");
    #[cfg(not(any(windows, target_os = "macos")))]
    let root = (dirs::home_dir().as_deref() == Some(home))
        .then(|| std::env::var_os("XDG_CONFIG_HOME")).flatten().map(PathBuf::from)
        .filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    Ok(root.join("Claude-3p/configLibrary").join(PROFILE_FILE))
}

pub(crate) fn companions(profile: &Path) -> Result<Vec<PathBuf>, String> {
    let library = profile.parent().ok_or("Claude Desktop profile 路径无效")?;
    let third = library.parent().ok_or("缺少 Claude-3p 目录")?;
    let root = third.parent().ok_or("缺少 Claude Desktop 配置根目录")?;
    if !profile.ends_with(Path::new("Claude-3p/configLibrary").join(PROFILE_FILE)) {
        return Err("拒绝改写非 AI-Helper 的 Claude Desktop profile".into());
    }
    Ok(vec![library.join("_meta.json"), third.join(CONFIG), root.join("Claude").join(CONFIG)])
}

fn object(raw: Option<&str>) -> Result<Value, String> {
    let Some(raw) = raw else { return Ok(json!({})); };
    serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')).ok().filter(Value::is_object)
        .ok_or_else(|| "Claude Desktop 配置不是有效 JSON 对象，未修改任何文件".into())
}

fn documents(files: &Snapshot) -> Result<Vec<Value>, String> {
    if files.len() != 4 || !companions(&files[0].0)?.iter().eq(files[1..].iter().map(|(p, _)| p)) {
        return Err("Claude Desktop 配置快照不完整".into());
    }
    let docs = files.iter().map(|(_,raw)| object(raw.as_deref())).collect::<Result<Vec<_>,_>>()?;
    if docs[1].get("entries").is_some_and(|v| !v.is_array()) {
        return Err("Claude Desktop entries 必须为数组".into());
    }
    if docs[0].get("inferenceModels").is_some_and(|v| !v.is_array()) {
        return Err("Claude Desktop inferenceModels 必须为数组".into());
    }
    Ok(docs)
}

fn model_name(model: &Value) -> Option<&str> {
    model.as_str().or_else(|| model.get("name").and_then(Value::as_str))
}

pub(crate) fn read(files: &Snapshot) -> Result<(String, String, bool), String> {
    let docs = documents(files)?;
    let profile = &docs[0];
    Ok((
        profile["inferenceGatewayBaseUrl"].as_str().unwrap_or_default().to_owned(),
        profile["inferenceModels"].get(0).and_then(model_name).unwrap_or_default().to_owned(),
        !key(files[0].1.as_deref())?.is_empty(),
    ))
}

pub(crate) fn key(profile: Option<&str>) -> Result<String, String> {
    Ok(object(profile)?["inferenceGatewayApiKey"].as_str().unwrap_or_default().trim().to_owned())
}

fn normalize_base(raw: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(raw.trim()).map_err(|_| "Claude Desktop 需要 Anthropic 网关地址")?;
    let path = url.path().trim_end_matches('/');
    if !matches!(url.scheme(), "https"|"http") || url.host().is_none()
        || !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some()
        || ["/messages","/chat/completions","/responses","/models"].iter().any(|tail| path.ends_with(tail)) {
        return Err("请填写 Anthropic Messages 网关基础地址，而不是完整请求端点".into());
    }
    Ok(url.as_str().trim_end_matches('/').strip_suffix("/v1")
        .unwrap_or_else(|| url.as_str().trim_end_matches('/')).to_owned())
}

fn valid_model(name: &str) -> bool {
    let model = name.to_ascii_lowercase();
    let route = model.strip_prefix("anthropic/").unwrap_or(&model);
    ["claude-opus-", "claude-sonnet-", "claude-haiku-", "claude-fable-"].iter()
        .any(|role| route.strip_prefix(role).is_some_and(|id|
            !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'.'|b'-'|b'_'))))
}

pub(crate) fn patch(files: &Snapshot, base_url: &str, api_key: &str, model: &str) -> Result<Vec<Change>, String> {
    let original = documents(files)?;
    let mut docs = original.clone();
    let profile = &mut docs[0];
    let base = normalize_base(base_url)?;
    let mut token = api_key.trim().to_owned();
    if token.is_empty() {
        if profile["inferenceGatewayBaseUrl"].as_str().and_then(|s| normalize_base(s).ok()).as_ref() != Some(&base) {
            return Err("首次配置或更换 Claude Desktop 网关时必须填写 Bearer Token".into());
        }
        token = key(files[0].1.as_deref())?;
    }
    if token.is_empty() || token.chars().any(char::is_control) {
        return Err("Claude Desktop 需要有效的 Bearer Token".into());
    }
    profile["inferenceGatewayBaseUrl"] = json!(base);
    profile["inferenceGatewayApiKey"] = json!(token);
    profile["inferenceGatewayAuthScheme"] = json!("bearer");
    profile["inferenceProvider"] = json!("gateway");
    // Do not change egress, chooser or other enterprise policy settings to activate a gateway.
    let name = model.trim();
    if !name.is_empty() {
        if !valid_model(name) { return Err("Claude Desktop 直连只支持 Claude 角色模型名，不支持模型映射或 [1M] 后缀".into()); }
        let models = profile.as_object_mut().unwrap().entry("inferenceModels").or_insert_with(|| json!([])).as_array_mut().unwrap();
        let selected = models.iter().position(|m| model_name(m) == Some(name))
            .map(|i| models.remove(i)).unwrap_or_else(|| json!(name));
        models.insert(0, selected);
    }
    if let Some(items) = profile["inferenceModels"].as_array() {
        if items.len() > 200 || !items.iter().all(|item| model_name(item).is_some_and(valid_model)) {
            return Err("Claude Desktop 模型列表包含不支持的模型，或超过 200 个".into());
        }
    }
    let entries = docs[1].as_object_mut().unwrap().entry("entries").or_insert_with(|| json!([])).as_array_mut().unwrap();
    if !entries.iter().any(|e| e["id"].as_str() == Some(PROFILE_ID)) {
        entries.push(json!({"id":PROFILE_ID,"name":"AI-Helper"}));
    }
    docs[1]["appliedId"] = json!(PROFILE_ID);
    docs[2]["deploymentMode"] = json!("3p");
    docs[3]["deploymentMode"] = json!("3p");
    files.iter().zip(docs).zip(original).filter(|((_,next),old)| next != old)
        .map(|(((path,raw),next),_)| Ok(Change { path: path.clone(), original: raw.clone(), next: format!("{}\n", serde_json::to_string_pretty(&next).map_err(|_|"无法序列化 Claude Desktop 配置")?) })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snapshot(profile: &Path) -> Vec<(PathBuf, Option<String>)> {
        std::iter::once(profile.to_owned()).chain(companions(profile).unwrap())
            .map(|p| { let data = crate::tool_config_io::read(&p).unwrap(); (p, data) }).collect()
    }

    fn fixture() -> tempfile::TempDir {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tool-fixtures");
        std::fs::create_dir_all(&base).unwrap();
        tempfile::tempdir_in(base).unwrap()
    }

    #[test]
    fn gateway_activation_preserves_other_profiles_settings_and_model_options() {
        let dir = fixture();
        let profile = dir.path().join("Claude-3p/configLibrary").join(PROFILE_FILE);
        let mut files = snapshot(&profile);
        let initial = [
            json!({"inferenceModels":[{"name":"claude-haiku-4-5","supports1m":true}],"userPolicy":7}),
            json!({"appliedId":"official","entries":[{"id":"official","name":"Work","extra":1}],"ui":"saved"}),
            json!({"deploymentMode":"1p","preferences":{"locale":"zh-CN"}}),
            json!({"deploymentMode":"1p","mcpServers":{"local":{}}}),
        ];
        for ((path, original), raw) in files.iter_mut().zip(&initial) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let data = raw.to_string();
            std::fs::write(path, &data).unwrap();
            *original = Some(data);
        }
        let changes = patch(&files, "https://gateway.test/anthropic/v1/", "fixture-token", "claude-sonnet-4-6").unwrap();
        crate::tool_config_io::commit(&changes).unwrap();
        let after = snapshot(&profile);
        let docs: Vec<serde_json::Value> = after.iter().map(|(_,s)| serde_json::from_str(s.as_ref().unwrap()).unwrap()).collect();
        assert_eq!(docs[0]["inferenceProvider"], "gateway");
        assert_eq!(docs[0]["inferenceGatewayAuthScheme"], "bearer");
        assert_eq!(docs[0]["inferenceModels"][1], initial[0]["inferenceModels"][0]);
        assert_eq!(docs[0]["userPolicy"], 7);
        assert_eq!(docs[1]["appliedId"], PROFILE_ID);
        assert_eq!(docs[1]["entries"][0], initial[1]["entries"][0]);
        assert_eq!(docs[1]["ui"], "saved");
        assert_eq!(docs[2]["preferences"], initial[2]["preferences"]);
        assert_eq!(docs[3]["mcpServers"], initial[3]["mcpServers"]);
        assert!(docs[2..].iter().all(|d| d["deploymentMode"] == "3p"));
        assert_eq!(read(&after).unwrap(), ("https://gateway.test/anthropic".into(), "claude-sonnet-4-6".into(), true));
        assert_eq!(key(after[0].1.as_deref()).unwrap(), "fixture-token");
        assert!(patch(&after,"https://gateway.test/anthropic","","claude-sonnet-4-6").unwrap().is_empty());
        assert!(patch(&after,"https://different.test/","","claude-sonnet-4-6").is_err());
    }

    #[test]
    fn invalid_files_inputs_and_absent_token_do_not_produce_changes() {
        let dir = fixture();
        let profile = dir.path().join("Claude-3p/configLibrary").join(PROFILE_FILE);
        let mut files = snapshot(&profile);
        assert!(patch(&files, "https://gateway.test", "", "claude-sonnet-4-6").is_err());
        for model in ["gpt-5", "claude-sonnet-", "claude-opus-4[1M]"] {
            assert!(patch(&files, "https://gateway.test", "key", model).is_err());
        }
        assert!(patch(&files, "https://gateway.test/v1/messages", "key", "").is_err());
        files[1].1 = Some(r#"{"entries":{}}"#.into());
        assert!(patch(&files, "https://gateway.test", "key", "").is_err());
        files[1].1 = None;
        files[2].1 = Some("".into());
        assert!(patch(&files, "https://gateway.test", "key", "").is_err());
        assert!(!profile.exists());
    }

    #[test]
    fn windows_path_uses_only_observed_package_roots() {
        let dir = fixture();
        let local = dir.path();
        assert_eq!(windows_root(local).unwrap(), local);
        let packaged = local.join("Packages/Claude_pzs8sxrjxfjjc/LocalCache/Roaming");
        std::fs::create_dir_all(packaged.join("Claude")).unwrap();
        std::fs::write(packaged.join("Claude/claude_desktop_config.json"), "{}").unwrap();
        assert_eq!(windows_root(local).unwrap(), packaged);
        std::fs::create_dir_all(local.join("Claude-3p/configLibrary")).unwrap();
        std::fs::write(local.join("Claude-3p/configLibrary/_meta.json"), "{}").unwrap();
        assert!(windows_root(local).is_err());
    }
}
