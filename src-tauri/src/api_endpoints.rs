use once_cell::sync::Lazy;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

static CACHE: Lazy<Mutex<Option<(Instant, Vec<String>)>>> = Lazy::new(|| Mutex::new(None));

fn normalize(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.host_str().is_none()
        || (crate::auth::is_site_host(url.host_str())
            && !crate::auth::is_api_host(url.host_str()))
    {
        return None;
    }
    Some(url.to_string().trim_end_matches('/').to_owned())
}

fn parse(value: &Value) -> Vec<String> {
    let decoded;
    let value = if let Some(text) = value.as_str() {
        decoded = serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
        &decoded
    } else {
        value
    };
    let mut endpoints: Vec<(String, bool)> = Vec::new();
    if let Some(items) = value.as_array() {
        for item in items {
            if let Some(url) = item
                .as_str()
                .or_else(|| item.get("url").and_then(Value::as_str))
                .and_then(normalize)
            {
                let is_default =
                    item.get("is_default").and_then(Value::as_bool) == Some(true);
                if let Some(index) = endpoints
                    .iter()
                    .position(|(existing, _)| existing == &url)
                {
                    if is_default {
                        endpoints[index].1 = true;
                    }
                } else {
                    endpoints.push((url, is_default));
                }
            }
        }
    }
    let has_gateway = endpoints.iter().any(|(url, _)| !is_site_homepage(url));
    let preferred = endpoints
        .iter()
        .position(|(url, is_default)| (!has_gateway || !is_site_homepage(url)) && *is_default)
        .or_else(|| {
            endpoints
                .iter()
                .position(|(url, _)| !has_gateway || !is_site_homepage(url))
        });
    if let Some(index) = preferred {
        endpoints.swap(0, index);
    }
    endpoints.into_iter().map(|(url, _)| url).collect()
}

fn is_site_homepage(endpoint: &str) -> bool {
    let Ok(endpoint) = reqwest::Url::parse(endpoint) else {
        return false;
    };
    let Ok(site) = reqwest::Url::parse(crate::auth::BASE_URL) else {
        return false;
    };
    endpoint.origin() == site.origin()
        && endpoint.path().trim_end_matches('/') == site.path().trim_end_matches('/')
}

fn matches(a: &str, b: &str) -> bool {
    let root = |s: &str| s.trim_end_matches('/').trim_end_matches("/v1").to_owned();
    root(a) == root(b)
}

pub async fn published() -> Result<Vec<String>, String> {
    let mut cache = CACHE.lock().await;
    if let Some((at, endpoints)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(60) {
            return Ok(endpoints.clone());
        }
    }
    let status = crate::auth::get_site_status().await?;
    let endpoints = parse(status.extra.get("api_endpoints").unwrap_or(&Value::Null));
    if endpoints.is_empty() {
        return Err("网站尚未配置有效的 API 接入地址，请稍后重试".into());
    }
    *cache = Some((Instant::now(), endpoints.clone()));
    Ok(endpoints)
}

pub async fn is_published(url: &str) -> Result<bool, String> {
    let normalized = normalize(url).ok_or("请选择有效的 API 节点，网站首页不能用于模型调用")?;
    Ok(published().await?.iter().any(|item| matches(item, &normalized)))
}

pub async fn require(url: &str) -> Result<(), String> {
    if is_published(url).await? {
        Ok(())
    } else {
        Err("该地址不在网站发布的 API 节点中，请重新选择节点并保存配置".into())
    }
}

pub fn is_brand_api(url: &str) -> bool {
    normalize_published(url).is_some_and(|endpoint| matches(&endpoint, crate::auth::API_BASE_URL))
}

pub async fn require_builtin(url: &str, key: &str) -> Result<(),String> {
    crate::external_api::builtin_key(key)?;
    if is_brand_api(url) {
        return Ok(());
    }
    require(url).await
}


fn normalize_published(raw: &str) -> Option<String> {
    let url=reqwest::Url::parse(raw.trim()).ok()?;
    if url.scheme()!="https" || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some()
        || url.query().is_some() || url.fragment().is_some() { return None; }
    Some(url.to_string().trim_end_matches('/').into())
}


pub async fn resolve(preferred: &str) -> Result<String, String> {
    let endpoints = published().await?;
    Ok(endpoints
        .iter()
        .find(|item| normalize(preferred).is_some_and(|url| matches(item, &url)))
        .unwrap_or(&endpoints[0])
        .clone())
}

pub async fn validate_workspace(agent: &str) -> Result<(), String> {
    let (url, key) = match agent {
        "codex" => {
            let config = crate::codex::get_codex_config().map_err(|e| e.to_string())?;
            (config.base_url, config.api_key)
        }
        "claude" => {
            let config = crate::claude::get_claude_config().map_err(|e| e.to_string())?;
            (config.base_url, config.api_key)
        }
        "workbuddy" => {
            let config = crate::workbuddy::get_workbuddy_config().map_err(|e| e.to_string())?;
            (config.base_url, config.api_key)
        }
        "acciowork" => {
            let config = crate::accio::config::load_accio_config();
            (config.base_url, config.api_key)
        }
        _ => return Ok(()),
    };
    if key.trim().is_empty() {
        return Ok(());
    }
    crate::external_api::require_saved(&url, &key).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_published_formats_without_homepage_or_credentials() {
        let raw = json!(["https://user:password@api.example.test", "bad", {"url":"https://api.example.test/"}, "https://api.example.test", "https://backup.example.test/v1"]);
        assert_eq!(
            parse(&raw),
            vec!["https://api.example.test", "https://backup.example.test/v1"]
        );
        assert_eq!(parse(&Value::String(raw.to_string())), parse(&raw));
        assert!(parse(&json!({})).is_empty());
        assert!(parse(&json!("invalid")).is_empty());
    }

    #[test]
    fn accepts_brand_api_endpoint_when_it_shares_the_site_host() {
        assert_eq!(
            normalize("https://ne.aineapi.com"),
            Some("https://ne.aineapi.com".to_owned())
        );
    }

    #[test]
    fn prefers_gateway_over_homepage_when_both_are_published() {
        let endpoints = parse(&json!([
            {"url":"https://ne.aineapi.com", "is_default":true},
            {"url":"https://api-backup.example.test", "is_default":false}
        ]));

        assert_eq!(
            endpoints.first().map(String::as_str),
            Some("https://api-backup.example.test")
        );
        assert!(endpoints.contains(&"https://ne.aineapi.com".to_owned()));
    }

    #[test]
    fn only_protocol_suffix_is_equivalent() {
        let list = parse(&json!(["https://one.test", "https://two.test", "https://three.test/v1"]));
        assert!(list.iter().any(|s| matches(s, "https://three.test")));
        assert!(matches(
            "https://api.example.test/",
            "https://api.example.test/v1/"
        ));
        assert!(!matches(
            "https://api.example.test",
            "https://api.example.test/other"
        ));
        assert!(!matches(
            "https://api.example.test",
            "https://api.example.test.evil.test"
        ));
        let site = reqwest::Url::parse(crate::auth::BASE_URL).unwrap();
        let site_v1 = format!("{}/v1", crate::auth::BASE_URL);
        if crate::auth::is_api_host(site.host_str()) {
            assert!(normalize(&site_v1).is_some());
        } else {
            assert!(normalize(&site_v1).is_none());
        }
        assert!(normalize("https://api.example.test?key=secret").is_none());
    }

}
