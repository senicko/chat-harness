use anyhow::{Context, bail, ensure};
use serde::Deserialize;
use serde_json::Value;

use crate::domain::{
    chat::tool::ToolCall,
    inference::llm::{ReplyChunk, RoundEnd},
};

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    delta: Option<String>,
    item_id: Option<String>,
    item: Option<Item>,
    arguments: Option<String>,
    response: Option<Value>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    call_id: Option<String>,
    name: Option<String>,
    arguments: Option<String>,
}

/// One streamed response, assembled into visible deltas and a single outcome.
#[derive(Default)]
pub(super) struct Round {
    call: Option<ToolCall>,
    /// The output item that carries the call.
    call_item: Option<String>,
    /// Whether reasoning text was already emitted.
    reasoned: bool,
    /// The output items of a completed response.
    output: Option<Vec<Value>>,
}

impl Round {
    /// Returns visible deltas from one event and keeps partial tool arguments until the response
    /// completes. Failed, incomplete and error events become errors with the endpoint message.
    pub fn push(&mut self, data: &str) -> anyhow::Result<Vec<ReplyChunk>> {
        let event: Event = serde_json::from_str(data).context("invalid response event")?;

        ensure!(self.output.is_none(), "event after the response completed");

        let delta = event.delta.filter(|delta| !delta.is_empty());

        let chunk = match event.kind.as_str() {
            "response.output_text.delta" => delta.map(ReplyChunk::Content),
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => {
                self.reasoned |= delta.is_some();

                delta.map(ReplyChunk::Reasoning)
            }
            "response.reasoning_summary_part.added" if self.reasoned => {
                Some(ReplyChunk::Reasoning("\n\n".into()))
            }
            "response.output_item.added" => {
                self.start_call(event.item.context("missing output item")?)?;

                None
            }
            "response.function_call_arguments.delta" => {
                self.extend_arguments(event.item_id.as_deref(), &delta.unwrap_or_default())?;

                None
            }
            "response.function_call_arguments.done" => {
                self.check_item(event.item_id.as_deref())?;
                self.settle_arguments(event.arguments)?;

                None
            }
            "response.output_item.done" => {
                self.end_call(event.item.context("missing output item")?)?;

                None
            }
            "response.completed" => {
                let response = event.response.context("missing response")?;
                let output = response
                    .get("output")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();

                self.output = Some(output);

                None
            }
            "response.failed" => {
                let response = event.response.unwrap_or_default();

                bail!(
                    "the endpoint reported an error: {}",
                    error_message(&response["error"])
                );
            }
            "response.incomplete" => {
                let response = event.response.unwrap_or_default();
                let reason = response["incomplete_details"]["reason"]
                    .as_str()
                    .unwrap_or("unknown");

                bail!("the response is incomplete: {reason}");
            }
            "error" => {
                bail!(
                    "the endpoint reported an error: {}",
                    event.message.as_deref().unwrap_or("unknown error")
                );
            }
            _ => None,
        };

        Ok(chunk.into_iter().collect())
    }

    /// Whether the endpoint sent the terminal event of a successful response.
    pub fn completed(&self) -> bool {
        self.output.is_some()
    }

    /// Opens the single allowed call when a function call item starts.
    fn start_call(&mut self, item: Item) -> anyhow::Result<()> {
        if item.kind != "function_call" {
            return Ok(());
        }

        ensure!(self.call.is_none(), "multiple tool calls in a round");

        let id = item.call_id.unwrap_or_default();
        let name = item.name.unwrap_or_default();
        let arguments = item.arguments.unwrap_or_default();

        ensure!(
            !id.is_empty() && id.len() <= ToolCall::MAX_ID_BYTES,
            "invalid tool id"
        );
        ensure!(!name.is_empty(), "invalid tool name");
        ensure!(
            arguments.len() <= ToolCall::MAX_ARGUMENT_BYTES,
            "tool arguments too long"
        );

        self.call_item = item.id;
        self.call = Some(ToolCall {
            id,
            name,
            arguments_json: arguments,
        });

        Ok(())
    }

    /// Checks that an event belongs to the open call.
    fn check_item(&self, item_id: Option<&str>) -> anyhow::Result<()> {
        ensure!(self.call.is_some(), "tool arguments without a call");
        ensure!(
            item_id
                .zip(self.call_item.as_deref())
                .is_none_or(|(id, expected)| id == expected),
            "multiple tool calls in a round"
        );

        Ok(())
    }

    fn extend_arguments(&mut self, item_id: Option<&str>, delta: &str) -> anyhow::Result<()> {
        self.check_item(item_id)?;

        let call = self
            .call
            .as_mut()
            .context("tool arguments without a call")?;

        ensure!(
            call.arguments_json.len() + delta.len() <= ToolCall::MAX_ARGUMENT_BYTES,
            "tool arguments too long"
        );

        call.arguments_json.push_str(delta);

        Ok(())
    }

