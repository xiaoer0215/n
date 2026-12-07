use std::time::{Duration, Instant};
use serde::Serialize;
use serde_json::{json, Value};
use crate::tools::ToolConfigPayload;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub(crate) success: bool,
    status_code: Option<u16>,
    latency_ms: u64,
    protocol: String,
    error: Option<String>,
}

impl ProbeResult {
    pub(crate) fn verified(&self) -> Result<(), String> {
        if self.success { return Ok(()); }
        Err(format!("probe:{}:{}:{}", self.protocol, self.status_code.unwrap_or(0),
            self.error.as_deref().unwrap_or("response")))
    }
}

// Only forward known categories. Gateways can echo requests and credentials in error text.
fn gateway_reason(value: &Value) -> Option<&'static str> {
    ["code", "type"].iter().filter_map(|field| value["error"][*field].as_str())
        .find_map(|code| match code {
            "model_not_found" | "model_not_supported" | "no_available_channel" => Some("model"),
            "insufficient_quota" | "insufficient_user_quota" | "insufficient_balance" => Some("quota"),
            "invalid_api_key" | "authentication_error" => Some("auth"),
            _ => None,
        })
}

fn request(client: &reqwest::Client, payload: &ToolConfigPayload, key: &str) -> Result<(reqwest::RequestBuilder, &'static str), String> {
    let mut url = reqwest::Url::parse(payload.base_url.trim()).map_err(|_| "invalid_url")?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() { return Err("invalid_url".into()); }
    let root = url.path().trim_end_matches('/').to_string();
    let model = payload.model.trim();
    if model.is_empty() && payload.tool_id == "gemini_cli" { return Err("model_required".into()); }
    if payload.tool_id == "gemini_cli" {
        if model.is_empty() { return Err("model_required".into()); }
        let root = root.strip_suffix("/v1").unwrap_or(&root).trim_end_matches('/');
        url.set_path(&format!("{root}/v1beta/models"));
        url.path_segments_mut().map_err(|_| "invalid_url")?.push(&format!("{}:generateContent", model.strip_prefix("models/").unwrap_or(model)));
        return Ok((client.post(url).header("x-goog-api-key", key).json(&json!({"contents":[{"parts":[{"text":"hi"}]}],"generationConfig":{"maxOutputTokens":16}})), "gemini"));
    }
    let root = if root.ends_with("/v1") { root } else { format!("{root}/v1") };
    if !model.is_empty() && matches!(payload.tool_id.as_str(), "grok_build" | "codex" | "workbuddy") {
        url.set_path(&format!("{root}/responses"));
        return Ok((client.post(url).bearer_auth(key).json(&json!({"model":model,"input":"hi","stream":false})), "responses"));
    }
    if !model.is_empty() && matches!(payload.tool_id.as_str(), "claude_desktop" | "claude_code") {
        url.set_path(&format!("{root}/messages"));
        let req = client.post(url);
        let req = if payload.tool_id == "claude_code" { req.header("x-api-key", key) } else { req.bearer_auth(key) };
        return Ok((req.header("anthropic-version","2023-06-01")
            .json(&json!({"model":model,"max_tokens":16,"messages":[{"role":"user","content":"hi"}]})), "messages"));
    }
    if model.is_empty() {
        url.set_path(&format!("{root}/models"));
        Ok((client.get(url).bearer_auth(key), "models"))
    } else {
        url.set_path(&format!("{root}/chat/completions"));
        Ok((client.post(url).bearer_auth(key).json(&json!({"model":model,"messages":[{"role":"user","content":"hi"}],"max_tokens":16,"stream":false})), "chat"))
    }
}

pub async fn test(payload: ToolConfigPayload) -> Result<ProbeResult, String> {
    let (payload, key) = tokio::task::spawn_blocking(move || {
        let key = crate::tools::probe_key(&payload)?;
        Ok::<_, String>((payload, key))
    }).await.map_err(|_| "读取配置任务失败")??;
    crate::external_api::require_saved(&payload.base_url,&key).await?;
    execute(&payload, &key).await
}

