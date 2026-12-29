use super::AiError;
#[derive(Default)]
pub struct SseDecoder {
    line: Vec<u8>,
    data: Vec<String>,
    after_cr: bool,
    event_bytes: usize,
    started: bool,
}
impl SseDecoder {
    pub fn complete(&self) -> bool {
        self.line.is_empty() && self.data.is_empty()
    }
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
        let line = if !self.started {
            self.started = true;
            line.strip_prefix('\u{feff}').unwrap_or(line)
        } else {
            line
        };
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