    /// Accepts the final arguments of the call when they agree with the streamed deltas.
    fn settle_arguments(&mut self, arguments: Option<String>) -> anyhow::Result<()> {
        let call = self
            .call
            .as_mut()
            .context("tool arguments without a call")?;

        let Some(arguments) = arguments else {
            return Ok(());
        };

        ensure!(
            arguments.len() <= ToolCall::MAX_ARGUMENT_BYTES,
            "tool arguments too long"
        );
        ensure!(
            call.arguments_json.is_empty() || call.arguments_json == arguments,
            "conflicting tool arguments"
        );

        call.arguments_json = arguments;

        Ok(())
    }

    /// Checks a finished function call item against the open call.
    fn end_call(&mut self, item: Item) -> anyhow::Result<()> {
        if item.kind != "function_call" {
            return Ok(());
        }

        self.check_item(item.id.as_deref())?;

        let call = self.call.as_ref().context("tool call without a start")?;

        ensure!(
            item.call_id.as_ref().is_none_or(|id| *id == call.id),
            "invalid tool id"
        );
        ensure!(
            item.name.as_ref().is_none_or(|name| *name == call.name),
            "invalid tool name"
        );

        self.settle_arguments(item.arguments)
    }

    /// Resolves the outcome of a completed response. A call comes with the output items to send
    /// back when the response reasoned before it.
    pub fn finish(self) -> anyhow::Result<(RoundEnd, Option<String>)> {
        let output = self
            .output
            .context("stream ended before the response completed")?;

        let Some(call) = self.call else {
            return Ok((RoundEnd::Answer, None));
        };

        let reasoned = output.iter().any(|item| item["type"] == "reasoning");
        let calls: Vec<_> = output
            .iter()
            .filter(|item| item["type"] == "function_call")
            .collect();
        let carries_call =
            matches!(calls.as_slice(), [item] if item["call_id"] == call.id.as_str());
        let replay = (reasoned && carries_call)
            .then(|| serde_json::to_string(&output))
            .transpose()?;

        Ok((RoundEnd::Call(call), replay))
    }
}

