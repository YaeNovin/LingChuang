use super::*;
use reqwest::RequestBuilder;
use serde_json::{Value, json};

pub(super) fn validate(c: &Config, require_model: bool) -> Result<Url, AiError> {
    if c.base_url.len() > 4096 || c.model.len() > 512 || c.parameters_json.len() > 16384 {
        return Err(AiError::InvalidConfig);
    }
    let base = c.base_url.trim_end_matches('/');
    let u = Url::parse(base).map_err(|_| AiError::InvalidConfig)?;
    let loopback = matches!(
        u.host_str(),
        Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
    );
    if (u.scheme() != "https" && !(u.scheme() == "http" && loopback))
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.host_str().is_none()
        || (require_model && c.model.trim().is_empty())
    {
        return Err(AiError::InvalidConfig);
    }
    parameters(c)?;
    let suffix = match c.protocol {
        Protocol::OpenaiChat => "chat/completions".into(),
        Protocol::OpenaiResponses => "responses".into(),
        Protocol::Anthropic => "messages".into(),
        Protocol::Google => {
            let model = c.model.strip_prefix("models/").unwrap_or(&c.model);
            if require_model
                && (model.is_empty()
                    || !model
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
            {
                return Err(AiError::InvalidConfig);
            }
            format!(
                "models/{model}:{}",
                if c.stream {
                    "streamGenerateContent?alt=sse"
                } else {
                    "generateContent"
                }
            )
        }
    };
    Url::parse(&format!("{base}/{suffix}")).map_err(|_| AiError::InvalidConfig)
}
fn parameters(c: &Config) -> Result<serde_json::Map<String, Value>, AiError> {
    let value: Value =
        serde_json::from_str(&c.parameters_json).map_err(|_| AiError::InvalidConfig)?;
    let map = value.as_object().ok_or(AiError::InvalidConfig)?;
    let allowed: &[&str] = match c.protocol {
        Protocol::OpenaiChat => &[
            "max_tokens",
            "max_completion_tokens",
            "temperature",
            "top_p",
            "presence_penalty",
            "frequency_penalty",
            "stop",
            "seed",
            "reasoning_effort",
            "enable_thinking",
            "thinking_budget",
            "thinking",
            "response_format",
        ],
        Protocol::OpenaiResponses => &[
            "max_output_tokens",
            "temperature",
            "top_p",
            "reasoning",
            "text",
            "truncation",
        ],
        Protocol::Anthropic => &[
            "max_tokens",
            "temperature",
            "top_p",
            "top_k",
            "stop_sequences",
            "thinking",
            "output_config",
        ],
        Protocol::Google => &[
            "maxOutputTokens",
            "temperature",
            "topP",
            "topK",
            "stopSequences",
            "thinkingConfig",
            "responseMimeType",
            "responseJsonSchema",
        ],
    };
    for (key, v) in map {
        if !allowed.contains(&key.as_str()) {
            return Err(AiError::InvalidConfig);
        }
        match key.as_str() {
            "max_tokens"
            | "max_completion_tokens"
            | "max_output_tokens"
            | "maxOutputTokens"
            | "top_k"
            | "topK" => {
                if !v.as_u64().is_some_and(|x| (1..=1_000_000).contains(&x)) {
                    return Err(AiError::InvalidConfig);
                }
            }
            "temperature" => {
                let max = if c.protocol == Protocol::Anthropic {
                    1.0
                } else {
                    2.0
                };
                if !v.as_f64().is_some_and(|x| (0.0..=max).contains(&x)) {
                    return Err(AiError::InvalidConfig);
                }
            }
            "top_p" | "topP" => {
                if !v.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x)) {
                    return Err(AiError::InvalidConfig);
                }
            }
            "presence_penalty" | "frequency_penalty" => {
                if !v.as_f64().is_some_and(|x| (-2.0..=2.0).contains(&x)) {
                    return Err(AiError::InvalidConfig);
                }
            }
            "enable_thinking" => {
                if !v.is_boolean() {
                    return Err(AiError::InvalidConfig);
                }
            }
            "thinking_budget" => {
                if !v.as_u64().is_some_and(|n| n <= 1_000_000) {
                    return Err(AiError::InvalidConfig);
                }
            }
            "seed" => {
                if !v.is_i64() {
                    return Err(AiError::InvalidConfig);
                }
            }
            "reasoning_effort" | "truncation" | "responseMimeType" => {
                if !v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 256) {
                    return Err(AiError::InvalidConfig);
                }
            }
            "stop" | "stop_sequences" | "stopSequences" => {
                if !(key == "stop" && v.as_str().is_some_and(|s| s.len() <= 4096))
                    && !v.as_array().is_some_and(|a| {
                        a.len() <= 16
                            && a.iter()
                                .all(|s| s.as_str().is_some_and(|s| s.len() <= 4096))
                    })
                {
                    return Err(AiError::InvalidConfig);
                }
            }
            _ => {
                if !v.is_object() {
                    return Err(AiError::InvalidConfig);
                }
            }
        }
    }
    if c.protocol == Protocol::Anthropic
        && map.contains_key("temperature")
        && map.contains_key("top_p")
    {
        return Err(AiError::InvalidConfig);
    }
    if c.protocol == Protocol::OpenaiChat
        && map.contains_key("max_tokens")
        && map.contains_key("max_completion_tokens")
    {
        return Err(AiError::InvalidConfig);
    }
    // Thinking is an explicit provider parameter; it is never inferred from a model name.
    if c.protocol == Protocol::Anthropic
        && map.get("thinking").is_some_and(|x| x["type"] == "enabled")
    {
        let budget = map["thinking"]["budget_tokens"]
            .as_u64()
            .ok_or(AiError::InvalidConfig)?;
        let max = map
            .get("max_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(4096);
        if budget < 1024 || budget >= max {
            return Err(AiError::InvalidConfig);
        }
    }
    Ok(map.clone())
}
pub(super) fn headers(
    request: RequestBuilder,
    c: &Config,
    key: &str,
) -> Result<RequestBuilder, AiError> {
    if key.trim().is_empty() || key.len() > 8192 {
        return Err(AiError::InvalidConfig);
    }
    let sensitive = |value: &str| {
        let mut h = HeaderValue::from_str(value).map_err(|_| AiError::InvalidConfig)?;
        h.set_sensitive(true);
        Ok::<_, AiError>(h)
    };
    Ok(match c.protocol {
        Protocol::Anthropic => request
            .header("x-api-key", sensitive(key)?)
            .header("anthropic-version", "2023-06-01"),
        Protocol::Google => request.header("x-goog-api-key", sensitive(key)?),
        _ => request.header("authorization", authorization(key)?),
    })
}
pub(super) fn body(c: &Config, messages: &[ChatMessage]) -> Result<Value, AiError> {
    let params = parameters(c)?;
    if messages.len() > 64
        || messages.iter().map(|x| x.content.len()).sum::<usize>() > 256000
        || messages
            .iter()
            .any(|x| !matches!(x.role.as_str(), "user" | "assistant" | "system"))
    {
        return Err(AiError::InvalidConfig);
    }
    let system = messages
        .iter()
        .filter(|x| x.role == "system")
        .map(|x| x.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut b = match c.protocol {
        Protocol::OpenaiChat => json!({"model":c.model,"messages":messages,"stream":c.stream}),
        Protocol::OpenaiResponses => {
            let input = messages
                .iter()
                .filter(|x| x.role != "system")
                .map(|x| json!({"role":x.role,"content":x.content}))
                .collect::<Vec<_>>();
            let mut value = json!({"model":c.model,"input":input,"stream":c.stream,"store":false});
            if !system.is_empty() {
                value["instructions"] = json!(system)
            }
            value
        }
        Protocol::Anthropic => {
            let input = messages
                .iter()
                .filter(|x| x.role != "system")
                .map(|x| json!({"role":x.role,"content":x.content}))
                .collect::<Vec<_>>();
            let mut value =
                json!({"model":c.model,"messages":input,"stream":c.stream,"max_tokens":4096});
            if !system.is_empty() {
                value["system"] = json!(system)
            }
            value
        }
        Protocol::Google => {
            let input=messages.iter().filter(|x|x.role!="system").map(|x|json!({"role":if x.role=="assistant"{"model"}else{"user"},"parts":[{"text":x.content}]})).collect::<Vec<_>>();
            let mut value = json!({"contents":input,"generationConfig":params});
            if !system.is_empty() {
                value["systemInstruction"] = json!({"parts":[{"text":system}]})
            }
            return Ok(value);
        }
    };
    for (k, v) in params {
        b[k] = v
    }
    // Usage is opt-in for OpenAI-compatible streams. No model IDs are built in.
    if c.protocol == Protocol::OpenaiChat && c.stream {
        b["stream_options"] = json!({"include_usage":true})
    }
    Ok(b)
}
