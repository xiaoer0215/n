use serde::Serialize;
use std::sync::{atomic::{AtomicU32, Ordering}, Mutex};
use tauri::{Emitter, Manager};

#[derive(Clone)]
struct Pending {
    explicit_source: bool,
    locale: Option<String>,
    request_id: u32,
    tool_id: String,
    name: String,
    site_url: String,
    base_url: String,
    api_key: String,
    model: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    explicit_source: bool,
    locale: Option<String>,
    request_id: u32,
    tool_id: String,
    name: String,
    site_url: String,
    base_url: String,
    model: String,
    api_key_present: bool,
}

pub struct PendingState(Mutex<Result<Option<Pending>, String>>, tokio::sync::Mutex<()>);

impl Default for PendingState {
    fn default() -> Self {
        Self(Mutex::new(Ok(None)), tokio::sync::Mutex::new(()))
    }
}

fn parse(raw: &str) -> Result<Pending, String> {
    let url = reqwest::Url::parse(raw).map_err(|_| "导入链接无效")?;
    if url.scheme() != "ai-helper" || url.host_str() != Some("v1") || url.path() != "/import"
        || url.username() != "" || url.password().is_some() || url.fragment().is_some() {
        return Err("不是有效的 AI Helper 导入链接".into());
    }
    let pairs = url.query_pairs().collect::<std::collections::HashMap<_,_>>();
    let one = |key: &str| pairs.get(key).map(|s| s.as_ref()).unwrap_or("");
    if one("resource") != "provider" { return Err("不支持的导入资源".into()); }
    let tool_id = one("tool").to_owned();
    if !matches!(tool_id.as_str(), "claude_code" | "codex" | "gemini_cli") {
        return Err("此工具暂不支持网站一键导入".into());
    }
    let name = one("name").trim();
    let site_value = pairs.get("siteUrl").map(|v| v.trim()).unwrap_or(crate::auth::BASE_URL);
    let site = reqwest::Url::parse(site_value).map_err(|_| "网站地址无效")?;
    let loopback_http = site.scheme() == "http" && site.host_str().is_some_and(|host| {
        host == "localhost" || host.trim_matches(&['[', ']'][..])
            .parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
    });
    if !(site.scheme() == "https" || loopback_http) || site.host_str().is_none() || !site.username().is_empty()
        || site.password().is_some() || site.query().is_some() || site.fragment().is_some()
        || !matches!(site.path(), "" | "/") {
        return Err("网站地址必须是 HTTPS 域名".into());
    }
    let model = one("model").trim();
    let api_key = one("apiKey").trim();
    if pairs.len() != 6 + usize::from(pairs.contains_key("siteUrl")) + usize::from(pairs.contains_key("locale")) || url.query_pairs().count() != pairs.len() {
        return Err("导入链接包含未知或重复参数".into());
    }
    let base = reqwest::Url::parse(one("endpoint").trim()).map_err(|_| "API 地址无效")?;
    if base.scheme() != "https" || base.host_str().is_none()
        || !base.username().is_empty() || base.password().is_some() || base.query().is_some() || base.fragment().is_some() {
        return Err("网站导入地址格式无效".into());
    }
    if name.is_empty() || name.len() > 100 || name.chars().any(char::is_control)
        || model.is_empty() || model.len() > 256 || model.chars().any(char::is_control)
        || api_key.is_empty() || api_key.len() > 4096 || api_key.chars().any(char::is_control) {
        return Err("导入内容缺少名称、模型或有效 API Key".into());
    }
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let locale = pairs.get("locale").filter(|v| v.len() <= 48 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).map(|v| v.to_string());
    Ok(Pending { explicit_source: pairs.contains_key("siteUrl"), locale, request_id: NEXT.fetch_add(1, Ordering::Relaxed), tool_id, name: name.into(), site_url: site.origin().ascii_serialization(), base_url: base.to_string().trim_end_matches('/').into(), api_key: api_key.into(), model: model.into() })
}

pub fn receive(app: &tauri::AppHandle, raw: &str) -> Result<(), String> {
    let state = app.try_state::<PendingState>().ok_or("导入任务状态异常")?;
    *state.0.lock().map_err(|_| "导入任务状态异常")? = parse(raw).map(Some);
    app.emit("website-import-pending", ()).map_err(|_| "无法打开导入确认页".into())
}

