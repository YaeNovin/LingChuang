use super::sse::SseDecoder;
use super::*;
use serde_json::Value;
#[tokio::test]
async fn timeout_rate_limit_and_no_automatic_post_retry() {
    for (header_delay, idle) in [(true, false), (false, true)] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut b = [0; 4096];
            let _ = socket.read(&mut b).await;
            if !header_delay {
                let _=socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        });
        let (tx, _) = mpsc::channel(4);
        let result = generate_with_limits(
            Config {
                base_url: format!("http://{address}/v1"),
                model: "fixture".into(),
                ..Config::default()
            },
            Zeroizing::new("key".into()),
            vec![],
            CancelToken::new(),
            tx,
            Duration::from_millis(700),
            if idle {
                Duration::from_millis(200)
            } else {
                Duration::from_secs(2)
            },
        )
        .await;
        assert!(matches!(result, Err(AiError::Timeout)));
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut b = [0; 4096];
        let _ = socket.read(&mut b).await;
        socket
            .write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        drop(socket);
        assert!(
            tokio::time::timeout(Duration::from_millis(250), listener.accept())
                .await
                .is_err()
        );
    });
    let (tx, _) = mpsc::channel(4);
    let result = generate(
        Config {
            base_url: format!("http://{address}/v1"),
            model: "fixture".into(),
            ..Config::default()
        },
        Zeroizing::new("key".into()),
        vec![],
        CancelToken::new(),
        tx,
    )
    .await;
    assert!(matches!(result, Err(AiError::Http(429))));
    server.await.unwrap();
}
#[tokio::test]
async fn slow_byte_stream_and_partial_cancellation() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut b = [0; 4096];
        let _ = socket.read(&mut b).await;
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        for byte in
            "\u{feff}data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"慢流𠮷\"}}]}\n\n"
                .as_bytes()
        {
            if socket.write_all(&[*byte]).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    });
    let cancel = CancelToken::new();
    let task_cancel = cancel.clone();
    let (tx, mut rx) = mpsc::channel(8);
    let task = tokio::spawn(generate(
        Config {
            base_url: format!("http://{address}/v1"),
            model: "fixture".into(),
            ..Config::default()
        },
        Zeroizing::new("key".into()),
        vec![],
        task_cancel,
        tx,
    ));
    assert!(matches!(rx.recv().await,Some(Event::Text(s)) if s=="慢流𠮷"));
    cancel.cancel();
    assert!(matches!(task.await.unwrap(), Err(AiError::Cancelled)));
}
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
                model: "fixture".into(),
                ..Config::default()
            })
            .is_err()
        )
    }
    assert!(
        validate(&Config {
            base_url: "http://127.0.0.1:1234/v1".into(),
            model: "fixture".into(),
            ..Config::default()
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
                ..Config::default()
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
            ..Config::default()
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
            ..Config::default()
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
                model: "manual".into(),
                ..Config::default()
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
            ..Config::default()
        },
        Zeroizing::new("fixture-key".into()),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, AiError::Http(429)));
    assert!(!error.to_string().contains("provider-private-detail"));
}
