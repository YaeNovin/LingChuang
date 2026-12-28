//! Chat Completions transport. No world or chapter storage access exists here.
use futures_util::StreamExt;
use reqwest::{
    Client, Url,
    header::{AUTHORIZATION, HeaderValue},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

pub use tokio_util::sync::CancellationToken as CancelToken;
mod sse;
use sse::SseDecoder;
#[cfg(test)]
mod tests;
#[derive(Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}
#[derive(Clone)]
pub struct Config {
    pub base_url: String,
    pub model: String,
}
#[derive(Clone, Debug)]
pub enum Event {
    Text(String),
    Usage { input: u64, output: u64 },
}
#[derive(Clone, Debug, thiserror::Error)]
pub enum AiError {
    #[error("请检查模型、密钥和 HTTPS 基础地址")]
    InvalidConfig,
    #[error("请求已停止")]
    Cancelled,
    #[error("服务返回 HTTP {0}，请检查连接设置或稍后重试")]
    Http(u16),
    #[error("网络连接失败，请检查网络、证书或代理设置")]
    Network,
    #[error("等待服务响应超时")]
    Timeout,
    #[error("流式响应格式无效")]
    Protocol,
    #[error("服务流未完整结束，已保留部分回复")]
    Incomplete,
    #[error("服务拒绝或限制了本次响应")]
    Refused,
    #[error("回复超过当前长度限制")]
    TooLarge,
}
pub fn validate(config: &Config) -> Result<Url, AiError> {
    if config.base_url.len() > 4096 || config.model.len() > 512 {
        return Err(AiError::InvalidConfig);
    }
    let base = config.base_url.trim_end_matches('/');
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
        || config.model.trim().is_empty()
        || u.host_str().is_none()
    {
        return Err(AiError::InvalidConfig);
    }
    Url::parse(&format!("{base}/chat/completions")).map_err(|_| AiError::InvalidConfig)
}

async fn emit(
    tx: &mpsc::Sender<Event>,
    event: Event,
    cancel: &CancellationToken,
) -> Result<(), AiError> {
    tokio::select! {_=cancel.cancelled()=>Err(AiError::Cancelled),r=tx.send(event)=>r.map_err(|_|AiError::Cancelled)}
}

fn client() -> Result<Client, AiError> {
    static CLIENT: std::sync::OnceLock<Result<Client, AiError>> = std::sync::OnceLock::new();
    CLIENT.get_or_init(build_client).clone()
}
fn build_client() -> Result<Client, AiError> {
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|_| AiError::Network)?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Client::builder()
        .tls_backend_preconfigured(tls)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|_| AiError::Network)
}
fn authorization(key: &str) -> Result<HeaderValue, AiError> {
    if key.trim().is_empty() || key.len() > 8192 {
        return Err(AiError::InvalidConfig);
    }
    let mut auth =
        HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| AiError::InvalidConfig)?;
    auth.set_sensitive(true);
    Ok(auth)
}

pub async fn models(config: Config, key: Zeroizing<String>) -> Result<Vec<String>, AiError> {
    validate(&config)?;
    let url = format!("{}/models", config.base_url.trim_end_matches('/'));
    let response = client()?
        .get(url)
        .header(AUTHORIZATION, authorization(&key)?)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                AiError::Timeout
            } else {
                AiError::Network
            }
        })?;
    if !response.status().is_success() {
        return Err(AiError::Http(response.status().as_u16()));
    }
    let mut stream = response.bytes_stream();
    let mut body = Vec::new();
    while let Some(part) = stream.next().await {
        let part = part.map_err(|e| {
            if e.is_timeout() {
                AiError::Timeout
            } else {
                AiError::Network
            }
        })?;
        if body.len() + part.len() > 1_000_000 {
            return Err(AiError::TooLarge);
        }
        body.extend_from_slice(&part);
    }
    let value: Value = serde_json::from_slice(&body).map_err(|_| AiError::Protocol)?;
    let data = value["data"].as_array().ok_or(AiError::Protocol)?;
    let mut ids = data
        .iter()
        .filter_map(|m| m["id"].as_str())
        .filter(|id| id.len() <= 512)
        .take(1000)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

