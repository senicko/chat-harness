use anyhow::{Context, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::domain::{
    chat::tool::ToolCall,
    inference::llm::{ReplyChunk, RoundEnd},
};

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    index: Option<usize>,
    content_block: Option<Value>,
    delta: Option<Value>,
    error: Option<Value>,
}

/// A content block of the streamed message as it is sent back in later rounds.
enum Block {
    Text(String),
    Thinking {
        thinking: String,
        signature: String,
    },
    /// A block sent back exactly as it arrived.
    Opaque(Value),
    ToolUse,
}

/// One streamed message, assembled into visible deltas and a single outcome.
#[derive(Default)]
pub(super) struct Round {
    blocks: Vec<(usize, Block)>,
    call: Option<ToolCall>,
    /// Whether reasoning text was already emitted.
    reasoned: bool,
    stop_reason: Option<String>,
    /// The reason the model gave for declining.
    refusal: Option<String>,
    stopped: bool,
}

impl Round {
    /// Returns visible deltas from one event and keeps partial tool input until the message
    /// stops. Error events become errors with the endpoint message.
    pub fn push(&mut self, data: &str) -> anyhow::Result<Vec<ReplyChunk>> {
        let event: Event = serde_json::from_str(data).context("invalid message event")?;

        ensure!(!self.stopped, "event after the message stopped");

        let chunk = match event.kind.as_str() {
            "content_block_start" => {
                let index = event.index.context("missing block index")?;
                let block = event.content_block.context("missing content block")?;

                self.start_block(index, block)?
            }
            "content_block_delta" => {
                let index = event.index.context("missing block index")?;
                let delta = event.delta.context("missing block delta")?;

                self.extend_block(index, &delta)?
            }
            "message_delta" => {
                let delta = event.delta.unwrap_or_default();

                if let Some(reason) = delta["stop_reason"].as_str() {
                    self.stop_reason = Some(reason.to_owned());
                }

                if let Some(explanation) = delta["stop_details"]["explanation"].as_str() {
                    self.refusal = Some(explanation.to_owned());
                }

                None
            }
            "message_stop" => {
                self.stopped = true;

                None
            }
            "error" => {
                let error = event.error.unwrap_or_default();

                bail!(
                    "the endpoint reported an error: {}",
                    error["message"].as_str().unwrap_or("unknown error")
                );
            }
            _ => None,
        };

        Ok(chunk.into_iter().collect())
    }

    /// Whether the endpoint sent the terminal event of the message.
    pub fn completed(&self) -> bool {
        self.stopped
    }

    fn start_block(&mut self, index: usize, block: Value) -> anyhow::Result<Option<ReplyChunk>> {
        ensure!(
            self.blocks.iter().all(|(open, _)| *open != index),
            "repeated content block"
        );

        let mut chunk = None;

        let block = match block["type"].as_str() {
            Some("text") => {
                let text = block["text"].as_str().unwrap_or_default().to_owned();

                if !text.is_empty() {
                    chunk = Some(ReplyChunk::Content(text.clone()));
                }

                Block::Text(text)
            }
            Some("thinking") => {
                if self.reasoned {
                    chunk = Some(ReplyChunk::Reasoning("\n\n".into()));
                }

                Block::Thinking {
                    thinking: block["thinking"].as_str().unwrap_or_default().to_owned(),
                    signature: block["signature"].as_str().unwrap_or_default().to_owned(),
                }
            }
            Some("tool_use") => {
                self.start_call(&block)?;

                Block::ToolUse
            }
            _ => Block::Opaque(block),
        };

        self.blocks.push((index, block));

        Ok(chunk)
    }

    fn start_call(&mut self, block: &Value) -> anyhow::Result<()> {
        ensure!(self.call.is_none(), "multiple tool calls in a round");

        let id = block["id"].as_str().unwrap_or_default().to_owned();
        let name = block["name"].as_str().unwrap_or_default().to_owned();

        ensure!(
            !id.is_empty() && id.len() <= ToolCall::MAX_ID_BYTES,
            "invalid tool id"
        );
        ensure!(!name.is_empty(), "invalid tool name");

        self.call = Some(ToolCall {
            id,
            name,
            arguments_json: String::new(),
        });

        Ok(())
    }