/// Reads the message of an error the endpoint reported for a response.
fn error_message(error: &Value) -> String {
    error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .map_or_else(|| error.to_string(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::infrastructure::inference::event_stream::Decoder;

    fn completed(output: Value) -> String {
        json!({"type": "response.completed", "response": {"status": "completed", "output": output}})
            .to_string()
    }

    fn call_added(item_id: &str, call_id: &str) -> String {
        json!({
            "type": "response.output_item.added",
            "output_index": 1,
            "item": {
                "type": "function_call", "id": item_id, "call_id": call_id,
                "name": "getTime", "arguments": ""
            }
        })
        .to_string()
    }

    fn arguments(item_id: &str, delta: &str) -> String {
        json!({"type": "response.function_call_arguments.delta", "item_id": item_id, "delta": delta})
            .to_string()
    }

    #[test]
    fn text_only_answer() {
        let mut round = Round::default();

        for event in [
            json!({"type": "response.created", "response": {"status": "in_progress"}}),
            json!({"type": "response.output_item.added", "item": {"type": "message", "id": "m1"}}),
        ] {
            assert!(round.push(&event.to_string()).unwrap().is_empty());
        }

        let delta = json!({"type": "response.output_text.delta", "item_id": "m1", "delta": "hi"});
        assert_eq!(
            round.push(&delta.to_string()).unwrap(),
            [ReplyChunk::Content("hi".into())]
        );

        let done = json!({"type": "response.output_text.done", "item_id": "m1", "text": "hi"});
        assert!(round.push(&done.to_string()).unwrap().is_empty());
        assert!(!round.completed());

        round
            .push(&completed(json!([{"type": "message"}])))
            .unwrap();
        assert!(round.completed());
        assert_eq!(round.finish().unwrap(), (RoundEnd::Answer, None));
    }

    #[test]
    fn reasoning_summary_then_text() {
        let mut round = Round::default();
        let summary = |delta: &str| {
            json!({"type": "response.reasoning_summary_text.delta", "delta": delta}).to_string()
        };
        let part = json!({"type": "response.reasoning_summary_part.added", "summary_index": 0})
            .to_string();

        assert!(round.push(&part).unwrap().is_empty());
        assert_eq!(
            round.push(&summary("Thinking")).unwrap(),
            [ReplyChunk::Reasoning("Thinking".into())]
        );
        assert_eq!(
            round.push(&part).unwrap(),
            [ReplyChunk::Reasoning("\n\n".into())]
        );
        assert_eq!(
            round.push(&summary("More")).unwrap(),
            [ReplyChunk::Reasoning("More".into())]
        );

        let delta = json!({"type": "response.output_text.delta", "delta": "Paris"});
        assert_eq!(
            round.push(&delta.to_string()).unwrap(),
            [ReplyChunk::Content("Paris".into())]
        );

        round
            .push(&completed(
                json!([{"type": "reasoning"}, {"type": "message"}]),
            ))
            .unwrap();
        assert_eq!(round.finish().unwrap(), (RoundEnd::Answer, None));
    }

    #[test]
    fn assembles_a_call_across_byte_and_argument_boundaries() {
        let mut round = Round::default();
        let mut decoder = Decoder::default();
        let mut events = vec![call_added("fc1", "c1")];

        for delta in ["{", "\"time", "Zone\":", "\"Europe", "/Warsaw\"", "}"] {
            events.push(arguments("fc1", delta));
        }

        let arguments = r#"{"timeZone":"Europe/Warsaw"}"#;
        events.push(
            json!({
                "type": "response.function_call_arguments.done",
                "item_id": "fc1", "arguments": arguments
            })
            .to_string(),
        );
        events.push(
            json!({
                "type": "response.output_item.done",
                "item": {
                    "type": "function_call", "id": "fc1", "call_id": "c1",
                    "name": "getTime", "arguments": arguments
                }
            })
            .to_string(),
        );

        for event in events {
            for byte in format!("event: x\ndata: {event}\r\n\r\n").bytes() {
                for data in decoder.feed(&[byte]).unwrap() {
                    assert!(round.push(&data).unwrap().is_empty());
                }
            }
        }

        round
            .push(&completed(
                json!([{"type": "function_call", "call_id": "c1"}]),
            ))
            .unwrap();

        let call = ToolCall {
            id: "c1".into(),
            name: "getTime".into(),
            arguments_json: arguments.into(),
        };
        assert_eq!(round.finish().unwrap(), (RoundEnd::Call(call), None));
    }

    #[test]
    fn a_call_after_reasoning_keeps_the_output_for_replay() {
        let mut round = Round::default();
        let output = json!([
            {"type": "reasoning", "id": "rs1", "summary": [], "encrypted_content": "opaque"},
            {"type": "function_call", "id": "fc1", "call_id": "c1", "name": "getTime", "arguments": "{}"}
        ]);

        round.push(&call_added("fc1", "c1")).unwrap();
        round.push(&arguments("fc1", "{}")).unwrap();
        round.push(&completed(output.clone())).unwrap();

        let (end, replay) = round.finish().unwrap();
        assert!(matches!(end, RoundEnd::Call(call) if call.arguments_json == "{}"));
        assert_eq!(
            serde_json::from_str::<Value>(&replay.unwrap()).unwrap(),
            output
        );
    }

    #[test]
    fn rejects_extra_calls_conflicts_and_oversized_parts() {
        for invalid in [
            call_added("fc2", "c2"),
            arguments("fc2", "}"),
            arguments("fc1", &"x".repeat(ToolCall::MAX_ARGUMENT_BYTES)),
            json!({
                "type": "response.function_call_arguments.done", "item_id": "fc1", "arguments": "{}"
            })
            .to_string(),
            json!({
                "type": "response.output_item.done",
                "item": {"type": "function_call", "id": "fc1", "call_id": "other"}
            })
            .to_string(),
        ] {
            let mut round = Round::default();
            round.push(&call_added("fc1", "c1")).unwrap();
            round.push(&arguments("fc1", "{")).unwrap();

            assert!(round.push(&invalid).is_err(), "{invalid}");
        }

        let long_id = "c".repeat(ToolCall::MAX_ID_BYTES + 1);
        for invalid in [
            call_added("fc1", ""),
            call_added("fc1", &long_id),
            arguments("fc1", "{"),
        ] {
            assert!(Round::default().push(&invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn failed_incomplete_and_error_events_carry_the_endpoint_message() {
        for (event, message) in [
            (
                json!({"type": "response.failed", "response": {
                    "status": "failed",
                    "error": {"code": "server_error", "message": "The model failed."}
                }}),
                "The model failed.",
            ),
            (
                json!({"type": "response.incomplete", "response": {
                    "status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}
                }}),
                "max_output_tokens",
            ),
            (
                json!({"type": "error", "code": "rate_limit", "message": "Slow down.", "param": null}),
                "Slow down.",
            ),
        ] {
            let error = Round::default().push(&event.to_string()).unwrap_err();

            assert!(error.to_string().contains(message), "{error}");
        }

        assert!(Round::default().push("not json").is_err());
    }

    #[test]
    fn streams_that_end_early_or_continue_after_completion_are_rejected() {
        let mut round = Round::default();
        round
            .push(&json!({"type": "response.output_text.delta", "delta": "hi"}).to_string())
            .unwrap();
        assert!(round.finish().is_err());

        let mut round = Round::default();
        round.push(&completed(json!([]))).unwrap();
        assert!(round.push(&completed(json!([]))).is_err());
    }
}
