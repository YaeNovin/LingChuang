use super::*;
use serde_json::Value;
#[derive(Default)]
pub(super) struct Decoder {
    pub done: bool,
    pub failure: Option<AiError>,
    finished: bool,
    input: u64,
    output: u64,
    total: usize,
    anthropic_started: bool,
}
impl Decoder {
    fn text(&mut self, text: &str, events: &mut Vec<Event>) -> Result<(), AiError> {
        self.total += text.len();
        if self.total > 2_000_000 {
            return Err(AiError::TooLarge);
        }
        if !text.is_empty() {
            events.push(Event::Text(text.into()))
        }
        Ok(())
    }
    fn usage(&mut self, value: &Value, input: &str, output: &str, events: &mut Vec<Event>) {
        if let Some(n) = value[input].as_u64() {
            self.input = n
        }
        if let Some(n) = value[output].as_u64() {
            self.output = n
        }
        events.push(Event::Usage {
            input: self.input,
            output: self.output,
        });
    }
    fn finish(
        &mut self,
        reason: &str,
        normal: &[&str],
        limit: &[&str],
        blocked: &[&str],
    ) -> Result<(), AiError> {
        if normal.contains(&reason) {
            self.finished = true;
            Ok(())
        } else {
            self.failure = Some(if blocked.contains(&reason) {
                AiError::Refused
            } else if limit.contains(&reason) {
                AiError::Incomplete
            } else {
                AiError::Protocol
            });
            Ok(())
        }
    }
    pub fn stream(&mut self, p: Protocol, data: &str) -> Result<Vec<Event>, AiError> {
        if data == "[DONE]" {
            if p == Protocol::OpenaiChat && self.finished {
                self.done = true;
                return Ok(vec![]);
            }
            return Err(AiError::Incomplete);
        }
        let v: Value = serde_json::from_str(data).map_err(|_| AiError::Protocol)?;
        if v.get("error").is_some() {
            return Err(AiError::Protocol);
        }
        let mut events = vec![];
        match p {
            Protocol::OpenaiChat => {
                if !v["usage"].is_null() {
                    self.usage(
                        &v["usage"],
                        "prompt_tokens",
                        "completion_tokens",
                        &mut events,
                    )
                }
                for choice in v["choices"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|x| x["index"].as_u64().unwrap_or(0) == 0)
                {
                    if choice["delta"]["refusal"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty())
                    {
                        return Err(AiError::Refused);
                    }
                    if !choice["delta"]["tool_calls"].is_null() {
                        return Err(AiError::Incomplete);
                    }
                    if let Some(text) = choice["delta"]["content"].as_str() {
                        self.text(text, &mut events)?
                    }
                    if let Some(reason) = choice["finish_reason"].as_str() {
                        self.finish(reason, &["stop"], &["length"], &["content_filter"])?
                    }
                }
            }
            Protocol::OpenaiResponses => match v["type"].as_str().ok_or(AiError::Protocol)? {
                "response.output_text.delta" => {
                    self.text(v["delta"].as_str().ok_or(AiError::Protocol)?, &mut events)?
                }
                "response.refusal.delta" | "response.refusal.done" => return Err(AiError::Refused),
                "response.completed" => {
                    if v["response"]["status"] != "completed" {
                        return Err(AiError::Protocol);
                    }
                    self.usage(
                        &v["response"]["usage"],
                        "input_tokens",
                        "output_tokens",
                        &mut events,
                    );
                    let mut final_text = String::new();
                    for item in v["response"]["output"].as_array().into_iter().flatten() {
                        if item["type"] == "reasoning" {
                            continue;
                        }
                        if item["type"] != "message" {
                            self.failure = Some(AiError::Incomplete);
                            continue;
                        }
                        for part in item["content"].as_array().into_iter().flatten() {
                            if part["type"] == "refusal" {
                                self.failure = Some(AiError::Refused)
                            } else if part["type"] == "output_text" {
                                final_text
                                    .push_str(part["text"].as_str().ok_or(AiError::Protocol)?);
                            }
                        }
                    }
                    if self.total == 0 && !final_text.is_empty() {
                        self.text(&final_text, &mut events)?;
                    }
                    self.done = true;
                }
                "response.incomplete" => {
                    self.usage(
                        &v["response"]["usage"],
                        "input_tokens",
                        "output_tokens",
                        &mut events,
                    );
                    self.failure = Some(
                        if v["response"]["incomplete_details"]["reason"] == "content_filter" {
                            AiError::Refused
                        } else {
                            AiError::Incomplete
                        },
                    );
                }
                "response.failed" | "error" => return Err(AiError::Protocol),
                "response.output_item.added" | "response.output_item.done"
                    if v["item"]["type"]
                        .as_str()
                        .is_some_and(|t| !matches!(t, "message" | "reasoning")) =>
                {
                    return Err(AiError::Incomplete);
                }
                _ => {}
            },
            Protocol::Anthropic => match v["type"].as_str().ok_or(AiError::Protocol)? {
                "message_start" => {
                    self.anthropic_started = true;
                    self.usage(
                        &v["message"]["usage"],
                        "input_tokens",
                        "output_tokens",
                        &mut events,
                    )
                }
                "content_block_start" => match v["content_block"]["type"].as_str() {
                    Some("text") => {
                        if let Some(t) = v["content_block"]["text"].as_str() {
                            self.text(t, &mut events)?
                        }
                    }
                    Some("thinking" | "redacted_thinking") => {}
                    _ => return Err(AiError::Incomplete),
                },
                "content_block_delta" => {
                    if v["delta"]["type"] == "text_delta" {
                        self.text(
                            v["delta"]["text"].as_str().ok_or(AiError::Protocol)?,
                            &mut events,
                        )?
                    }
                }
                "message_delta" => {
                    self.usage(&v["usage"], "input_tokens", "output_tokens", &mut events);
                    if let Some(reason) = v["delta"]["stop_reason"].as_str() {
                        self.finish(
                            reason,
                            &["end_turn", "stop_sequence"],
                            &["max_tokens", "model_context_window_exceeded"],
                            &["refusal"],
                        )?
                    }
                }
                "message_stop" => {
                    if !self.finished || !self.anthropic_started {
                        return Err(AiError::Incomplete);
                    }
                    self.done = true
                }
                "error" => return Err(AiError::Protocol),
                _ => {}
            },
            Protocol::Google => self.google(&v, &mut events)?,
        }
        Ok(events)
    }
    fn google(&mut self, v: &Value, events: &mut Vec<Event>) -> Result<(), AiError> {
        if v["promptFeedback"]["blockReason"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
        {
            return Err(AiError::Refused);
        }
        if !v["usageMetadata"].is_null() {
            let u = &v["usageMetadata"];
            self.input = u["promptTokenCount"].as_u64().unwrap_or(self.input);
            self.output = u["candidatesTokenCount"].as_u64().unwrap_or(0)
                + u["thoughtsTokenCount"].as_u64().unwrap_or(0);
            events.push(Event::Usage {
                input: self.input,
                output: self.output,
            })
        }
        for c in v["candidates"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["index"].as_u64().unwrap_or(0) == 0)
        {
            for part in c["content"]["parts"].as_array().into_iter().flatten() {
                if part["thought"] == true {
                    continue;
                }
                if let Some(t) = part["text"].as_str() {
                    self.text(t, events)?
                } else {
                    return Err(AiError::Incomplete);
                }
            }
            if let Some(reason) = c["finishReason"].as_str() {
                self.finish(
                    reason,
                    &["STOP"],
                    &["MAX_TOKENS"],
                    &[
                        "SAFETY",
                        "RECITATION",
                        "BLOCKLIST",
                        "PROHIBITED_CONTENT",
                        "SPII",
                        "IMAGE_SAFETY",
                    ],
                )?
            }
        }
        Ok(())
    }
    pub fn eof(&self, p: Protocol) -> Result<(), AiError> {
        if p == Protocol::Google && self.finished || self.done {
            Ok(())
        } else {
            Err(AiError::Incomplete)
        }
    }
    pub fn ordinary(&mut self, p: Protocol, v: &Value) -> Result<Vec<Event>, AiError> {
        if v.get("error").is_some() {
            return Err(AiError::Protocol);
        }
        let mut out = vec![];
        match p {
            Protocol::OpenaiChat => {
                let c = v["choices"]
                    .as_array()
                    .and_then(|x| x.first())
                    .ok_or(AiError::Protocol)?;
                if c["message"]["refusal"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
                {
                    return Err(AiError::Refused);
                }
                if let Some(t) = c["message"]["content"].as_str() {
                    self.text(t, &mut out)?
                }
                self.usage(&v["usage"], "prompt_tokens", "completion_tokens", &mut out);
                self.finish(
                    c["finish_reason"].as_str().ok_or(AiError::Protocol)?,
                    &["stop"],
                    &["length"],
                    &["content_filter"],
                )?;
            }
            Protocol::OpenaiResponses => {
                for item in v["output"].as_array().into_iter().flatten() {
                    if item["type"] == "reasoning" {
                        continue;
                    }
                    if item["type"] != "message" {
                        return Err(AiError::Incomplete);
                    }
                    for c in item["content"].as_array().into_iter().flatten() {
                        if c["type"] == "refusal" {
                            return Err(AiError::Refused);
                        }
                        if c["type"] == "output_text" {
                            self.text(c["text"].as_str().ok_or(AiError::Protocol)?, &mut out)?
                        }
                    }
                }
                self.usage(&v["usage"], "input_tokens", "output_tokens", &mut out);
                if v["status"] == "incomplete"
                    && v["incomplete_details"]["reason"] == "content_filter"
                {
                    self.failure = Some(AiError::Refused);
                } else {
                    self.finish(
                        v["status"].as_str().ok_or(AiError::Protocol)?,
                        &["completed"],
                        &["incomplete"],
                        &[],
                    )?;
                }
            }
            Protocol::Anthropic => {
                for c in v["content"].as_array().ok_or(AiError::Protocol)? {
                    match c["type"].as_str() {
                        Some("text") => {
                            self.text(c["text"].as_str().ok_or(AiError::Protocol)?, &mut out)?
                        }
                        Some("thinking" | "redacted_thinking") => {}
                        _ => return Err(AiError::Incomplete),
                    }
                }
                self.usage(&v["usage"], "input_tokens", "output_tokens", &mut out);
                self.finish(
                    v["stop_reason"].as_str().ok_or(AiError::Protocol)?,
                    &["end_turn", "stop_sequence"],
                    &["max_tokens", "model_context_window_exceeded"],
                    &["refusal"],
                )?;
            }
            Protocol::Google => {
                self.google(v, &mut out)?;
                if !self.finished && self.failure.is_none() {
                    return Err(AiError::Incomplete);
                }
            }
        }
        self.done = true;
        Ok(out)
    }
}