    fn extend_block(&mut self, index: usize, delta: &Value) -> anyhow::Result<Option<ReplyChunk>> {
        let Self {
            blocks,
            call,
            reasoned,
            ..
        } = self;
        let (_, block) = blocks
            .iter_mut()
            .find(|(open, _)| *open == index)
            .context("delta for a block that did not start")?;
        let text = |field: &str| delta[field].as_str().unwrap_or_default();

        match (delta["type"].as_str(), block) {
            (Some("text_delta"), Block::Text(content)) => {
                let text = text("text");

                content.push_str(text);

                Ok((!text.is_empty()).then(|| ReplyChunk::Content(text.to_owned())))
            }
            (Some("thinking_delta"), Block::Thinking { thinking, .. }) => {
                let text = text("thinking");

                thinking.push_str(text);
                *reasoned |= !text.is_empty();

                Ok((!text.is_empty()).then(|| ReplyChunk::Reasoning(text.to_owned())))
            }
            (Some("signature_delta"), Block::Thinking { signature, .. }) => {
                signature.push_str(text("signature"));

                Ok(None)
            }
            (Some("input_json_delta"), Block::ToolUse) => {
                let call = call.as_mut().context("tool input without a call")?;
                let partial = text("partial_json");

                ensure!(
                    call.arguments_json.len() + partial.len() <= ToolCall::MAX_ARGUMENT_BYTES,
                    "tool arguments too long"
                );

                call.arguments_json.push_str(partial);

                Ok(None)
            }
            (Some("citations_delta"), _) => Ok(None),
            _ => bail!("delta does not match its content block"),
        }
    }

