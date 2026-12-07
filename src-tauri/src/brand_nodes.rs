use once_cell::sync::Lazy;
use reqwest::Url;
use serde_json::Value;
use std::sync::RwLock;
use std::time::{Duration, Instant};

static NODES: Lazy<RwLock<Option<(Instant, Vec<String>)>>> = Lazy::new(|| RwLock::new(None));
const MAX_AGE: Duration = Duration::from_secs(600);

fn normalize(raw: &str) -> Option<String> {
    let url = Url::parse(raw.trim()).ok()?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    Some(format!("{}/", url.as_str().trim_end_matches('/')))
}

fn parse(value: &Value) -> Vec<String> {
    let decoded;
    let items = if let Some(raw) = value.as_str() {
        decoded = serde_json::from_str::<Value>(raw).unwrap_or_default();
        &decoded
    } else {
        value
    };
    let homepage = format!("{}/", crate::auth::BASE_URL);
    let mut entries: Vec<(String, bool)> = Vec::new();
    for item in items.as_array().into_iter().flatten() {
        let Some(url) = item
            .as_str()
            .or_else(|| item["url"].as_str())
            .and_then(normalize)
        else {
            continue;
        };
        let preferred = item["is_default"].as_bool() == Some(true);
        if let Some(existing) = entries.iter_mut().find(|entry| entry.0 == url) {
            existing.1 |= preferred;
        } else {
            entries.push((url, preferred));
        }
    }
    entries.sort_by_key(|(url, preferred)| (url == &homepage, !preferred));
    entries.into_iter().map(|entry| entry.0).collect()
}

pub fn current() -> Vec<String> {
    NODES
        .read()
        .ok()
        .and_then(|cache| {
            cache
                .as_ref()
                .filter(|(time, _)| time.elapsed() < MAX_AGE)
                .map(|(_, nodes)| nodes.clone())
        })
        .unwrap_or_else(|| vec![format!("{}/", crate::auth::BASE_URL)])
}

pub fn preferred(openai: bool) -> String {
    let root = current()
        .into_iter()
        .next()
        .unwrap_or_else(|| format!("{}/", crate::auth::BASE_URL));
    if openai {
        format!("{}/v1", root.trim_end_matches('/').trim_end_matches("/v1"))
    } else {
        root
    }
}

async fn fetch() -> Option<Vec<String>> {
    // Discovery must never inherit account cookies or authorize a redirect target.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let mut response = client
        .get(format!("{}/api/status", crate::auth::BASE_URL))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 1024 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let data: Value = serde_json::from_slice(&bytes).ok()?;
    if data["success"].as_bool() == Some(false) {
        return None;
    }
    let nodes = parse(&data["data"]["api_endpoints"]);
    Some(if nodes.is_empty() {
        vec![format!("{}/", crate::auth::BASE_URL)]
    } else {
        nodes
    })
}

#[tauri::command]
pub async fn get_brand_nodes() -> Vec<String> {
    if let Some(nodes) = fetch().await {
        if let Ok(mut cache) = NODES.write() {
            *cache = Some((Instant::now(), nodes));
        }
    }
    current()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_gateways_precede_homepage_and_reject_invalid_urls() {
        let raw = serde_json::json!([
            {"url":crate::auth::BASE_URL,"is_default":true},
            "https://backup.example/api", "http://invalid.example",
            "https://u:p@invalid.example", "https://invalid.example/?x=1",
            "https://primary.example", {"url":"https://primary.example/","is_default":true}
        ]);
        let nodes = parse(&Value::String(raw.to_string()));
        assert_eq!(
            nodes,
            vec![
                "https://primary.example/".to_string(),
                "https://backup.example/api/".to_string(),
                format!("{}/", crate::auth::BASE_URL)
            ]
        );
        assert!(parse(&Value::Null).is_empty());
    }
}