#[tauri::command]
pub fn get_pending_website_import(state: tauri::State<'_, PendingState>) -> Result<Option<Preview>, String> {
    let pending = state.0.lock().map_err(|_| "导入任务状态异常")?;
    Ok(pending.as_ref().map_err(Clone::clone)?.as_ref().map(|p| Preview {
        locale: p.locale.clone(), explicit_source: p.explicit_source,
        request_id: p.request_id, tool_id: p.tool_id.clone(), name: p.name.clone(),
        site_url: p.site_url.clone(), base_url: p.base_url.clone(), model: p.model.clone(),
        api_key_present: !p.api_key.is_empty(),
    }))
}

#[tauri::command]
pub async fn complete_pending_website_import(state: tauri::State<'_, PendingState>, request_id: u32) -> Result<(), String> {
    let mut pending = state.0.lock().map_err(|_| "导入任务状态异常")?;
    if matches!(pending.as_ref(), Ok(Some(p)) if p.request_id == request_id) { *pending = Ok(None); }
    Ok(())
}

#[tauri::command]
pub async fn confirm_website_import(state: tauri::State<'_, PendingState>, request_id: u32) -> Result<bool, String> {
    let _confirming = state.1.try_lock().map_err(|_| "正在确认其他导入")?;
    let value = state.0.lock().map_err(|_| "导入任务状态异常")?.as_ref().map_err(Clone::clone)?.as_ref()
        .filter(|p| p.request_id == request_id).cloned().ok_or("导入信息已更新，请重新确认")?;
    if crate::auth::is_current_session_secret(&value.api_key).await {
        return Err("fresh_key_required".into());
    }
    let mut payload = crate::tools::ToolConfigPayload {
        tool_id: value.tool_id.clone(), base_url: value.base_url.clone(),
        api_key: value.api_key.clone(), model: value.model.clone(), revision: None,
        context_window: None,
    };
    if payload.tool_id == "gemini_cli" {
        payload.revision = Some(crate::tools::get_config(&payload.tool_id).map_err(|_| "configuration_unreadable")?.revision);
    }
    let builtin_source = value.site_url == crate::auth::BASE_URL.trim_end_matches('/');
    let brand_api = crate::api_endpoints::is_brand_api(&value.base_url);
    let builtin_route = brand_api || (builtin_source
        && crate::api_endpoints::is_published(&value.base_url).await.unwrap_or(false));
    if builtin_route {
        crate::external_api::builtin_key(&value.api_key)?;
        crate::external_api::remember_site_key(&value.api_key, crate::auth::BASE_URL)?;
        crate::external_api::import_builtin(payload)?;
    } else {
        crate::external_api::import_external_api(payload).await?;
    }
    complete_pending_website_import(state.clone(), request_id).await?;
    Ok(!builtin_route)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn link(extra: &str) -> String {
        format!("ai-helper://v1/import?resource=provider&tool=codex&name=Site&siteUrl=https%3A%2F%2Fcustom.example.test&endpoint=https%3A%2F%2Fapi.example.test&apiKey=sk-fixture&model=gpt-test{extra}")
    }
    #[test]
    fn local_web_preview_accepts_loopback_origins_and_requires_https_api() {
        let from = |site: &str| link("").replace("https%3A%2F%2Fcustom.example.test", site);
        for site in ["http://127.0.0.1:5173", "http://localhost:5173", "http://[::1]:5173"] {
            assert_eq!(parse(&from(site)).unwrap().site_url, site);
        }
        for site in ["http://example.test", "http://localhost.example.test", "http://127.0.0.1:5173/path"] {
            assert!(parse(&from(site)).is_err());
        }
        let insecure_api = from("http://localhost:5173").replace("https%3A%2F%2Fapi.example.test", "http://localhost:8080");
        assert!(parse(&insecure_api).is_err());
    }

    #[test]
    fn accepts_only_supported_well_formed_provider_links() {
        let p = parse(&link("")).unwrap();
        assert!(p.locale.is_none());
        assert_eq!(parse(&link("&locale=zh-TW")).unwrap().locale.as_deref(), Some("zh-TW"));
        assert!(parse(&link("&locale=en&locale=ja")).is_err());
        let legacy = link("").replace("&siteUrl=https%3A%2F%2Fcustom.example.test", "");
        assert!(!parse(&legacy).unwrap().explicit_source);
        assert!(p.explicit_source);
        assert_eq!(parse(&legacy).unwrap().site_url, crate::auth::BASE_URL);
        assert_eq!((p.tool_id.as_str(), p.model.as_str(), p.api_key.as_str()), ("codex", "gpt-test", "sk-fixture"));
        assert!(parse(&link("&resource=mcp")).is_err());
        assert!(parse(&link("&tool=unknown")).is_err());
        assert!(parse(&link("&endpoint=http%3A%2F%2Fapi.example.test%2F%3Fkey%3Dx")).is_err());
        assert!(parse("ccswitch://v1/import?resource=provider").is_err());
    }
}
