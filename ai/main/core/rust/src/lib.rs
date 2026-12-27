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
#[derive(Debug, thiserror::Error)]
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
    {
        return Err(AiError::InvalidConfig);
    }
    Url::parse(&format!("{base}/chat/completions")).map_err(|_| AiError::InvalidConfig)
}

#[derive(Default)]
pub struct SseDecoder {
    line: Vec<u8>,
    data: Vec<String>,
    after_cr: bool,
    event_bytes: usize,
}
impl SseDecoder {
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<String>, AiError> {
        let mut events = Vec::new();
        for &byte in bytes {
            if byte == b'\n' && self.after_cr {
                self.after_cr = false;
                continue;
            }
            if byte == b'\r' || byte == b'\n' {
                self.end_line(&mut events)?;
                self.after_cr = byte == b'\r';
            } else {
                self.after_cr = false;
                self.line.push(byte);
                if self.line.len() > 1_000_000 {
                    return Err(AiError::TooLarge);
                }
            }
        }
        Ok(events)
    }
    fn end_line(&mut self, events: &mut Vec<String>) -> Result<(), AiError> {
        let line = std::str::from_utf8(&self.line).map_err(|_| AiError::Protocol)?;
        if line.is_empty() {
            if !self.data.is_empty() {
                events.push(self.data.join("\n"));
                self.data.clear();
                self.event_bytes = 0;
            }
        } else if let Some(data) = line.strip_prefix("data:") {
            let data = data.strip_prefix(' ').unwrap_or(data);
            self.event_bytes += data.len();
            if self.event_bytes > 1_000_000 {
                return Err(AiError::TooLarge);
            }
            self.data.push(data.into());
        }
        self.line.clear();
        Ok(())
    }
}

async fn emit(
    tx: &mpsc::Sender<Event>,
    event: Event,
    cancel: &CancellationToken,
) -> Result<(), AiError> {
    tokio::select! {_=cancel.cancelled()=>Err(AiError::Cancelled),r=tx.send(event)=>r.map_err(|_|AiError::Cancelled)}
}

fn client() -> Result<Client, AiError> {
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
    if key.trim().is_empty() {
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
    if cancel.is_cancelled() {
        return Err(AiError::Cancelled);
    }
    let url = validate(&config)?;
    let request = client()?
        .post(url)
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
        let next = tokio::select! {_=cancel.cancelled()=>return Err(AiError::Cancelled),r=tokio::time::timeout(Duration::from_secs(30),stream.next())=>r.map_err(|_|AiError::Timeout)?};
        let Some(bytes) = next else { break };
        let bytes = bytes.map_err(|_| AiError::Network)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    #[test]
    fn unicode_split_crlf_multiline_and_comments() {
        let bytes = ": ping\r\ndata: {\r\ndata: \"text\":\"中文𠮷👨‍👩‍👧‍👦\"}\r\n\r\n".as_bytes();
        let mut d = SseDecoder::default();
        let mut events = Vec::new();
        for b in bytes {
            events.extend(d.feed(&[*b]).unwrap())
        }
        assert_eq!(events.len(), 1);
        assert_eq!(
            serde_json::from_str::<Value>(&events[0]).unwrap()["text"],
            "中文𠮷👨‍👩‍👧‍👦"
        );
    }
    #[test]
    fn transport_rules_do_not_relax_tls_or_accept_credentials_in_url() {
        for base in [
            "http://example.com/v1",
            "https://user:secret@example.com/v1",
            "https://example.com/v1?api_key=secret",
        ] {
            assert!(
                validate(&Config {
                    base_url: base.into(),
                    model: "fixture".into()
                })
                .is_err()
            )
        }
        assert!(
            validate(&Config {
                base_url: "http://127.0.0.1:1234/v1".into(),
                model: "fixture".into()
            })
            .is_ok()
        );
    }
    async fn fixture(body: String, status: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let status = status.to_string();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") {
                if socket.read_exact(&mut byte).await.is_err() {
                    return;
                }
                request.push(byte[0]);
            }
            let headers = String::from_utf8(request).unwrap();
            let len = headers
                .lines()
                .find_map(|s| {
                    s.to_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            let mut payload = vec![0; len];
            if socket.read_exact(&mut payload).await.is_err() {
                return;
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
        });
        format!("http://{address}/v1")
    }
    #[tokio::test]
    async fn streaming_completion_truncation_and_error_redaction() {
        for (done, expected) in [(true, true), (false, false)] {
            let body = format!(
                "data: {{\"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"中文𠮷\"}},\"finish_reason\":null}}]}}\n\ndata: {{\"choices\":[{{\"index\":0,\"delta\":{{}},\"finish_reason\":\"stop\"}}]}}\n\n{}",
                if done { "data: [DONE]\n\n" } else { "" }
            );
            let base = fixture(body, "200 OK").await;
            let (tx, mut rx) = mpsc::channel(16);
            let result = generate(
                Config {
                    base_url: base,
                    model: "fixture".into(),
                },
                Zeroizing::new("fixture-key".into()),
                vec![],
                CancellationToken::new(),
                tx,
            )
            .await;
            assert_eq!(result.is_ok(), expected);
            assert!(matches!(rx.recv().await,Some(Event::Text(s))if s=="中文𠮷"));
        }
        let base = fixture(
            "do-not-expose-key-or-provider-body".into(),
            "401 Unauthorized",
        )
        .await;
        let (tx, _) = mpsc::channel(1);
        let e = generate(
            Config {
                base_url: base,
                model: "fixture".into(),
            },
            Zeroizing::new("fixture-key".into()),
            vec![],
            CancellationToken::new(),
            tx,
        )
        .await
        .unwrap_err();
        assert!(!e.to_string().contains("fixture-key"));
        assert!(!e.to_string().contains("do-not-expose"));
    }
    #[tokio::test]
    async fn cancellation_is_explicit() {
        let token = CancellationToken::new();
        token.cancel();
        let (tx, _) = mpsc::channel(1);
        let result = generate(
            Config {
                base_url: "http://127.0.0.1:1/v1".into(),
                model: "fixture".into(),
            },
            Zeroizing::new("fixture".into()),
            vec![],
            token,
            tx,
        )
        .await;
        assert!(matches!(result, Err(AiError::Cancelled)));
    }
    #[tokio::test]
    async fn model_probe_is_bounded_and_errors_are_redacted() {
        let base = fixture(
            r#"{"data":[{"id":"model-b"},{"id":"model-a"},{"id":"model-a"}]}"#.into(),
            "200 OK",
        )
        .await;
        assert_eq!(
            models(
                Config {
                    base_url: base,
                    model: "manual".into()
                },
                Zeroizing::new("fixture-key".into())
            )
            .await
            .unwrap(),
            ["model-a", "model-b"]
        );
        let base = fixture("provider-private-detail".into(), "429 Too Many Requests").await;
        let error = models(
            Config {
                base_url: base,
                model: "manual".into(),
            },
            Zeroizing::new("fixture-key".into()),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, AiError::Http(429)));
        assert!(!error.to_string().contains("provider-private-detail"));
    }
}
