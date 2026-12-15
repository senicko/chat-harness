use anyhow::{Context, bail, ensure};
use serde::Deserialize;
use serde_json::Value;

use crate::domain::{
    chat::tool::ToolCall,
    inference::llm::{ReplyChunk, RoundEnd},
};

#[derive(Deserialize)]
struct Event {
    #[serde(default)]
    choices: Vec<Choice>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    #[serde(default)]
    index: usize,
    delta: Delta,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
    reasoning_content: Option<String>,
    tool_calls: Option<Vec<CallPart>>,
}

#[derive(Deserialize)]
struct CallPart {
    index: usize,
    id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    function: Option<FunctionPart>,
}

#[derive(Deserialize)]
struct FunctionPart {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Default)]
pub(super) struct Completion {
    call: Option<ToolCall>,
    finish_reason: Option<String>,
}

impl Completion {
    /// Returns visible deltas from one event and retains partial tool arguments until completion.
    pub fn push(&mut self, data: &str) -> anyhow::Result<Vec<ReplyChunk>> {
        let event: Event = serde_json::from_str(data).context("invalid completion event")?;

        if let Some(error) = event.error {
            bail!("the endpoint reported an error: {}", error_message(&error));
        }

        if event.choices.is_empty() {
            return Ok(vec![]);
        }

        ensure!(self.finish_reason.is_none(), "choice after finish");

        let [choice]: [Choice; 1] = event
            .choices
            .try_into()
            .ok()
            .context("expected one choice")?;

        ensure!(choice.index == 0, "unexpected choice index");

        let delta = choice.delta;
        let parts = delta.tool_calls.unwrap_or_default();

        ensure!(parts.len() <= 1, "multiple tool calls in a delta");

        for part in parts {
            self.add_part(part)?;
        }

        self.finish_reason = choice.finish_reason;

        Ok([
            delta
                .reasoning_content
                .filter(|s| !s.is_empty())
                .map(ReplyChunk::Reasoning),
            delta
                .content
                .filter(|s| !s.is_empty())
                .map(ReplyChunk::Content),
        ]
        .into_iter()
        .flatten()
        .collect())
    }

    /// Appends a fragment to the single allowed call and rejects conflicting identifiers.
    fn add_part(&mut self, part: CallPart) -> anyhow::Result<()> {
        ensure!(part.index == 0, "multiple tool calls in a round");
        ensure!(
            part.kind.as_deref().is_none_or(|k| k == "function"),
            "unsupported tool type"
        );

        let call = self.call.get_or_insert_with(|| ToolCall {
            id: String::new(),
            name: String::new(),
            arguments_json: String::new(),
        });

        if let Some(id) = part.id {
            ensure!(
                !id.is_empty()
                    && id.len() <= ToolCall::MAX_ID_BYTES
                    && (call.id.is_empty() || call.id == id),
                "invalid tool id"
            );

            call.id = id;
        }

        if let Some(function) = part.function {
            if let Some(name) = function.name {
                ensure!(
                    !name.is_empty() && (call.name.is_empty() || call.name == name),
                    "invalid tool name"
                );

                call.name = name;
            }

            if let Some(args) = function.arguments {
                ensure!(
                    call.arguments_json.len() + args.len() <= ToolCall::MAX_ARGUMENT_BYTES,
                    "tool arguments too long"
                );

                call.arguments_json.push_str(&args);
            }
        }

        Ok(())
    }

    /// Resolves the final outcome only when the finish reason agrees with the accumulated call.
    pub fn finish(self) -> anyhow::Result<RoundEnd> {
        match (self.finish_reason.as_deref(), self.call) {
            (Some("stop"), None) => Ok(RoundEnd::Answer),
            (Some("tool_calls"), Some(call)) if !call.id.is_empty() && !call.name.is_empty() => {
                Ok(RoundEnd::Call(call))
            }
            _ => bail!("incomplete or inconsistent completion"),
        }
    }
}

