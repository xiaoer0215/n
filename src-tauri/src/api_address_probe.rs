use serde::Serialize;
use std::time::Duration;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiAddressProbe {
    pub status_code: Option<u16>,
    pub latency_ms: u64,
    pub reachable: bool,
    pub redirected: bool,
}

fn model_list_url(raw: &str) -> Result<reqwest::Url, String> {
    let mut url = reqwest::Url::parse(raw.trim()).map_err(|_| "invalid_url")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path().split('/').any(|part| matches!(part, "auth" | "oauth"))
    {
        return Err("invalid_url".into());
    }
    let path = url.path().trim_end_matches('/');
    let path = if path.ends_with("/v1") {
        format!("{path}/models")
    } else {
        format!("{path}/v1/models")
    };
    url.set_path(&path);
    Ok(url)
}

#[tauri::command]
pub async fn measure_api_address(address: String) -> Result<ApiAddressProbe, String> {
    let url = model_list_url(&address)?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| "client_error")?;
    let started = std::time::Instant::now();
    // A fresh reqwest client has no cookie jar; this request deliberately carries no credentials.
    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match response {
        Ok(response) => {
            let status = response.status().as_u16();
            Ok(ApiAddressProbe {
                status_code: Some(status),
                latency_ms,
                reachable: status < 500 && !(300..400).contains(&status),
                redirected: (300..400).contains(&status),
            })
        }
        Err(error) if error.is_timeout() => Ok(ApiAddressProbe {
            status_code: None,
            latency_ms,
            reachable: false,
            redirected: false,
        }),
        Err(_) => Err("network".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_targets_models_without_retaining_query_or_inline_credentials() {
        assert_eq!(
            model_list_url("https://api.example.test/v1/").unwrap().as_str(),
            "https://api.example.test/v1/models"
        );
        assert_eq!(
            model_list_url("https://api.example.test/gateway").unwrap().as_str(),
            "https://api.example.test/gateway/v1/models"
        );
        for raw in [
            "http://api.example.test",
            "https://user:key@api.example.test",
            "https://api.example.test?key=secret",
            "https://api.example.test/oauth",
        ] {
            assert!(model_list_url(raw).is_err());
        }
    }
}
