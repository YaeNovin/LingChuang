//! Text generation transports. No project or world storage access exists here.
use reqwest::{Client, Url, header::HeaderValue};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
pub use tokio_util::sync::CancellationToken as CancelToken;
use zeroize::Zeroizing;
mod protocol;
#[cfg(test)]
mod protocol_tests;
mod response;
mod sse;
#[cfg(test)]
mod tests;
mod transport;
#[derive(Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    #[default]
    OpenaiChat,
    OpenaiResponses,
    Anthropic,
    Google,
}
impl Protocol {
    pub fn parse(value: &str) -> Result<Self, AiError> {
        match value {
            "openai_chat" => Ok(Self::OpenaiChat),
            "openai_responses" => Ok(Self::OpenaiResponses),
            "anthropic" => Ok(Self::Anthropic),
            "google" => Ok(Self::Google),
            _ => Err(AiError::InvalidConfig),
        }
    }
}
#[derive(Clone)]
pub struct Config {
    pub base_url: String,
    pub model: String,
    pub protocol: Protocol,
    pub provider_id: String,
    pub parameters_json: String,
    pub stream: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            model: String::new(),
            protocol: Protocol::default(),
            provider_id: "openai".into(),
            parameters_json: "{}".into(),
            stream: true,
        }
    }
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

pub fn validate(config: &Config) -> Result<Url, AiError> {
    protocol::validate(config, true)
}
pub fn validate_connection(config: &Config) -> Result<(), AiError> {
    protocol::validate(config, false).map(|_| ())
}
pub async fn models(config: Config, key: Zeroizing<String>) -> Result<Vec<String>, AiError> {
    transport::models(config, key).await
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
    transport::generate(
        config,
        key,
        messages,
        cancel,
        tx,
        total_timeout,
        idle_timeout,
    )
    .await
}