pub async fn generate(
    config: Config,
    key: Zeroizing<String>,
    messages: Vec<ChatMessage>,
    cancel: CancellationToken,
    tx: mpsc::Sender<Event>,
) -> Result<(), AiError> {
    generate_with_limits(
        config,
        key,
        messages,
        cancel,
        tx,
        Duration::from_secs(180),
        Duration::from_secs(30),
    )
    .await
}
async fn generate_with_limits(
    config: Config,
    key: Zeroizing<String>,
    messages: Vec<ChatMessage>,
    cancel: CancellationToken,
    tx: mpsc::Sender<Event>,
    total_timeout: Duration,
    idle_timeout: Duration,
) -> Result<(), AiError> {
    if cancel.is_cancelled() {
        return Err(AiError::Cancelled);
    }
    let url = validate(&config)?;
    let request = client()?
        .post(url)
        .timeout(total_timeout)
        .header(AUTHORIZATION, authorization(&key)?)
        .json(&json!({"model":config.model,"messages":messages,"stream":true}));
    let response = tokio::select! {_=cancel.cancelled()=>return Err(AiError::Cancelled),r=request.send()=>r.map_err(|e|if e.is_timeout(){AiError::Timeout}else{AiError::Network})?};
    if !response.status().is_success() {
        return Err(AiError::Http(response.status().as_u16()));
    }
    let mut stream = response.bytes_stream();
    let mut decoder = SseDecoder::default();
    let mut finished = false;
    let mut total = 0usize;
    loop {
        let next = tokio::select! {_=cancel.cancelled()=>return Err(AiError::Cancelled),r=tokio::time::timeout(idle_timeout,stream.next())=>r.map_err(|_|AiError::Timeout)?};
        let Some(bytes) = next else { break };
        let bytes = bytes.map_err(|e| {
            if e.is_timeout() {
                AiError::Timeout
            } else {
                AiError::Network
            }
        })?;
        for data in decoder.feed(&bytes)? {
            if data == "[DONE]" {
                return if finished {
                    Ok(())
                } else {
                    Err(AiError::Incomplete)
                };
            }
            let value: Value = serde_json::from_str(&data).map_err(|_| AiError::Protocol)?;
            if value.get("error").is_some() {
                return Err(AiError::Protocol);
            }
            if let Some(usage) = value.get("usage").filter(|x| !x.is_null()) {
                emit(
                    &tx,
                    Event::Usage {
                        input: usage["prompt_tokens"].as_u64().unwrap_or(0),
                        output: usage["completion_tokens"].as_u64().unwrap_or(0),
                    },
                    &cancel,
                )
                .await?;
            }
            if let Some(choices) = value["choices"].as_array() {
                for choice in choices
                    .iter()
                    .filter(|x| x["index"].as_u64().unwrap_or(0) == 0)
                {
                    if choice["delta"]["refusal"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty())
                    {
                        return Err(AiError::Refused);
                    }
                    if let Some(text) = choice["delta"]["content"].as_str() {
                        total += text.len();
                        if total > 2_000_000 {
                            return Err(AiError::TooLarge);
                        }
                        if !text.is_empty() {
                            emit(&tx, Event::Text(text.into()), &cancel).await?;
                        }
                    }
                    if let Some(reason) = choice["finish_reason"].as_str() {
                        match reason {
                            "stop" => finished = true,
                            "length" => return Err(AiError::Incomplete),
                            "content_filter" => return Err(AiError::Refused),
                            _ => return Err(AiError::Protocol),
                        }
                    }
                }
            }
        }
    }
    Err(AiError::Incomplete)
}
