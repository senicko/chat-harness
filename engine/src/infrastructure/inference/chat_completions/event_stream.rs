use anyhow::ensure;

const MAX_EVENT_BYTES: usize = 256 * 1024;

#[derive(Default)]
pub struct Decoder {
    line: Vec<u8>,
    /// Whether a split CRLF sequence may continue in the next chunk.
    last_byte_was_cr: bool,
    data: String,
}

impl Decoder {
    /// Returns complete SSE payloads and buffers any partial event.
    /// Rejects invalid UTF-8 and events that exceed the input limit.
    pub fn feed(&mut self, bytes: &[u8]) -> anyhow::Result<Vec<String>> {
        let mut events = Vec::new();

        for &byte in bytes {
            match byte {
                b'\n' if self.last_byte_was_cr => {}
                b'\r' | b'\n' => {
                    let line = std::mem::take(&mut self.line);
                    let line = std::str::from_utf8(&line)?;

                    if let Some(data) = self.process_line(line) {
                        events.push(data);
                    }
                }
                _ => {
                    ensure!(
                        self.data.len() + self.line.len() < MAX_EVENT_BYTES,
                        "llama.cpp event too large"
                    );
                    self.line.push(byte);
                }
            }

            self.last_byte_was_cr = byte == b'\r';
        }

        Ok(events)
    }

    /// Collects data fields and dispatches the event at a blank line.
    fn process_line(&mut self, line: &str) -> Option<String> {
        if line.is_empty() {
            return self.dispatch_event();
        }

        if line.starts_with(':') {
            return None;
        }

        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };

        if field == "data" {
            self.data.push_str(value);
            self.data.push('\n');
        }

        None
    }

    /// Joins data fields with newlines and excludes the final line terminator.
    fn dispatch_event(&mut self) -> Option<String> {
        if self.data.is_empty() {
            return None;
        }

        let mut data = std::mem::take(&mut self.data);
        data.pop();

        Some(data)
    }
}

#[cfg(test)]
mod tests {
    use super::Decoder;

    #[test]
    fn single_event() {
        let mut decoder = Decoder::default();
        assert_eq!(decoder.feed(b"data: hello\n\n").unwrap(), ["hello"]);
    }

    #[test]
    fn event_is_dispatched_only_after_empty_line() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"data: hello\n").unwrap().is_empty());
        assert_eq!(decoder.feed(b"\n").unwrap(), ["hello"]);
    }

    #[test]
    fn multiple_data_lines_are_joined_with_newline() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.feed(b"data: first\ndata: second\n\n").unwrap(),
            ["first\nsecond"]
        );
    }

    #[test]
    fn all_line_endings() {
        let mut decoder = Decoder::default();
        assert_eq!(decoder.feed(b"data: a\r\n\r\n").unwrap(), ["a"]);
        assert_eq!(decoder.feed(b"data: b\r\r").unwrap(), ["b"]);
        assert_eq!(decoder.feed(b"data: c\n\n").unwrap(), ["c"]);
    }

    #[test]
    fn crlf_split_across_chunks() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"data: a\r").unwrap().is_empty());
        assert!(decoder.feed(b"\n").unwrap().is_empty());
        assert_eq!(decoder.feed(b"\r\n").unwrap(), ["a"]);
    }

    #[test]
    fn line_split_across_chunks() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"data: hel").unwrap().is_empty());
        assert_eq!(decoder.feed(b"lo\n\n").unwrap(), ["hello"]);
    }

    #[test]
    fn comments_and_other_fields_are_ignored() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder
                .feed(b": keep-alive\nevent: message\nid: 1\ndata: hello\n\n")
                .unwrap(),
            ["hello"]
        );
    }

    #[test]
    fn event_without_data_is_not_dispatched() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"event: ping\n\n").unwrap().is_empty());
    }
}
