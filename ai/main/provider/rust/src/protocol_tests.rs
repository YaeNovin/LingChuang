use super::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
async fn fixture(
    protocol: Protocol,
    stream: bool,
    response: String,
) -> (Result<(), AiError>, Vec<Event>, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = vec![];
        let mut buf = [0u8; 2048];
        loop {
            let n = socket.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
            if let Some(pos) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&bytes[..pos]);
                let len = head
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .and_then(|s| s.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if bytes.len() >= pos + 4 + len {
                    break;
                }
            }
        }
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            if stream {
                "text/event-stream"
            } else {
                "application/json"
            },
            response.len()
        );
        socket.write_all(header.as_bytes()).await.unwrap();
        socket.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8(bytes).unwrap()
    });
    let c = Config {
        base_url: format!("http://{address}/v1"),
        model: "manual-model-id".into(),
        protocol,
        parameters_json: match protocol {
            Protocol::Anthropic => r#"{"max_tokens":1000}"#.into(),
            Protocol::Google => r#"{"maxOutputTokens":1000}"#.into(),
            Protocol::OpenaiResponses => r#"{"max_output_tokens":1000}"#.into(),
            _ => r#"{"max_completion_tokens":1000}"#.into(),
        },
        stream,
        ..Config::default()
    };
    let (tx, mut rx) = mpsc::channel(32);
    let result = generate(
        c,
        Zeroizing::new("fixture-secret".into()),
        vec![
            ChatMessage {
                role: "system".into(),
                content: "explicit context".into(),
            },
            ChatMessage {
                role: "user".into(),
                content: "问题𠮷".into(),
            },
        ],
        CancelToken::new(),
        tx,
    )
    .await;
    let mut events = vec![];
    while let Some(e) = rx.recv().await {
        events.push(e)
    }
    (result, events, server.await.unwrap())
}
fn sse(values: &[Value]) -> String {
    values.iter().map(|v| format!("data: {v}\n\n")).collect()
}
#[tokio::test]
async fn four_protocols_stream_and_json_match_native_contracts() {
    let text = "中文𠮷 e\u{301} 👨‍👩‍👧‍👦";
    for p in [
        Protocol::OpenaiChat,
        Protocol::OpenaiResponses,
        Protocol::Anthropic,
        Protocol::Google,
    ] {
        for stream in [true, false] {
            let response=match(p,stream){
            (Protocol::OpenaiChat,true)=>sse(&[json!({"choices":[{"index":0,"delta":{"content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":5}})])+"data: [DONE]\n\n",
            (Protocol::OpenaiChat,false)=>json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":5}}).to_string(),
            (Protocol::OpenaiResponses,true)=>sse(&[json!({"type":"response.output_text.delta","delta":text}),json!({"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":3,"output_tokens":5}}})]),
            (Protocol::OpenaiResponses,false)=>json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":text}]}],"usage":{"input_tokens":3,"output_tokens":5}}).to_string(),
            (Protocol::Anthropic,true)=>sse(&[json!({"type":"message_start","message":{"usage":{"input_tokens":3}}}),json!({"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"ignored non-text metadata"}}),json!({"type":"content_block_delta","delta":{"type":"text_delta","text":text}}),json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}}),json!({"type":"message_stop"})]),
            (Protocol::Anthropic,false)=>json!({"content":[{"type":"text","text":text}],"stop_reason":"end_turn","usage":{"input_tokens":3,"output_tokens":5}}).to_string(),
            (Protocol::Google,s)=>{let value=json!({"candidates":[{"index":0,"content":{"parts":[{"thought":true,"text":"ignored non-text metadata"},{"text":text}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":3,"candidatesTokenCount":5}});if s{sse(&[value])}else{value.to_string()}},
        };
            let (result, events, request) = fixture(p, stream, response).await;
            assert!(result.is_ok(), "{p:?} {stream}: {result:?}");
            let output = events
                .iter()
                .filter_map(|e| {
                    if let Event::Text(s) = e {
                        Some(s.as_str())
                    } else {
                        None
                    }
                })
                .collect::<String>();
            assert_eq!(output, text);
            assert!(events.iter().any(|e| matches!(
                e,
                Event::Usage {
                    input: 3,
                    output: 5
                }
            )));
            let (head, body) = request.split_once("\r\n\r\n").unwrap();
            let body: Value = serde_json::from_str(body).unwrap();
            let head = head.to_ascii_lowercase();
            assert!(!head.lines().next().unwrap().contains("secret"));
            match p {
                Protocol::Anthropic => {
                    assert!(head.contains("/v1/messages "));
                    assert!(head.contains("x-api-key: fixture-secret"));
                    assert!(head.contains("anthropic-version: 2023-06-01"));
                    assert!(!head.contains("authorization:"));
                    assert_eq!(body["max_tokens"], 1000);
                    assert_eq!(body["system"], "explicit context");
                }
                Protocol::Google => {
                    assert!(head.contains(if stream {
                        ":streamgeneratecontent?alt=sse"
                    } else {
                        ":generatecontent"
                    }));
                    assert!(head.contains("x-goog-api-key: fixture-secret"));
                    assert!(!head.contains("authorization:"));
                    assert_eq!(body["generationConfig"]["maxOutputTokens"], 1000);
                    assert_eq!(
                        body["systemInstruction"]["parts"][0]["text"],
                        "explicit context"
                    );
                }
                Protocol::OpenaiResponses => {
                    assert!(head.contains("/v1/responses "));
                    assert_eq!(body["store"], false);
                    assert_eq!(body["max_output_tokens"], 1000);
                    assert_eq!(body["input"][0]["role"], "user");
                    assert_eq!(body["input"][0]["content"], "问题𠮷");
                }
                Protocol::OpenaiChat => {
                    assert!(head.contains("/v1/chat/completions "));
                    assert_eq!(body["max_completion_tokens"], 1000);
                    assert_eq!(body["messages"][0]["role"], "system");
                }
            }
        }
    }
}
#[tokio::test]
async fn terminal_limits_preserve_partial_text_and_never_claim_success() {
    for (p, response) in [
        (
            Protocol::OpenaiChat,
            sse(&[json!({"choices":[{"delta":{"content":"部分𠮷"},"finish_reason":"length"}]})]),
        ),
        (
            Protocol::Google,
            sse(&[
                json!({"candidates":[{"content":{"parts":[{"text":"部分𠮷"}]},"finishReason":"MAX_TOKENS"}]}),
            ]),
        ),
        (
            Protocol::OpenaiResponses,
            sse(&[
                json!({"type":"response.output_text.delta","delta":"部分𠮷"}),
                json!({"type":"response.incomplete","response":{"incomplete_details":{"reason":"max_output_tokens"}}}),
            ]),
        ),
        (
            Protocol::Anthropic,
            sse(&[
                json!({"type":"message_start","message":{}}),
                json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"部分𠮷"}}),
                json!({"type":"message_delta","delta":{"stop_reason":"max_tokens"}}),
            ]),
        ),
    ] {
        let (result, events, _) = fixture(p, true, response).await;
        assert!(matches!(result, Err(AiError::Incomplete)));
        assert!(
            events
                .iter()
                .any(|e| matches!(e,Event::Text(t) if t=="部分𠮷"))
        );
    }
    for p in [
        Protocol::OpenaiResponses,
        Protocol::Anthropic,
        Protocol::Google,
    ] {
        let (r, _, _) = fixture(p, true, "data: {}\n\n".into()).await;
        assert!(r.is_err());
    }
}
#[test]
fn parameters_are_explicit_and_cannot_replace_payload_or_auth() {
    for p in [
        Protocol::OpenaiChat,
        Protocol::OpenaiResponses,
        Protocol::Anthropic,
        Protocol::Google,
    ] {
        for raw in [
            r#"{"model":"override"}"#,
            r#"{"api_key":"secret"}"#,
            r#"{"messages":[]}"#,
            r#"{"temperature":-1}"#,
            "[]",
        ] {
            let c = Config {
                base_url: "https://example.test/v1".into(),
                model: "manual".into(),
                protocol: p,
                parameters_json: raw.into(),
                ..Config::default()
            };
            assert!(validate(&c).is_err());
        }
    }
    let c = Config {
        base_url: "https://example.test/v1".into(),
        model: "x/../../secret?key=value".into(),
        protocol: Protocol::Google,
        ..Config::default()
    };
    assert!(validate(&c).is_err());
}

#[tokio::test]
async fn terminal_json_and_sse_failures_retain_partial_text_and_usage() {
    for stream in [true, false] {
        for p in [
            Protocol::OpenaiChat,
            Protocol::OpenaiResponses,
            Protocol::Anthropic,
            Protocol::Google,
        ] {
            let response=match(p,stream){
                (Protocol::OpenaiChat,true)=>sse(&[json!({"choices":[{"delta":{"content":"部分𠮷"},"finish_reason":"length"}],"usage":{"prompt_tokens":9,"completion_tokens":7}})]),
                (Protocol::OpenaiChat,false)=>json!({"choices":[{"message":{"content":"部分𠮷"},"finish_reason":"length"}],"usage":{"prompt_tokens":9,"completion_tokens":7}}).to_string(),
                (Protocol::OpenaiResponses,true)=>sse(&[json!({"type":"response.output_text.delta","delta":"部分𠮷"}),json!({"type":"response.incomplete","response":{"incomplete_details":{"reason":"max_output_tokens"},"usage":{"input_tokens":9,"output_tokens":7}}})]),
                (Protocol::OpenaiResponses,false)=>json!({"status":"incomplete","output":[{"type":"message","content":[{"type":"output_text","text":"部分𠮷"}]}],"usage":{"input_tokens":9,"output_tokens":7}}).to_string(),
                (Protocol::Anthropic,true)=>sse(&[json!({"type":"message_start","message":{"usage":{"input_tokens":9}}}),json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"部分𠮷"}}),json!({"type":"message_delta","delta":{"stop_reason":"max_tokens"},"usage":{"output_tokens":7}})]),
                (Protocol::Anthropic,false)=>json!({"content":[{"type":"text","text":"部分𠮷"}],"stop_reason":"max_tokens","usage":{"input_tokens":9,"output_tokens":7}}).to_string(),
                (Protocol::Google,s)=>{let v=json!({"candidates":[{"content":{"parts":[{"text":"部分𠮷"}]},"finishReason":"MAX_TOKENS"}],"usageMetadata":{"promptTokenCount":9,"candidatesTokenCount":5,"thoughtsTokenCount":2}});if s{sse(&[v])}else{v.to_string()}},
            };
            let (result, events, _) = fixture(p, stream, response).await;
            assert!(
                matches!(result, Err(AiError::Incomplete)),
                "{p:?} {stream}: {result:?}"
            );
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e,Event::Text(t) if t=="部分𠮷"))
            );
            assert!(
                events.iter().any(|e| matches!(
                    e,
                    Event::Usage {
                        input: 9,
                        output: 7
                    }
                )),
                "{p:?} {stream}: {events:?}"
            );
        }
    }
    let response = sse(&[
        json!({"candidates":[{"content":{"parts":[{"text":"结果"}]},"finishReason":"STOP"}]}),
    ]) + "data: {\"usageMetadata\":";
    assert!(matches!(
        fixture(Protocol::Google, true, response).await.0,
        Err(AiError::Incomplete)
    ));
}
#[tokio::test]
async fn native_model_listing_paginates_and_filters_without_a_fixed_model() {
    for p in [Protocol::Anthropic, Protocol::Google] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut requests = vec![];
            for n in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = vec![];
                let mut buf = [0u8; 2048];
                loop {
                    let len = socket.read(&mut buf).await.unwrap();
                    bytes.extend_from_slice(&buf[..len]);
                    if len == 0 || bytes.windows(4).any(|x| x == b"\r\n\r\n") {
                        break;
                    }
                }
                let request = String::from_utf8(bytes).unwrap();
                requests.push(request);
                let body = if p == Protocol::Google {
                    if n == 0 {
                        json!({"models":[{"name":"models/manual-one","supportedGenerationMethods":["generateContent"]},{"name":"models/embedding-only","supportedGenerationMethods":["embedContent"]}],"nextPageToken":"page-2"})
                    } else {
                        json!({"models":[{"name":"models/manual-two","supportedGenerationMethods":["generateContent"]}]})
                    }
                } else if n == 0 {
                    json!({"data":[{"id":"manual-one"}],"has_more":true,"last_id":"cursor-one"})
                } else {
                    json!({"data":[{"id":"manual-two"}],"has_more":false})
                };
                let text = body.to_string();
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",text.len()).as_bytes()).await.unwrap();
            }
            requests
        });
        let ids = models(
            Config {
                base_url: format!("http://{address}/v1"),
                protocol: p,
                ..Config::default()
            },
            Zeroizing::new("fixture-key".into()),
        )
        .await
        .unwrap();
        assert_eq!(ids, vec!["manual-one", "manual-two"]);
        let requests = server.await.unwrap();
        assert!(requests[1].contains(if p == Protocol::Google {
            "pageToken=page-2"
        } else {
            "after_id=cursor-one"
        }));
        assert!(!requests[0].lines().next().unwrap().contains("fixture-key"));
        assert!(
            requests[0]
                .to_lowercase()
                .contains(if p == Protocol::Google {
                    "x-goog-api-key: fixture-key"
                } else {
                    "x-api-key: fixture-key"
                })
        );
    }
}
#[test]
fn responses_history_uses_easy_message_input_and_parameters_do_not_guess_models() {
    let messages = vec![
        ChatMessage {
            role: "user".into(),
            content: "先问".into(),
        },
        ChatMessage {
            role: "assistant".into(),
            content: "先答".into(),
        },
        ChatMessage {
            role: "user".into(),
            content: "再问".into(),
        },
    ];
    let c = Config {
        protocol: Protocol::OpenaiResponses,
        parameters_json: r#"{"reasoning":{"effort":"low"},"max_output_tokens":123}"#.into(),
        ..Config::default()
    };
    let body = protocol::body(&c, &messages).unwrap();
    assert_eq!(body["input"][1]["role"], "assistant");
    assert_eq!(body["input"][1]["content"], "先答");
    assert_eq!(body["reasoning"]["effort"], "low");
    assert_eq!(body["max_output_tokens"], 123);
    assert_eq!(body["store"], false);
    let c = Config {
        protocol: Protocol::Anthropic,
        parameters_json: r#"{"temperature":1.5}"#.into(),
        ..Config::default()
    };
    assert!(protocol::body(&c, &messages).is_err());
    let c = Config {
        provider_id: "qwen".into(),
        parameters_json: r#"{"enable_thinking":true,"thinking_budget":2000,"max_tokens":8000}"#
            .into(),
        ..Config::default()
    };
    let body = protocol::body(&c, &messages).unwrap();
    assert_eq!(body["thinking_budget"], 2000);
    assert_eq!(body["enable_thinking"], true);
    let c = Config {
        provider_id: "deepseek".into(),
        parameters_json: r#"{"thinking":{"type":"enabled"},"max_tokens":6000}"#.into(),
        ..Config::default()
    };
    assert_eq!(
        protocol::body(&c, &messages).unwrap()["thinking"]["type"],
        "enabled"
    );
}