    /// Resolves the outcome of a stopped message. A call comes with the content blocks to send
    /// back, so thinking that led to it stays with the call.
    pub fn finish(self) -> anyhow::Result<(RoundEnd, Option<String>)> {
        ensure!(self.stopped, "stream ended before the message stopped");

        match (self.stop_reason.as_deref(), self.call) {
            (Some("end_turn" | "stop_sequence"), None) => Ok((RoundEnd::Answer, None)),
            (Some("tool_use"), Some(mut call)) => {
                if call.arguments_json.trim().is_empty() {
                    call.arguments_json = "{}".into();
                }

                let input: Value =
                    serde_json::from_str(&call.arguments_json).context("invalid tool arguments")?;
                let content: Vec<Value> = self
                    .blocks
                    .into_iter()
                    .filter_map(|(_, block)| match block {
                        Block::Text(text) if text.is_empty() => None,
                        Block::Text(text) => Some(json!({"type": "text", "text": text})),
                        Block::Thinking {
                            thinking,
                            signature,
                        } => Some(json!({
                            "type": "thinking", "thinking": thinking, "signature": signature
                        })),
                        Block::Opaque(block) => Some(block),
                        Block::ToolUse => Some(json!({
                            "type": "tool_use", "id": call.id, "name": call.name, "input": input
                        })),
                    })
                    .collect();

                Ok((RoundEnd::Call(call), Some(serde_json::to_string(&content)?)))
            }
            (Some("max_tokens"), _) => bail!("the reply reached the output token limit"),
            (Some("refusal"), _) => match self.refusal {
                Some(explanation) => bail!("the model declined to answer: {explanation}"),
                None => bail!("the model declined to answer"),
            },
            _ => bail!("incomplete or inconsistent message"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_all(round: &mut Round, events: &[Value]) -> Vec<ReplyChunk> {
        events
            .iter()
            .flat_map(|event| round.push(&event.to_string()).unwrap())
            .collect()
    }

    fn stop(reason: &str) -> [Value; 2] {
        [
            json!({"type": "message_delta", "delta": {"stop_reason": reason}}),
            json!({"type": "message_stop"}),
        ]
    }

    #[test]
    fn text_answer() {
        let mut round = Round::default();

        let chunks = push_all(
            &mut round,
            &[
                json!({"type": "message_start", "message": {"id": "msg_1"}}),
                json!({"type": "content_block_start", "index": 0,
                    "content_block": {"type": "text", "text": ""}}),
                json!({"type": "ping"}),
                json!({"type": "content_block_delta", "index": 0,
                    "delta": {"type": "text_delta", "text": "Hello"}}),
                json!({"type": "content_block_stop", "index": 0}),
            ],
        );
        assert_eq!(chunks, [ReplyChunk::Content("Hello".into())]);
        assert!(!round.completed());

        push_all(&mut round, &stop("end_turn"));
        assert!(round.completed());
        assert_eq!(round.finish().unwrap(), (RoundEnd::Answer, None));
    }

    #[test]
    fn thinking_then_call_replays_every_block() {
        let mut round = Round::default();

        let mut events = vec![
            json!({"type": "content_block_start", "index": 0,
                "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "thinking_delta", "thinking": "Need time"}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "signature_delta", "signature": "sig"}}),
            json!({"type": "content_block_start", "index": 1,
                "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            json!({"type": "content_block_delta", "index": 1,
                "delta": {"type": "thinking_delta", "thinking": "Then call"}}),
            json!({"type": "content_block_start", "index": 2,
                "content_block": {"type": "redacted_thinking", "data": "opaque"}}),
            json!({"type": "content_block_start", "index": 3,
                "content_block": {"type": "tool_use", "id": "toolu_1", "name": "getTime", "input": {}}}),
            json!({"type": "content_block_delta", "index": 3,
                "delta": {"type": "input_json_delta", "partial_json": "{\"zone\":"}}),
            json!({"type": "content_block_delta", "index": 3,
                "delta": {"type": "input_json_delta", "partial_json": "\"UTC\"}"}}),
        ];
        events.extend(stop("tool_use"));

        let chunks = push_all(&mut round, &events);
        assert_eq!(
            chunks,
            [
                ReplyChunk::Reasoning("Need time".into()),
                ReplyChunk::Reasoning("\n\n".into()),
                ReplyChunk::Reasoning("Then call".into()),
            ]
        );

        let (end, replay) = round.finish().unwrap();
        assert_eq!(
            end,
            RoundEnd::Call(ToolCall {
                id: "toolu_1".into(),
                name: "getTime".into(),
                arguments_json: r#"{"zone":"UTC"}"#.into(),
            })
        );

        let blocks: Value = serde_json::from_str(&replay.unwrap()).unwrap();
        assert_eq!(
            blocks,
            json!([
                {"type": "thinking", "thinking": "Need time", "signature": "sig"},
                {"type": "thinking", "thinking": "Then call", "signature": ""},
                {"type": "redacted_thinking", "data": "opaque"},
                {"type": "tool_use", "id": "toolu_1", "name": "getTime", "input": {"zone": "UTC"}}
            ])
        );
    }

    #[test]
    fn a_call_without_input_gets_an_empty_object() {
        let mut round = Round::default();
        let mut events = vec![json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "tool_use", "id": "toolu_1", "name": "getTime", "input": {}}})];
        events.extend(stop("tool_use"));

        push_all(&mut round, &events);

        let (RoundEnd::Call(call), _) = round.finish().unwrap() else {
            panic!("expected a call");
        };
        assert_eq!(call.arguments_json, "{}");
    }

    #[test]
    fn refusals_limits_and_errors_fail() {
        let mut refused = Round::default();
        push_all(
            &mut refused,
            &[
                json!({"type": "message_delta", "delta": {"stop_reason": "refusal",
                    "stop_details": {"type": "refusal", "explanation": "Not allowed."}}}),
                json!({"type": "message_stop"}),
            ],
        );
        assert_eq!(
            refused.finish().unwrap_err().to_string(),
            "the model declined to answer: Not allowed."
        );

        let mut cut = Round::default();
        push_all(&mut cut, &stop("max_tokens"));
        assert!(
            cut.finish()
                .unwrap_err()
                .to_string()
                .contains("output token limit")
        );

        let mut failed = Round::default();
        let error = json!({"type": "error",
            "error": {"type": "overloaded_error", "message": "Overloaded"}});
        assert_eq!(
            failed.push(&error.to_string()).unwrap_err().to_string(),
            "the endpoint reported an error: Overloaded"
        );

        assert!(Round::default().finish().is_err());
    }

    #[test]
    fn rejects_extra_calls_and_mismatched_deltas() {
        let call = |index: usize| {
            json!({"type": "content_block_start", "index": index,
                "content_block": {"type": "tool_use", "id": "toolu_1", "name": "getTime"}})
            .to_string()
        };

        let mut twice = Round::default();
        twice.push(&call(0)).unwrap();
        assert!(twice.push(&call(1)).is_err());

        let mut mismatched = Round::default();
        mismatched.push(&call(0)).unwrap();
        let delta = json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "text_delta", "text": "hi"}});
        assert!(mismatched.push(&delta.to_string()).is_err());

        let orphan = json!({"type": "content_block_delta", "index": 4,
            "delta": {"type": "text_delta", "text": "hi"}});
        assert!(Round::default().push(&orphan.to_string()).is_err());
    }
}
