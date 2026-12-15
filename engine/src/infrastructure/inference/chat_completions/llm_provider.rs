use std::time::Duration;

use anyhow::{Context, bail};
use async_stream::try_stream;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Response, Url};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::completion::Completion;
use crate::{
    domain::{
        chat::Role,
        inference::llm::{
            LlmProvider, ModelRequest, ReplyChunk, ReplyStream, Thinking, ToolChoice,
        },
    },
    infrastructure::inference::event_stream::Decoder,
};

/// How long a stream may go without data before it fails.
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// The longest part of an error response kept for diagnostics.
const MAX_ERROR_BYTES: usize = 2048;

pub struct ChatCompletions {
    http_client: Client,
    url: Url,
    model: String,
    key: Option<String>,
    control: ThinkingControl,
}

/// How a request asks the model to think.
#[derive(Clone, Copy)]
enum ThinkingControl {
    /// The reasoning effort parameter, left out when the model decides.
    ReasoningEffort,
    /// The chat template switch with a token budget, as llama-server expects.
    TemplateBudget,
}

impl ChatCompletions {
    pub(in crate::infrastructure::inference) fn new(
        http_client: Client,
        url: Url,
        model: String,
        key: Option<String>,
    ) -> Self {
        Self {
            http_client,
            url,
            model,
            key,
            control: ThinkingControl::ReasoningEffort,
        }
    }

    /// Asks for thinking through the chat template and a token budget instead of the reasoning
    /// effort parameter.
    pub(in crate::infrastructure::inference) fn with_thinking_budget(mut self) -> Self {
        self.control = ThinkingControl::TemplateBudget;

        self
    }
}

#[async_trait]
impl LlmProvider for ChatCompletions {
    /// Streams one completion and validates its finish reason after the final SSE marker.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let body = request_body(&self.model, request, self.control);
        let mut post = self.http_client.post(self.url.clone());

        if let Some(key) = &self.key {
            post = post.bearer_auth(key);
        }

        let response = post
            .json(&body)
            .send()
            .await
            .context("failed to reach inference endpoint")?;
        let status = response.status();

        if !status.is_success() {
            let detail = error_body(response).await;
            bail!("inference endpoint returned {status}: {detail}");
        }

        let stream = try_stream! {
            let mut chunks = response.bytes_stream();
            let mut decoder = Decoder::default();
            let mut completion = Completion::default();

            'response: loop {
                let chunk = timeout(IDLE_TIMEOUT, chunks.next())
                    .await
                    .context("inference endpoint stopped sending")?
                    .context("stream ended before [DONE]")?
                    .context("failed to read the completion stream")?;

                for data in decoder.feed(&chunk)? {
                    if data == "[DONE]" {
                        break 'response;
                    }

                    for chunk in completion.push(&data)? {
                        yield chunk;
                    }
                }
            }

            yield ReplyChunk::End(completion.finish()?);
        };

        Ok(Box::pin(stream))
    }
}

/// Reads the start of an error response as text.
async fn error_body(response: Response) -> String {
    let mut body = Vec::new();
    let mut chunks = response.bytes_stream();

    while body.len() < MAX_ERROR_BYTES {
        match chunks.next().await {
            Some(Ok(chunk)) => body.extend_from_slice(&chunk),
            Some(Err(error)) => {
                tracing::debug!("could not read an error response: {error}");
                break;
            }
            None => break,
        }
    }

    body.truncate(MAX_ERROR_BYTES);

    String::from_utf8_lossy(&body).trim().to_owned()
}

/// Encodes chat history followed by this turn’s assistant calls and matching tool results.
fn request_body(model: &str, request: ModelRequest<'_>, control: ThinkingControl) -> Value {
    let mut messages = Vec::new();

    if let Some(prompt) = request.system_prompt {
        messages.push(json!({"role": "system", "content": prompt}));
    }

    for message in request.history {
        let role = match message.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };

        messages.push(json!({"role": role, "content": message.content}));
    }

    for exchange in request.exchanges {
        let call = &exchange.call;

        messages.push(json!({
            "role": "assistant",
            "content": (!exchange.preamble.is_empty()).then_some(&exchange.preamble),
            "tool_calls": [{
                "id": call.id,
                "type": "function",
                "function": { "name": call.name, "arguments": call.arguments_json }
            }]
        }));
        messages.push(json!({
            "role": "tool",
            "tool_call_id": call.id,
            "content": exchange.result_json
        }));

        if let Some(instructions) = &exchange.instructions {
            messages.push(json!({"role": "system", "content": instructions}));
        }
    }

    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": messages,
    });

    match (control, request.thinking) {
        (ThinkingControl::ReasoningEffort, Thinking::Auto) => {}
        (ThinkingControl::ReasoningEffort, level) => {
            body["reasoning_effort"] = json!(effort(level));
        }
        (ThinkingControl::TemplateBudget, level) => {
            body["chat_template_kwargs"] = json!({ "enable_thinking": level != Thinking::Off });

            if let Some(budget) = budget(level) {
                body["thinking_budget_tokens"] = json!(budget);
            }
        }
    }

    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.input_schema
                    }
                })
            })
            .collect();

        body["tool_choice"] = match request.choice {
            ToolChoice::Auto => json!("auto"),
            ToolChoice::None => json!("none"),
        };
        body["parallel_tool_calls"] = json!(false);
    }

    body
}

