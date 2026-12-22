use super::model::AiEvent;
use crate::error::AppError;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::Duration;
use tauri::ipc::Channel;

/// 首包等待：连接、服务端排队和大曲库预填充都可能超过十几秒
const FIRST_RESPONSE_TIMEOUT: Duration = Duration::from_secs(45);
/// 流式开始后，相邻数据块的最大间隔
const STREAM_STALL_TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const STREAM_TIMEOUT: Duration = Duration::from_secs(300);
const NON_STREAM_TIMEOUT: Duration = Duration::from_secs(180);
/// 口味标签这类小请求的总超时
const QUIET_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Clone, Debug, Default)]
pub struct RemoteOutcome {
    pub content: String,
    pub reasoning: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
}

#[derive(Default)]
struct StreamState {
    content: String,
    reasoning: String,
    prompt_tokens: i64,
    completion_tokens: i64,
    total_tokens: i64,
    done: bool,
}

fn chat_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    }
}

fn models_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    let base = base.strip_suffix("/chat/completions").unwrap_or(base);
    format!("{base}/models")
}

/// 查询接口当前可用的模型列表（GET {baseUrl}/models）。
/// 模型会持续迭代上线/下线，不在客户端写死；界面直接展示接口返回的模型 ID。
pub async fn list_models(base_url: &str, api_key: &str) -> Result<Vec<String>, AppError> {
    let client = http_client()?;
    let request = client
        .get(models_url(base_url))
        .timeout(Duration::from_secs(15))
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Accept", "application/json");
    let response = request
        .send()
        .await
        .map_err(|error| AppError::new("ai_network", format!("获取模型列表失败：{error}")))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(status_error(status, &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| AppError::new("ai_parse", format!("解析模型列表失败：{error}")))?;
    let mut models = Vec::new();
    let mut seen = HashSet::new();
    if let Some(entries) = value.get("data").and_then(Value::as_array) {
        for entry in entries {
            let id = entry
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if !id.is_empty() && seen.insert(id.to_string()) {
                models.push(id.to_string());
            }
        }
    }
    Ok(models)
}

fn apply_usage(outcome: &mut RemoteOutcome, usage: &Value) {
    if let Some(value) = usage.get("prompt_tokens").and_then(Value::as_i64) {
        outcome.prompt_tokens = value;
    }
    if let Some(value) = usage.get("completion_tokens").and_then(Value::as_i64) {
        outcome.completion_tokens = value;
    }
    if let Some(value) = usage.get("total_tokens").and_then(Value::as_i64) {
        outcome.total_tokens = value;
    }
}

fn http_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .build()
        .map_err(|error| AppError::new("ai_network", format!("初始化 HTTP 客户端失败：{error}")))
}

fn truncate(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn status_error(status: reqwest::StatusCode, body: &str) -> AppError {
    AppError::new(
        "ai_http",
        format!("HTTP {}: {}", status.as_u16(), truncate(body, 500)),
    )
}

fn request_body(
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    stream: bool,
    json_mode: bool,
    thinking: bool,
) -> Value {
    let mut body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "temperature": 0.7,
        "max_tokens": 16384,
        "stream": stream
    });
    if stream {
        body["stream_options"] = json!({ "include_usage": true });
    } else if json_mode {
        body["response_format"] = json!({ "type": "json_object" });
    }
    if thinking {
        body["thinking"] = json!({ "type": "enabled" });
        body["reasoning_effort"] = json!("low");
    }
    body
}

fn send_headers(
    request: reqwest::RequestBuilder,
    api_key: &str,
    stream: bool,
) -> reqwest::RequestBuilder {
    // `RequestBuilder::json` already inserts `Content-Type: application/json`;
    // `.header()` appends, so setting it again would send a duplicate header,
    // which DeepSeek's gateway rejects with HTTP 415.
    let mut request = request
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Cache-Control", "no-cache");
    if stream {
        request = request
            .header("Accept", "text/event-stream")
            .header("Accept-Encoding", "identity");
    } else {
        request = request.header("Accept", "application/json");
    }
    request
}

