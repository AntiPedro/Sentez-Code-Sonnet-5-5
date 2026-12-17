//! OpenAI uyumlu sohbet API istemcisi: SSE akışı, araç çağrıları, yeniden deneme.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FnCall {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type", default = "fn_type")]
    pub kind: String,
    pub function: FnCall,
}

fn fn_type() -> String {
    "function".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Msg {
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl Msg {
    pub fn system(s: impl Into<String>) -> Msg {
        Msg { role: "system".into(), content: Some(s.into()), tool_calls: None, tool_call_id: None }
    }
    pub fn user(s: impl Into<String>) -> Msg {
        Msg { role: "user".into(), content: Some(s.into()), tool_calls: None, tool_call_id: None }
    }
    pub fn assistant(text: String, calls: Vec<ToolCall>) -> Msg {
        Msg {
            role: "assistant".into(),
            content: if text.is_empty() { None } else { Some(text) },
            tool_calls: if calls.is_empty() { None } else { Some(calls) },
            tool_call_id: None,
        }
    }
    pub fn tool(id: &str, content: String) -> Msg {
        Msg { role: "tool".into(), content: Some(content), tool_calls: None, tool_call_id: Some(id.to_string()) }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Usage {
    pub prompt: u64,
    pub completion: u64,
}

#[derive(Debug, Default)]
pub struct StreamResult {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub usage: Option<Usage>,
    pub finish_reason: Option<String>,
}

#[derive(Debug)]
pub struct ApiError {
    pub message: String,
    pub retryable: bool,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ApiError {}

pub enum Delta<'a> {
    Text(&'a str),
    Reasoning(&'a str),
}

pub struct ChatRequest<'a> {
    pub base: &'a str,
    pub key: &'a str,
    pub model: &'a str,
    pub messages: &'a [Msg],
    pub tools: &'a Value,
    pub reasoning_effort: Option<&'a str>,
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .user_agent(concat!("sentez-code/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http istemcisi oluşturulamadı")
}

fn friendly_status(status: u16, body: &str) -> ApiError {
    let mut detail = body.trim().to_string();
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(m) = v
            .pointer("/error/message")
            .and_then(|x| x.as_str())
            .or_else(|| v.get("message").and_then(|x| x.as_str()))
            .or_else(|| v.get("detail").and_then(|x| x.as_str()))
        {
            detail = m.to_string();
        }
    }
    if detail.chars().count() > 400 {
        detail = detail.chars().take(400).collect::<String>() + "…";
    }
    let (title, retry) = match status {
        401 | 403 => ("API anahtarı geçersiz ya da yetkisiz. /key ile anahtarını güncelle", false),
        404 => ("Model ya da uç nokta bulunamadı. /model ile başka bir model dene", false),
        408 | 504 => ("İstek zaman aşımına uğradı", true),
        413 => ("Bağlam çok uzun. /compact ile sohbeti özetle", false),
        429 => ("İstek sınırına takıldın, biraz bekleyip tekrar denenecek", true),
        500..=599 => ("Sunucu hatası", true),
        _ => ("İstek reddedildi", false),
    };
    ApiError {
        message: format!("{title} (HTTP {status}){}", if detail.is_empty() { String::new() } else { format!(": {detail}") }),
        retryable: retry,
    }
}

#[derive(Default)]
struct PartialCall {
    id: String,
    name: String,
    args: String,
}

/// Akışlı sohbet isteği. Metin/muhakeme parçaları `on_delta` ile iletilir.
pub async fn stream_chat(
    client: &reqwest::Client,
    req: &ChatRequest<'_>,
    on_delta: &mut (dyn FnMut(Delta<'_>) + Send),
) -> Result<StreamResult, ApiError> {
    let mut body = json!({
        "model": req.model,
        "messages": req.messages,
        "stream": true,
        "stream_options": { "include_usage": true },
        "temperature": 0.2,
    });
    if !req.tools.as_array().map(|a| a.is_empty()).unwrap_or(true) {
        body["tools"] = req.tools.clone();
        body["tool_choice"] = json!("auto");
    }
    if let Some(e) = req.reasoning_effort {
        body["reasoning_effort"] = json!(e);
    }

    let url = format!("{}/chat/completions", req.base);
    let mut attempt = 0u32;
    let resp = loop {
        attempt += 1;
        let sent = client.post(&url).bearer_auth(req.key).header("Accept", "text/event-stream").json(&body).send().await;
        match sent {
            Ok(r) if r.status().is_success() => break r,
            Ok(r) => {
                let status = r.status().as_u16();
                let text = r.text().await.unwrap_or_default();
                let err = friendly_status(status, &text);
                if err.retryable && attempt < 4 {
                    tokio::time::sleep(Duration::from_millis(900 * 2u64.pow(attempt - 1))).await;
                    continue;
                }
                return Err(err);
            }
            Err(e) => {
                if attempt < 3 && (e.is_connect() || e.is_timeout()) {
                    tokio::time::sleep(Duration::from_millis(700 * attempt as u64)).await;
                    continue;
                }
                let msg = if e.is_connect() {
                    format!("Sunucuya bağlanılamadı ({}). İnternet bağlantını kontrol et", req.base)
                } else if e.is_timeout() {
                    "İstek zaman aşımına uğradı".to_string()
                } else {
                    format!("Ağ hatası: {e}")
                };
                return Err(ApiError { message: msg, retryable: false });
            }
        }
    };

    let is_json = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|c| c.contains("application/json")).unwrap_or(false);

    let mut out = StreamResult::default();

    if is_json {
        let text = resp.text().await.map_err(|e| ApiError { message: format!("Yanıt okunamadı: {e}"), retryable: false })?;
        let v: Value = serde_json::from_str(&text).map_err(|e| ApiError { message: format!("Geçersiz yanıt: {e}"), retryable: false })?;
        let msg = v.pointer("/choices/0/message").cloned().unwrap_or(Value::Null);
        if let Some(r) = msg.get("reasoning_content").or_else(|| msg.get("reasoning")).and_then(|x| x.as_str()) {
            on_delta(Delta::Reasoning(r));
        }
        if let Some(c) = msg.get("content").and_then(|x| x.as_str()) {
            on_delta(Delta::Text(c));
            out.content.push_str(c);
        }
        if let Some(calls) = msg.get("tool_calls").and_then(|x| x.as_array()) {
            for (i, c) in calls.iter().enumerate() {
                out.tool_calls.push(ToolCall {
                    id: c.get("id").and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| format!("call_{i}")),
                    kind: "function".into(),
                    function: FnCall {
                        name: c.pointer("/function/name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        arguments: c.pointer("/function/arguments").and_then(|x| x.as_str()).unwrap_or("{}").to_string(),
                    },
                });
            }
        }
        out.usage = parse_usage(&v);
        return Ok(out);
    }

    let mut partial: Vec<PartialCall> = Vec::new();
    let mut buf: Vec<u8> = Vec::new();
    let mut stream = resp.bytes_stream();
    let mut done = false;

    while !done {
        let next = tokio::time::timeout(Duration::from_secs(120), stream.next()).await;
        let chunk = match next {
            Err(_) => return Err(ApiError { message: "Model 120 sn boyunca yanıt vermedi".into(), retryable: false }),
            Ok(None) => break,
            Ok(Some(Err(e))) => {
                if out.content.is_empty() && partial.is_empty() {
                    return Err(ApiError { message: format!("Akış kesildi: {e}"), retryable: false });
                }
                break;
            }
            Ok(Some(Ok(c))) => c,
        };
        buf.extend_from_slice(&chunk);
        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            let line = line.trim();
            let Some(data) = line.strip_prefix("data:") else { continue };
            let data = data.trim();
            if data == "[DONE]" {
                done = true;
                break;
            }
            if data.is_empty() {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
            if let Some(err) = v.get("error") {
                let m = err.get("message").and_then(|x| x.as_str()).unwrap_or("bilinmeyen hata");
                return Err(ApiError { message: format!("Model hatası: {m}"), retryable: false });
            }
            if let Some(u) = parse_usage(&v) {
                out.usage = Some(u);
            }
            let Some(choice) = v.pointer("/choices/0") else { continue };
            if let Some(fr) = choice.get("finish_reason").and_then(|x| x.as_str()) {
                out.finish_reason = Some(fr.to_string());
            }
            let Some(delta) = choice.get("delta") else { continue };
            if let Some(r) = delta.get("reasoning_content").or_else(|| delta.get("reasoning")).and_then(|x| x.as_str()) {
                if !r.is_empty() {
                    on_delta(Delta::Reasoning(r));
                }
            }
            if let Some(c) = delta.get("content").and_then(|x| x.as_str()) {
                if !c.is_empty() {
                    out.content.push_str(c);
                    on_delta(Delta::Text(c));
                }
            }
            if let Some(calls) = delta.get("tool_calls").and_then(|x| x.as_array()) {
                for c in calls {
                    let idx = c.get("index").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                    while partial.len() <= idx {
                        partial.push(PartialCall::default());
                    }
                    let p = &mut partial[idx];
                    if let Some(id) = c.get("id").and_then(|x| x.as_str()) {
                        if !id.is_empty() {
                            p.id = id.to_string();
                        }
                    }
                    if let Some(n) = c.pointer("/function/name").and_then(|x| x.as_str()) {
                        p.name.push_str(n);
                    }
                    if let Some(a) = c.pointer("/function/arguments").and_then(|x| x.as_str()) {
                        p.args.push_str(a);
                    }
                }
            }
        }
    }

    for (i, p) in partial.into_iter().enumerate() {
        if p.name.is_empty() {
            continue;
        }
        out.tool_calls.push(ToolCall {
            id: if p.id.is_empty() { format!("call_{i}_{}", short_id()) } else { p.id },
            kind: "function".into(),
            function: FnCall { name: p.name, arguments: if p.args.trim().is_empty() { "{}".into() } else { p.args } },
        });
    }
    Ok(out)
}

fn short_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    format!("{n:x}")
}

fn parse_usage(v: &Value) -> Option<Usage> {
    let u = v.get("usage")?;
    if u.is_null() {
        return None;
    }
    Some(Usage {
        prompt: u.get("prompt_tokens").and_then(|x| x.as_u64()).unwrap_or(0),
        completion: u.get("completion_tokens").and_then(|x| x.as_u64()).unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_messages() {
        let e = friendly_status(401, r#"{"error":{"message":"bad key"}}"#);
        assert!(e.message.contains("bad key"));
        assert!(!e.retryable);
        assert!(friendly_status(429, "").retryable);
    }

    #[test]
    fn msg_serialization() {
        let m = Msg::tool("abc", "ok".into());
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["tool_call_id"], "abc");
        assert!(v.get("tool_calls").is_none());
    }
}