/// Reads the message of an error the endpoint sent in place of a completion.
fn error_message(error: &Value) -> String {
    error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| error.as_str())
        .map_or_else(|| error.to_string(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::inference::event_stream::Decoder;
    use serde_json::json;

    #[test]
    fn reasoning_then_content_and_usage_after_stop() {
        let mut completion = Completion::default();
        let role =
            r#"{"choices":[{"delta":{"role":"assistant","content":null,"reasoning_content":""}}]}"#;
        assert!(completion.push(role).unwrap().is_empty());

        let reply = r#"{"choices":[{"delta":{"content":"hi","reasoning_content":"hmm"},"finish_reason":"stop"}]}"#;
        assert_eq!(
            completion.push(reply).unwrap(),
            [
                ReplyChunk::Reasoning("hmm".into()),
                ReplyChunk::Content("hi".into())
            ]
        );
        assert!(
            completion
                .push(r#"{"choices":[],"usage":{}}"#)
                .unwrap()
                .is_empty()
        );
        assert_eq!(completion.finish().unwrap(), RoundEnd::Answer);
    }

    #[test]
    fn events_without_choices_are_skipped() {
        let mut completion = Completion::default();

        assert!(completion.push(r#"{"choices":[]}"#).unwrap().is_empty());
        assert!(
            completion
                .push(r#"{"choices":[],"prompt_filter_results":[]}"#)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn stream_errors_carry_the_endpoint_message() {
        let mut completion = Completion::default();
        let error = completion
            .push(r#"{"error":{"message":"rate limited","type":"limit"}}"#)
            .unwrap_err();

        assert!(error.to_string().contains("rate limited"));
        assert!(completion.push("not json").is_err());
    }

    #[test]
    fn assembles_a_call_across_byte_and_argument_boundaries() {
        let mut completion = Completion::default();
        let mut decoder = Decoder::default();
        let fragments = [
            "{", "\"time", "Z", "one", "\":", "\"", "Europe", "/", "Wars", "aw", "\"", "}",
        ];

        for (index, arguments) in fragments.into_iter().enumerate() {
            let mut delta = json!({"tool_calls":[{"index":0,"function":{"arguments":arguments}}]});
            if index == 0 {
                delta["tool_calls"][0]["id"] = json!("c1");
                delta["tool_calls"][0]["type"] = json!("function");
                delta["tool_calls"][0]["function"]["name"] = json!("getTime");
            }

            let event = json!({"choices":[{"delta":delta}]});
            for byte in format!("data: {event}\r\n\r\n").bytes() {
                for data in decoder.feed(&[byte]).unwrap() {
                    assert!(completion.push(&data).unwrap().is_empty());
                }
            }
        }

        completion
            .push(r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#)
            .unwrap();
        assert_eq!(
            completion.finish().unwrap(),
            RoundEnd::Call(ToolCall {
                id: "c1".into(),
                name: "getTime".into(),
                arguments_json: r#"{"timeZone":"Europe/Warsaw"}"#.into()
            })
        );
    }

    #[test]
    fn incomplete_or_conflicting_finishes_are_rejected() {
        for reason in [json!("length"), json!("tool_calls"), json!(null)] {
            let mut completion = Completion::default();
            completion
                .push(&json!({"choices":[{"delta":{},"finish_reason":reason}]}).to_string())
                .unwrap();
            assert!(completion.finish().is_err());
        }

        let mut completion = Completion::default();
        completion.push(r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"x","arguments":"{}"}}]},"finish_reason":"stop"}]}"#).unwrap();
        assert!(completion.finish().is_err());
    }

    #[test]
    fn rejects_conflicts_extra_calls_and_oversized_arguments() {
        for part in [
            json!({"index":1}),
            json!({"index":0, "id":"different"}),
            json!({"index":0, "function":{"name":"different"}}),
            json!({"index":0, "function":{"arguments":"x".repeat(ToolCall::MAX_ARGUMENT_BYTES)}}),
        ] {
            let mut completion = Completion::default();
            completion.push(r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"x","arguments":"{"}}]}}]}"#).unwrap();

            let invalid = json!({"choices":[{"delta":{"tool_calls":[part]}}]});
            assert!(completion.push(&invalid.to_string()).is_err());
        }
    }
}
