#[derive(Default)]
pub struct Decoder {
    line: Vec<u8>,
    // A CRLF can be split across two chunks.
    last_byte_was_cr: bool,
    data: String,
}

impl Decoder {
    /// Returns the data of every event completed by these bytes.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut events = Vec::new();

        for &byte in bytes {
            match byte {
                b'\n' if self.last_byte_was_cr => {}
                b'\r' | b'\n' => {
                    let line = std::mem::take(&mut self.line);
                    let line = String::from_utf8_lossy(&line);

                    if let Some(data) = self.process_line(&line) {
                        events.push(data);
                    }
                }
                _ => self.line.push(byte),
            }

            self.last_byte_was_cr = byte == b'\r';
        }

        events
    }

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

        // The event, id and retry fields are ignored.
        if field == "data" {
            self.data.push_str(value);
            self.data.push('\n');
        }

        None
    }

    fn dispatch_event(&mut self) -> Option<String> {
        if self.data.is_empty() {
            return None;
        }

        let mut data = std::mem::take(&mut self.data);
        // Drop the newline added after the last data line.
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
        assert_eq!(decoder.feed(b"data: hello\n\n"), ["hello"]);
    }

    #[test]
    fn event_is_dispatched_only_after_empty_line() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"data: hello\n").is_empty());
        assert_eq!(decoder.feed(b"\n"), ["hello"]);
    }

    #[test]
    fn multiple_data_lines_are_joined_with_newline() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.feed(b"data: first\ndata: second\n\n"),
            ["first\nsecond"]
        );
    }

    #[test]
    fn all_line_endings() {
        let mut decoder = Decoder::default();
        assert_eq!(decoder.feed(b"data: a\r\n\r\n"), ["a"]);
        assert_eq!(decoder.feed(b"data: b\r\r"), ["b"]);
        assert_eq!(decoder.feed(b"data: c\n\n"), ["c"]);
    }

    #[test]
    fn crlf_split_across_chunks() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"data: a\r").is_empty());
        assert!(decoder.feed(b"\n").is_empty());
        assert_eq!(decoder.feed(b"\r\n"), ["a"]);
    }

    #[test]
    fn line_split_across_chunks() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"data: hel").is_empty());
        assert_eq!(decoder.feed(b"lo\n\n"), ["hello"]);
    }

    #[test]
    fn comments_and_other_fields_are_ignored() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.feed(b": keep-alive\nevent: message\nid: 1\ndata: hello\n\n"),
            ["hello"]
        );
    }

    #[test]
    fn event_without_data_is_not_dispatched() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"event: ping\n\n").is_empty());
    }
}
