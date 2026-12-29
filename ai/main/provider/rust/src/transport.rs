use super::*;
use super::{protocol as wire, response::Decoder, sse::SseDecoder};
use futures_util::StreamExt;
use serde_json::Value;
use std::collections::HashSet;
fn network(e: reqwest::Error) -> AiError {
    if e.is_timeout() {
        AiError::Timeout
    } else {
        AiError::Network
    }
}
async fn bounded(
    response: reqwest::Response,
    limit: usize,
    cancel: &CancelToken,
    idle: Duration,
) -> Result<Vec<u8>, AiError> {
    let mut stream = response.bytes_stream();
    let mut body = vec![];
    loop {
        let next = tokio::select! {_=cancel.cancelled()=>return Err(AiError::Cancelled),r=tokio::time::timeout(idle,stream.next())=>r.map_err(|_|AiError::Timeout)?};
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(network)?;
        if body.len() + chunk.len() > limit {
            return Err(AiError::TooLarge);
        }
        body.extend_from_slice(&chunk)
    }
    Ok(body)
}
pub(super) async fn models(c: Config, key: Zeroizing<String>) -> Result<Vec<String>, AiError> {
    wire::validate(&c, false)?;
    let mut all = vec![];
    let mut cursor = String::new();
    let mut seen = HashSet::new();
    for _ in 0..10 {
        let mut url = Url::parse(&format!("{}/models", c.base_url.trim_end_matches('/')))
            .map_err(|_| AiError::InvalidConfig)?;
        if c.protocol == Protocol::Google {
            url.query_pairs_mut().append_pair("pageSize", "1000");
            if !cursor.is_empty() {
                url.query_pairs_mut().append_pair("pageToken", &cursor);
            }
        }
        if c.protocol == Protocol::Anthropic {
            url.query_pairs_mut().append_pair("limit", "1000");
            if !cursor.is_empty() {
                url.query_pairs_mut().append_pair("after_id", &cursor);
            }
        }
        let r = wire::headers(
            client()?.get(url).timeout(Duration::from_secs(20)),
            &c,
            &key,
        )?
        .send()
        .await
        .map_err(network)?;
        if !r.status().is_success() {
            return Err(AiError::Http(r.status().as_u16()));
        }
        let bytes = bounded(r, 1_000_000, &CancelToken::new(), Duration::from_secs(20)).await?;
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| AiError::Protocol)?;
        let data = if c.protocol == Protocol::Google {
            &v["models"]
        } else {
            &v["data"]
        };
        for m in data.as_array().ok_or(AiError::Protocol)? {
            if c.protocol == Protocol::Google
                && m["supportedGenerationMethods"]
                    .as_array()
                    .is_some_and(|a| !a.iter().any(|x| x == "generateContent"))
            {
                continue;
            }
            if let Some(id) = m[if c.protocol == Protocol::Google {
                "name"
            } else {
                "id"
            }]
            .as_str()
            .filter(|s| s.len() <= 512)
            {
                all.push(id.strip_prefix("models/").unwrap_or(id).to_owned());
                if all.len() >= 1000 {
                    break;
                }
            }
        }
        let next = match c.protocol {
            Protocol::Google => v["nextPageToken"].as_str().unwrap_or(""),
            Protocol::Anthropic if v["has_more"] == true => {
                v["last_id"].as_str().ok_or(AiError::Protocol)?
            }
            _ => "",
        };
        if next.is_empty() || all.len() >= 1000 {
            break;
        }
        if next.len() > 4096 || !seen.insert(next.to_owned()) {
            return Err(AiError::Protocol);
        }
        cursor = next.into();
    }
    all.sort();
    all.dedup();
    Ok(all)
}
async fn emit(tx: &mpsc::Sender<Event>, e: Event, cancel: &CancelToken) -> Result<(), AiError> {
    tokio::select! {_=cancel.cancelled()=>Err(AiError::Cancelled),r=tx.send(e)=>r.map_err(|_|AiError::Cancelled)}
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn generate(
    c: Config,
    key: Zeroizing<String>,
    messages: Vec<ChatMessage>,
    cancel: CancelToken,
    tx: mpsc::Sender<Event>,
    total_timeout: Duration,
    idle_timeout: Duration,
) -> Result<(), AiError> {
    if cancel.is_cancelled() {
        return Err(AiError::Cancelled);
    }
    let url = validate(&c)?;
    let request = wire::headers(client()?.post(url).timeout(total_timeout), &c, &key)?
        .json(&wire::body(&c, &messages)?);
    let r = tokio::select! {_=cancel.cancelled()=>return Err(AiError::Cancelled),r=request.send()=>r.map_err(network)?};
    if !r.status().is_success() {
        return Err(AiError::Http(r.status().as_u16()));
    }
    let mut decoder = Decoder::default();
    if !c.stream {
        let bytes = bounded(r, 3_000_000, &cancel, idle_timeout).await?;
        let value = serde_json::from_slice(&bytes).map_err(|_| AiError::Protocol)?;
        for e in decoder.ordinary(c.protocol, &value)? {
            emit(&tx, e, &cancel).await?
        }
        if let Some(e) = decoder.failure.take() {
            return Err(e);
        }
        return Ok(());
    }
    let mut stream = r.bytes_stream();
    let mut sse = SseDecoder::default();
    let mut total = 0;
    loop {
        let next = tokio::select! {_=cancel.cancelled()=>return Err(AiError::Cancelled),r=tokio::time::timeout(idle_timeout,stream.next())=>r.map_err(|_|AiError::Timeout)?};
        let Some(bytes) = next else { break };
        let bytes = bytes.map_err(network)?;
        total += bytes.len();
        if total > 16_000_000 {
            return Err(AiError::TooLarge);
        }
        for data in sse.feed(&bytes)? {
            for e in decoder.stream(c.protocol, &data)? {
                emit(&tx, e, &cancel).await?
            }
            if let Some(e) = decoder.failure.take() {
                return Err(e);
            }
            if decoder.done {
                return Ok(());
            }
        }
    }
    if !sse.complete() {
        return Err(AiError::Incomplete);
    }
    decoder.eof(c.protocol)
}