fn effort(level: Thinking) -> &'static str {
    match level {
        Thinking::Auto | Thinking::Medium => "medium",
        Thinking::Off => "none",
        Thinking::Low => "low",
        Thinking::High => "high",
    }
}

/// The most tokens a model may think for at each level. None leaves thinking unlimited.
fn budget(level: Thinking) -> Option<u32> {
    match level {
        Thinking::Auto | Thinking::Off => None,
        Thinking::Low => Some(512),
        Thinking::Medium => Some(2048),
        Thinking::High => Some(4096),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        chat::tool::{ToolCall, ToolDefinition},
        inference::llm::{ChatMessage, ToolExchange},
    };

    #[test]
    fn tools_and_continuation_use_correlated_ids_and_json_strings() {
        let history = [ChatMessage {
            role: Role::User,
            content: "Now?".into(),
        }];
        let tools = [ToolDefinition {
            name: "getTime".into(),
            description: "Current time".into(),
            input_schema: json!({"type": "object"}),
        }];
        let exchanges = [ToolExchange {
            preamble: String::new(),
            call: ToolCall {
                id: "c1".into(),
                name: "getTime".into(),
                arguments_json: "{}".into(),
            },
            result_json: r#"{"timeZone":"UTC"}"#.into(),
            instructions: Some("Name the time zone.".into()),
        }];

        let body = request_body(
            "gemma",
            ModelRequest {
                system_prompt: Some("Use tools for current facts."),
                history: &history,
                tools: &tools,
                exchanges: &exchanges,
                choice: ToolChoice::None,
                thinking: Thinking::Auto,
            },
            ThinkingControl::ReasoningEffort,
        );

        assert!(body.get("reasoning_effort").is_none());
        assert!(body.get("chat_template_kwargs").is_none());

        assert_eq!(body["tool_choice"], "none");
        assert_eq!(
            body["tools"][0]["function"],
            json!({
                "name": "getTime", "parameters": {"type": "object"}, "description":"Current time"
            })
        );

        assert_eq!(body["messages"][1]["content"], "Now?");
        assert_eq!(
            body["messages"][2],
            json!({
                "role": "assistant", "content":null, "tool_calls":[{
                    "id":"c1", "type":"function", "function":{"name":"getTime","arguments":"{}"}
                }]
            })
        );
        assert_eq!(
            body["messages"][3],
            json!({
                "role":"tool", "tool_call_id":"c1", "content": exchanges[0].result_json
            })
        );
        assert_eq!(
            body["messages"][4],
            json!({"role": "system", "content": "Name the time zone."})
        );
    }

    #[test]
    fn thinking_levels_become_budgets_locally_and_efforts_remotely() {
        let history = [ChatMessage {
            role: Role::User,
            content: "Hi".into(),
        }];
        let body = |thinking, control| {
            request_body(
                "gemma",
                ModelRequest {
                    system_prompt: None,
                    history: &history,
                    tools: &[],
                    exchanges: &[],
                    choice: ToolChoice::None,
                    thinking,
                },
                control,
            )
        };

        let off = body(Thinking::Off, ThinkingControl::TemplateBudget);
        assert_eq!(
            off["chat_template_kwargs"],
            json!({ "enable_thinking": false })
        );
        assert!(off.get("thinking_budget_tokens").is_none());

        let low = body(Thinking::Low, ThinkingControl::TemplateBudget);
        assert_eq!(
            low["chat_template_kwargs"],
            json!({ "enable_thinking": true })
        );
        assert_eq!(low["thinking_budget_tokens"], 512);

        let auto = body(Thinking::Auto, ThinkingControl::TemplateBudget);
        assert!(auto.get("thinking_budget_tokens").is_none());

        assert_eq!(
            body(Thinking::High, ThinkingControl::ReasoningEffort)["reasoning_effort"],
            "high"
        );
        assert_eq!(
            body(Thinking::Off, ThinkingControl::ReasoningEffort)["reasoning_effort"],
            "none"
        );
    }
}