pub async fn complete(
    base_url: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
    on_event: &Channel<AiEvent>,
) -> Result<RemoteOutcome, AppError> {
    send_status(on_event, "正在连接 DeepSeek…");
    match complete_stream(
        base_url,
        model,
        api_key,
        system_prompt,
        user_prompt,
        on_event,
    )
    .await
    {
        Ok(outcome)
            if !outcome.content.trim().is_empty() || !outcome.reasoning.trim().is_empty() =>
        {
            Ok(outcome)
        }
        Ok(_) => {
            send_status(on_event, "流式响应为空，改用非流式请求…");
            complete_non_stream_with_retry(
                base_url,
                model,
                api_key,
                system_prompt,
                user_prompt,
                on_event,
            )
            .await
        }
        Err(error) if error.code == "ai_stall" => Err(error),
        Err(error) => {
            log::warn!("DeepSeek stream failed: {error}");
            send_status(on_event, "流式请求失败，改用非流式请求…");
            complete_non_stream_with_retry(
                base_url,
                model,
                api_key,
                system_prompt,
                user_prompt,
                on_event,
            )
            .await
        }
    }
}

async fn complete_stream(
    base_url: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
    on_event: &Channel<AiEvent>,
) -> Result<RemoteOutcome, AppError> {
    let client = http_client()?;
    let body = request_body(model, system_prompt, user_prompt, true, false, true);
    let request = send_headers(
        client
            .post(chat_url(base_url))
            .timeout(STREAM_TIMEOUT)
            .json(&body),
        api_key,
        true,
    );
    let mut response = request
        .send()
        .await
        .map_err(|error| AppError::new("ai_network", format!("DeepSeek 请求失败：{error}")))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(status_error(status, &body));
    }
    send_status(on_event, "已连接，等待模型输出…");
    let mut buffer: Vec<u8> = Vec::new();
    let mut state = StreamState::default();
    let mut received_data = false;

    loop {
        let wait = if received_data {
            STREAM_STALL_TIMEOUT
        } else {
            FIRST_RESPONSE_TIMEOUT
        };
        match tokio::time::timeout(wait, response.chunk()).await {
            Err(_) => {
                return Err(AppError::new(
                    "ai_stall",
                    "DeepSeek 长时间无响应，已切换为本机推荐",
                ));
            }
            Ok(Ok(None)) => break,
            Ok(Ok(Some(chunk))) => {
                received_data = true;
                buffer.extend_from_slice(&chunk);
                process_sse_buffer(&mut buffer, &mut state, on_event)?;
                if state.done {
                    break;
                }
            }
            Ok(Err(error)) => {
                return Err(AppError::new(
                    "ai_network",
                    format!("流式读取失败：{error}"),
                ));
            }
        }
    }
    process_sse_buffer(&mut buffer, &mut state, on_event)?;
    if !buffer.is_empty() {
        let event = decode_event(&buffer);
        handle_sse_event(&event, &mut state, on_event)?;
    }
    if state.content.trim().is_empty() && state.reasoning.trim().is_empty() {
        return Err(AppError::new("ai_empty", "DeepSeek 没有返回内容"));
    }
    Ok(RemoteOutcome {
        content: state.content,
        reasoning: state.reasoning,
        prompt_tokens: state.prompt_tokens,
        completion_tokens: state.completion_tokens,
        total_tokens: state.total_tokens,
    })
}

fn process_sse_buffer(
    buffer: &mut Vec<u8>,
    state: &mut StreamState,
    on_event: &Channel<AiEvent>,
) -> Result<(), AppError> {
    loop {
        let Some((position, delimiter_len)) = find_event_boundary(buffer) else {
            break;
        };
        let event = decode_event(&buffer[..position]);
        buffer.drain(..position + delimiter_len);
        if handle_sse_event(&event, state, on_event)? {
            return Ok(());
        }
    }
    Ok(())
}

fn find_event_boundary(buffer: &[u8]) -> Option<(usize, usize)> {
    for index in 0..buffer.len() {
        if index + 1 < buffer.len() && buffer[index] == b'\n' && buffer[index + 1] == b'\n' {
            return Some((index, 2));
        }
        if index + 3 < buffer.len()
            && buffer[index] == b'\r'
            && buffer[index + 1] == b'\n'
            && buffer[index + 2] == b'\r'
            && buffer[index + 3] == b'\n'
        {
            return Some((index, 4));
        }
    }
    None
}