pub(crate) async fn execute(payload: &ToolConfigPayload, key: &str) -> Result<ProbeResult, String> {
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(25)).build().map_err(|_| "client_error")?;
    let (request, protocol) = request(&client, payload, key)?;
    let started = Instant::now();
    let mut result = ProbeResult { success: false, status_code: None, latency_ms: 0, protocol: protocol.into(), error: None };
    match request.send().await {
        Err(error) => result.error = Some(if error.is_timeout() { "timeout" } else { "network" }.into()),
        Ok(mut response) => {
            result.status_code = Some(response.status().as_u16());
            let http_ok = response.status().is_success();
            {
                let mut bytes = Vec::new();
                loop {
                    match response.chunk().await {
                        Ok(Some(chunk)) if bytes.len() + chunk.len() <= 65536 => bytes.extend_from_slice(&chunk),
                        Ok(None) => break,
                        Err(error) if error.is_timeout() => { result.error = Some("timeout".into()); break; }
                        _ => { result.error = Some(if http_ok { "response" } else { "http" }.into()); break; }
                    }
                }
                if result.error.is_none() {
                    let parsed = serde_json::from_slice::<Value>(&bytes).ok();
                    result.success = http_ok && parsed.as_ref().is_some_and(|v| v["error"].is_null() && match protocol {
                        "models" => v["data"].is_array(),
                        "responses" => v["object"] == "response" && v["output"].is_array() && v["status"] != "failed",
                        "messages" => v["type"] == "message" && v["content"].is_array(),
                        "gemini" => v["candidates"].as_array().is_some_and(|items| !items.is_empty()),
                        _ => v["choices"].as_array().is_some_and(|items| !items.is_empty()),
                    });
                    if !result.success {
                        result.error = Some(parsed.as_ref().and_then(gateway_reason)
                            .unwrap_or(if http_ok { "response" } else { "http" }).into());
                    }
                }
            }
        }
    }
    result.latency_ms = started.elapsed().as_millis() as u64;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn payload(tool: &str, model: &str) -> ToolConfigPayload {
        ToolConfigPayload { tool_id: tool.into(), base_url: "https://api.example.test/v1".into(), api_key: "fixture-key".into(), model: model.into(), revision: None, context_window: None }
    }
    #[test]
    fn requests_match_each_adapters_protocol_and_keep_keys_out_of_urls() {
        let client = reqwest::Client::new();
        for (tool, model, expected, protocol) in [("gemini_cli", "gemini-test", "/v1beta/models/gemini-test:generateContent", "gemini"), ("opencode", "model", "/v1/chat/completions", "chat"), ("opencode", "", "/v1/models", "models"), ("claude_desktop", "claude-sonnet-4-5", "/v1/messages", "messages"), ("claude_code","claude-sonnet-4","/v1/messages","messages"), ("codex","gpt-test","/v1/responses","responses"), ("grok_build","grok-4.7","/v1/responses","responses")] {
            let (builder, actual) = request(&client, &payload(tool, model), "fixture-key").unwrap();
            let req = builder.build().unwrap();
            if !model.is_empty() {
                let body: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
                let text = match protocol {
                    "responses" => &body["input"],
                    "gemini" => &body["contents"][0]["parts"][0]["text"],
                    _ => &body["messages"][0]["content"],
                };
                assert_eq!(text, "hi");
                if protocol != "gemini" { assert_eq!(body["model"], model); }
            }
            assert_eq!(actual, protocol);
            assert_eq!(req.url().path(), expected);
            assert!(req.url().query().is_none());
            assert!(!req.url().as_str().contains("fixture-key"));
            let header = match tool { "gemini_cli" => "x-goog-api-key", "claude_code" => "x-api-key", _ => "authorization" };
            assert_eq!(req.headers()[header], if header == "authorization" { "Bearer fixture-key" } else { "fixture-key" });
        }
    }
    #[tokio::test]
    async fn rejects_http_errors_and_invalid_success_bodies_without_leaking_them() {
        use std::io::{Read, Write};
        for (status, body, reason) in [
            ("200 OK", r#"{"error":null,"choices":[{"message":{"content":"hi"}}]}"#, None),
            ("200 OK", "fixture-secret", Some("probe:chat:200:response")),
            ("401 Unauthorized", "fixture-secret", Some("probe:chat:401:http")),
            ("503 Service Unavailable", r#"{"error":{"message":"fixture-secret","code":"model_not_found"}}"#, Some("probe:chat:503:model")),
            ("302 Found", "", Some("probe:chat:302:http")),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf).unwrap();
                write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            });
            let mut p = payload("opencode", "fixture-model");
            p.base_url = format!("http://{address}");
            let result = execute(&p, "fixture-key").await.unwrap();
            server.join().unwrap();
            assert_eq!(result.verified().err().as_deref(), reason);
            assert!(!serde_json::to_string(&result).unwrap().contains("fixture-secret"));
        }
    }
}
