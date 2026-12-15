use anyhow::Context;
use async_stream::try_stream;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde_json::{Value, json};

use crate::domain::llm::{LlmProvider, ModelRequest, ReplyChunk, ReplyStream, Role, ToolChoice};

use super::{completion::Completion, event_stream::Decoder};

pub struct ChatCompletions {
    http_client: Client,
    url: Url,
    model: String,
    key: Option<String>,
    thinking: bool,
}

impl ChatCompletions {
    pub(super) fn new(
        http_client: Client,
        url: Url,
        model: String,
        key: Option<String>,
        thinking: bool,
    ) -> Self {
        Self {
            http_client,
            url,
            model,
            key,
            thinking,
        }
    }
}

#[async_trait]
impl LlmProvider for ChatCompletions {
    /// Streams one completion and validates its finish reason after the final SSE marker.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let mut body = request_body(&self.model, request);
        if !self.thinking {
            body.as_object_mut().unwrap().remove("chat_template_kwargs");
        }
        let mut post = self.http_client.post(self.url.clone());
        if let Some(key) = &self.key {
            post = post.bearer_auth(key);
        }
        let response = post
            .json(&body)
            .send()
            .await
            .context("failed to reach inference endpoint")?
            .error_for_status()
            .context("inference endpoint returned an error status")?;

        let stream = try_stream! {
            let mut chunks = response.bytes_stream();
            let mut decoder = Decoder::default();
            let mut completion = Completion::default();

            'response: loop {
                let chunk = chunks.next().await.context("stream ended before [DONE]")?
                    .context("failed to read llama.cpp response")?;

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

/// Encodes chat history followed by this turn’s assistant calls and matching tool results.
fn request_body(model: &str, request: ModelRequest<'_>) -> Value {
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
    }

    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": messages,
        "chat_template_kwargs": { "enable_thinking": true },
    });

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        llm::{ChatMessage, ToolExchange},
        tool::{ToolCall, ToolDefinition},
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
        }];

        let body = request_body(
            "gemma",
            ModelRequest {
                system_prompt: Some("Use tools for current facts."),
                history: &history,
                tools: &tools,
                exchanges: &exchanges,
                choice: ToolChoice::None,
            },
        );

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
    }
}