fn decode_event(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn handle_sse_event(
    event: &str,
    state: &mut StreamState,
    on_event: &Channel<AiEvent>,
) -> Result<bool, AppError> {
    let mut data_lines = Vec::new();
    for line in event.lines() {
        if let Some(data) = line.strip_prefix("data:") {
            data_lines.push(data.trim_start().to_string());
        }
    }
    if data_lines.is_empty() {
        return Ok(false);
    }
    let payload = data_lines.join("\n");
    if payload.trim() == "[DONE]" {
        state.done = true;
        return Ok(true);
    }
    let Ok(value) = serde_json::from_str::<Value>(&payload) else {
        return Ok(false);
    };
    if let Some(error) = value.get("error") {
        return Err(AppError::new(
            "ai_http",
            format!("DeepSeek 返回错误：{}", truncate(&error.to_string(), 300)),
        ));
    }
    if let Some(usage) = value.get("usage") {
        update_usage(state, usage);
        let _ = on_event.send(AiEvent::Usage {
            prompt: state.prompt_tokens,
            completion: state.completion_tokens,
            total: state.total_tokens,
        });
    }
    if let Some(choice) = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
    {
        if let Some(delta) = choice.get("delta") {
            if let Some(reasoning) = delta.get("reasoning_content").and_then(Value::as_str) {
                if !reasoning.is_empty() {
                    state.reasoning.push_str(reasoning);
                    let _ = on_event.send(AiEvent::Reasoning {
                        delta: reasoning.to_string(),
                        total: state.reasoning.chars().count(),
                    });
                }
            }
            if let Some(content) = delta.get("content").and_then(Value::as_str) {
                if !content.is_empty() {
                    state.content.push_str(content);
                    let _ = on_event.send(AiEvent::Content {
                        delta: content.to_string(),
                        total: state.content.chars().count(),
                    });
                }
            }
        }
    }
    Ok(state.done)
}

fn update_usage(state: &mut StreamState, usage: &Value) {
    if let Some(value) = usage.get("prompt_tokens").and_then(Value::as_i64) {
        state.prompt_tokens = value;
    }
    if let Some(value) = usage.get("completion_tokens").and_then(Value::as_i64) {
        state.completion_tokens = value;
    }
    if let Some(value) = usage.get("total_tokens").and_then(Value::as_i64) {
        state.total_tokens = value;
    }
}

async fn complete_non_stream_with_retry(
    base_url: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
    on_event: &Channel<AiEvent>,
) -> Result<RemoteOutcome, AppError> {
    match complete_non_stream(
        base_url,
        model,
        api_key,
        system_prompt,
        user_prompt,
        on_event,
        true,
        true,
    )
    .await
    {
        Ok(outcome) => Ok(outcome),
        Err(error) if is_retriable_body(&error) => {
            send_status(on_event, "模型不接受 JSON 模式，重试普通模式…");
            match complete_non_stream(
                base_url,
                model,
                api_key,
                system_prompt,
                user_prompt,
                on_event,
                false,
                true,
            )
            .await
            {
                Ok(outcome) => Ok(outcome),
                Err(error) if is_retriable_body(&error) => {
                    send_status(on_event, "模型不接受 thinking 参数，重试兼容模式…");
                    complete_non_stream(
                        base_url,
                        model,
                        api_key,
                        system_prompt,
                        user_prompt,
                        on_event,
                        false,
                        false,
                    )
                    .await
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

fn is_retriable_body(error: &AppError) -> bool {
    error.code == "ai_http"
        && (error.message.contains("HTTP 400") || error.message.contains("HTTP 422"))
}

async fn complete_non_stream(
    base_url: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
    on_event: &Channel<AiEvent>,
    json_mode: bool,
    thinking: bool,
) -> Result<RemoteOutcome, AppError> {
    let client = http_client()?;
    let body = request_body(
        model,
        system_prompt,
        user_prompt,
        false,
        json_mode,
        thinking,
    );
    let request = send_headers(
        client
            .post(chat_url(base_url))
            .timeout(NON_STREAM_TIMEOUT)
            .json(&body),
        api_key,
        false,
    );
    let response = request
        .send()
        .await
        .map_err(|error| AppError::new("ai_network", format!("DeepSeek 请求失败：{error}")))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(status_error(status, &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| AppError::new("ai_parse", format!("解析响应失败：{error}")))?;
    let choice = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .ok_or_else(|| AppError::new("ai_parse", "响应中没有 choices"))?;
    let message = choice.get("message").unwrap_or(&Value::Null);
    let content = message
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let reasoning = message
        .get("reasoning_content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if content.trim().is_empty() && reasoning.trim().is_empty() {
        return Err(AppError::new("ai_empty", "DeepSeek 没有返回内容"));
    }
    let mut outcome = RemoteOutcome {
        content,
        reasoning,
        ..RemoteOutcome::default()
    };
    if let Some(usage) = value.get("usage") {
        apply_usage(&mut outcome, usage);
    }
    if !outcome.reasoning.is_empty() {
        let _ = on_event.send(AiEvent::Reasoning {
            delta: outcome.reasoning.clone(),
            total: outcome.reasoning.chars().count(),
        });
    }
    if !outcome.content.is_empty() {
        let _ = on_event.send(AiEvent::Content {
            delta: outcome.content.clone(),
            total: outcome.content.chars().count(),
        });
    }
    let _ = on_event.send(AiEvent::Usage {
        prompt: outcome.prompt_tokens,
        completion: outcome.completion_tokens,
        total: outcome.total_tokens,
    });
    Ok(outcome)
}

/// 小请求（口味标签）：非流式、关闭 thinking，JSON 模式失败时自动降级重试
pub async fn complete_quiet(
    base_url: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<RemoteOutcome, AppError> {
    match complete_quiet_once(base_url, model, api_key, system_prompt, user_prompt, true).await {
        Ok(outcome) => Ok(outcome),
        Err(error) if is_retriable_body(&error) => {
            complete_quiet_once(base_url, model, api_key, system_prompt, user_prompt, false).await
        }
        Err(error) => Err(error),
    }
}

async fn complete_quiet_once(
    base_url: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
    json_mode: bool,
) -> Result<RemoteOutcome, AppError> {
    let client = http_client()?;
    let mut body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "temperature": 0.3,
        "max_tokens": 512,
        "stream": false,
        "thinking": { "type": "disabled" }
    });
    if json_mode {
        body["response_format"] = json!({ "type": "json_object" });
    }
    let response = send_headers(
        client
            .post(chat_url(base_url))
            .timeout(QUIET_TIMEOUT)
            .json(&body),
        api_key,
        false,
    )
    .send()
    .await
    .map_err(|error| AppError::new("ai_network", format!("DeepSeek 请求失败：{error}")))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(status_error(status, &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| AppError::new("ai_parse", format!("解析响应失败：{error}")))?;
    let choice = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .ok_or_else(|| AppError::new("ai_parse", "响应中没有 choices"))?;
    let message = choice.get("message").unwrap_or(&Value::Null);
    let content = message
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let reasoning = message
        .get("reasoning_content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut outcome = RemoteOutcome {
        content,
        reasoning,
        ..RemoteOutcome::default()
    };
    if let Some(usage) = value.get("usage") {
        apply_usage(&mut outcome, usage);
    }
    Ok(outcome)
}

#[derive(Clone, Debug, Default)]
pub struct TestConnectionOutcome {
    pub message: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
}

pub async fn test_connection(
    base_url: &str,
    model: &str,
    api_key: &str,
) -> Result<TestConnectionOutcome, AppError> {
    let client = http_client()?;
    let body = json!({
        "model": model,
        "messages": [
            { "role": "user", "content": "请只回复两个字：正常" }
        ],
        "temperature": 0.1,
        "max_tokens": 64,
        "stream": false,
        "thinking": { "type": "disabled" }
    });
    let response = send_headers(
        client
            .post(chat_url(base_url))
            .timeout(Duration::from_secs(30))
            .json(&body),
        api_key,
        false,
    )
    .send()
    .await
    .map_err(|error| AppError::new("ai_network", format!("连接失败：{error}")))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(status_error(status, &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| AppError::new("ai_parse", format!("解析响应失败：{error}")))?;
    let content = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let mut usage = RemoteOutcome::default();
    if let Some(usage_value) = value.get("usage") {
        apply_usage(&mut usage, usage_value);
    }
    let message = if content.is_empty() {
        "连接成功".to_string()
    } else {
        format!("连接成功：{}", truncate(&content, 80))
    };
    Ok(TestConnectionOutcome {
        message,
        prompt_tokens: usage.prompt_tokens,
        completion_tokens: usage.completion_tokens,
        total_tokens: usage.total_tokens,
    })
}

fn send_status(channel: &Channel<AiEvent>, message: &str) {
    let _ = channel.send(AiEvent::Status {
        message: message.to_string(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::CONTENT_TYPE;

    fn content_type_values(stream: bool) -> Vec<String> {
        let body = request_body("deepseek-chat", "system", "user", stream, false, false);
        let request = send_headers(
            http_client()
                .expect("http client")
                .post("https://api.deepseek.com/chat/completions")
                .json(&body),
            "sk-test",
            stream,
        )
        .build()
        .expect("request");
        request
            .headers()
            .get_all(CONTENT_TYPE)
            .iter()
            .map(|value| value.to_str().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn sends_exactly_one_json_content_type() {
        for stream in [false, true] {
            assert_eq!(
                content_type_values(stream),
                vec!["application/json".to_string()],
                "stream={stream}"
            );
        }
    }
}
