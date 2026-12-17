use anyhow::Context;
use async_stream::try_stream;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::round::Round;
use crate::{
    domain::{
        chat::Role,
        inference::llm::{
            LlmProvider, ModelRequest, ReplyChunk, ReplyStream, Thinking, ToolChoice, ToolExchange,
        },
    },
    infrastructure::inference::{
        endpoint::{self, IDLE_TIMEOUT},
        event_stream::Decoder,
    },
};

const API_VERSION: &str = "2026-10-21";

/// The most tokens one reply may use, thinking included.
const MAX_TOKENS: u32 = 64_000;

/// Streams replies from the Claude Messages API.
pub struct AnthropicMessages {
    http_client: Client,
    url: Url,
    model: String,
    key: Option<String>,
}

impl AnthropicMessages {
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
        }
    }
}

#[async_trait]
impl LlmProvider for AnthropicMessages {
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let body = request_body(&self.model, request)?;
        let mut post = self
            .http_client
            .post(self.url.clone())
            .header("anthropic-version", API_VERSION);

        if let Some(key) = &self.key {
            post = post.header("x-api-key", key);
        }

        let response = endpoint::send(post, &body)
            .await?
            .map_err(endpoint::Refusal::into_error)?;

        let stream = try_stream! {
            let mut chunks = response.bytes_stream();
            let mut decoder = Decoder::default();
            let mut round = Round::default();

            while !round.completed() {
                let chunk = timeout(IDLE_TIMEOUT, chunks.next())
                    .await
                    .context("inference endpoint stopped sending")?
                    .context("stream ended before the message stopped")?
                    .context("failed to read the message stream")?;

                for data in decoder.feed(&chunk)? {
                    for chunk in round.push(&data)? {
                        yield chunk;
                    }
                }
            }

            let (end, replay) = round.finish()?;

            if let Some(replay) = replay {
                yield ReplyChunk::Replay(replay);
            }

            yield ReplyChunk::End(end);
        };

        Ok(Box::pin(stream))
    }
}

/// Encodes chat history followed by this turn's calls and their results as messages.
fn request_body(model: &str, request: ModelRequest<'_>) -> anyhow::Result<Value> {
    let mut messages = Vec::new();

    for message in request.history {
        if message.content.is_empty() {
            continue;
        }

        let role = match message.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };

        messages.push(json!({"role": role, "content": message.content}));
    }

    for exchange in request.exchanges {
        push_exchange(&mut messages, exchange)?;
    }

    let mut body = json!({
        "model": model,
        "max_tokens": MAX_TOKENS,
        "stream": true,
        "messages": messages,
    });

    if let Some(prompt) = request.system_prompt {
        body["system"] = json!(prompt);
    }

    if request.thinking != Thinking::Off {
        body["thinking"] = json!({"type": "adaptive", "display": "summarized"});
    }

    if let Some(effort) = effort(request.thinking) {
        body["output_config"] = json!({"effort": effort});
    }

    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.input_schema
                })
            })
            .collect();

        body["tool_choice"] = match request.choice {
            ToolChoice::Auto => json!({"type": "auto", "disable_parallel_tool_use": true}),
            ToolChoice::None => json!({"type": "none"}),
        };
    }

    Ok(body)
}

/// Adds the assistant blocks that led to a call, then its result and any rules that follow it.
fn push_exchange(messages: &mut Vec<Value>, exchange: &ToolExchange) -> anyhow::Result<()> {
    let call = &exchange.call;

    let content = match &exchange.replay {
        Some(replay) => {
            serde_json::from_str(replay).context("invalid replay data for a tool call")?
        }
        None => {
            let input: Value =
                serde_json::from_str(&call.arguments_json).context("invalid tool arguments")?;
            let mut blocks = Vec::new();

            if !exchange.preamble.is_empty() {
                blocks.push(json!({"type": "text", "text": exchange.preamble}));
            }

            blocks.push(json!({
                "type": "tool_use", "id": call.id, "name": call.name, "input": input
            }));

            Value::Array(blocks)
        }
    };

    messages.push(json!({"role": "assistant", "content": content}));

    let mut result = vec![json!({
        "type": "tool_result", "tool_use_id": call.id, "content": exchange.result_json
    })];

    if let Some(instructions) = &exchange.instructions {
        result.push(json!({"type": "text", "text": instructions}));
    }

    messages.push(json!({"role": "user", "content": result}));

    Ok(())
}

/// Maps a thinking level to an effort. Models that always think use the lowest effort when
/// thinking is off.
fn effort(level: Thinking) -> Option<&'static str> {
    match level {
        Thinking::Auto => None,
        Thinking::Off | Thinking::Low => Some("low"),
        Thinking::Medium => Some("medium"),
        Thinking::High => Some("high"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{Json, Router, http, routing::post};

    use super::*;
    use crate::domain::{
        chat::tool::{ToolCall, ToolDefinition},
        inference::llm::{ChatMessage, RoundEnd},
    };

    fn history() -> [ChatMessage; 2] {
        [
            ChatMessage {
                role: Role::User,
                content: "Hi".into(),
            },
            ChatMessage {
                role: Role::Assistant,
                content: "Hello".into(),
            },
        ]
    }

    fn tools() -> [ToolDefinition; 1] {
        [ToolDefinition {
            name: "getTime".into(),
            description: "Current time".into(),
            input_schema: json!({"type": "object"}),
        }]
    }

    fn exchange(preamble: &str, replay: Option<String>) -> ToolExchange {
        ToolExchange {
            preamble: preamble.into(),
            call: ToolCall {
                id: "toolu_1".into(),
                name: "getTime".into(),
                arguments_json: "{}".into(),
            },
            result_json: r#"{"timeZone":"UTC"}"#.into(),
            instructions: Some("Name the time zone.".into()),
            replay,
        }
    }

    fn body(exchanges: &[ToolExchange], choice: ToolChoice, thinking: Thinking) -> Value {
        request_body(
            "claude",
            ModelRequest {
                system_prompt: Some("Use tools for current facts."),
                history: &history(),
                exchanges,
                tools: &tools(),
                choice,
                thinking,
            },
        )
        .unwrap()
    }

    #[test]
    fn history_and_prompt_become_messages() {
        let body = body(&[], ToolChoice::Auto, Thinking::Auto);

        assert_eq!(body["model"], "claude");
        assert_eq!(body["stream"], true);
        assert_eq!(body["max_tokens"], MAX_TOKENS);
        assert_eq!(body["system"], "Use tools for current facts.");
        assert_eq!(
            body["messages"],
            json!([
                {"role": "user", "content": "Hi"},
                {"role": "assistant", "content": "Hello"}
            ])
        );
    }

    #[test]
    fn tools_allow_one_call_at_a_time() {
        let auto = body(&[], ToolChoice::Auto, Thinking::Auto);

        assert_eq!(
            auto["tools"],
            json!([{
                "name": "getTime", "description": "Current time",
                "input_schema": {"type": "object"}
            }])
        );
        assert_eq!(
            auto["tool_choice"],
            json!({"type": "auto", "disable_parallel_tool_use": true})
        );
        assert_eq!(
            body(&[], ToolChoice::None, Thinking::Auto)["tool_choice"],
            json!({"type": "none"})
        );
    }

    #[test]
    fn exchanges_become_tool_use_and_tool_result_turns() {
        let body = body(
            &[exchange("Checking.", None)],
            ToolChoice::None,
            Thinking::Auto,
        );

        assert_eq!(
            body["messages"].as_array().unwrap()[2..],
            [
                json!({"role": "assistant", "content": [
                    {"type": "text", "text": "Checking."},
                    {"type": "tool_use", "id": "toolu_1", "name": "getTime", "input": {}}
                ]}),
                json!({"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "toolu_1",
                        "content": r#"{"timeZone":"UTC"}"#},
                    {"type": "text", "text": "Name the time zone."}
                ]}),
            ]
        );
    }

    #[test]
    fn replayed_blocks_replace_the_rebuilt_call() {
        let blocks = json!([
            {"type": "thinking", "thinking": "Need time", "signature": "sig"},
            {"type": "tool_use", "id": "toolu_1", "name": "getTime", "input": {}}
        ]);

        let body = body(
            &[exchange("ignored", Some(blocks.to_string()))],
            ToolChoice::Auto,
            Thinking::High,
        );

        assert_eq!(body["messages"][2]["content"], blocks);
        assert_eq!(body["messages"][3]["content"][0]["type"], "tool_result");
    }

    #[test]
    fn thinking_levels_become_adaptive_thinking_and_effort() {
        let thinking = json!({"type": "adaptive", "display": "summarized"});

        for (level, expected_thinking, expected_effort) in [
            (Thinking::Auto, thinking.clone(), Value::Null),
            (Thinking::Off, Value::Null, json!({"effort": "low"})),
            (Thinking::Low, thinking.clone(), json!({"effort": "low"})),
            (
                Thinking::Medium,
                thinking.clone(),
                json!({"effort": "medium"}),
            ),
            (Thinking::High, thinking.clone(), json!({"effort": "high"})),
        ] {
            let body = body(&[], ToolChoice::Auto, level);

            assert_eq!(body["thinking"], expected_thinking, "{level:?}");
            assert_eq!(body["output_config"], expected_effort, "{level:?}");
        }
    }

    #[tokio::test]
    async fn streams_a_call_with_the_api_key_and_version() {
        let headers = Arc::new(Mutex::new(Vec::new()));
        let seen = headers.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let router = Router::new().route(
            "/v1/messages",
            post(
                move |request_headers: http::HeaderMap, Json(_): Json<Value>| async move {
                    seen.lock().unwrap().push((
                        request_headers["x-api-key"].to_str().unwrap().to_owned(),
                        request_headers["anthropic-version"]
                            .to_str()
                            .unwrap()
                            .to_owned(),
                    ));

                    [
                        json!({"type": "message_start", "message": {"id": "msg_1"}}),
                        json!({"type": "content_block_start", "index": 0,
                            "content_block": {"type": "tool_use", "id": "toolu_1",
                                "name": "getTime", "input": {}}}),
                        json!({"type": "content_block_delta", "index": 0,
                            "delta": {"type": "input_json_delta", "partial_json": "{}"}}),
                        json!({"type": "content_block_stop", "index": 0}),
                        json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}}),
                        json!({"type": "message_stop"}),
                    ]
                    .iter()
                    .map(|event| format!("event: {}\ndata: {event}\n\n", event["type"]))
                    .collect::<String>()
                },
            ),
        );

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let history = history();
        let tools = tools();
        let provider = AnthropicMessages::new(
            Client::new(),
            format!("http://{addr}/v1/messages").parse().unwrap(),
            "claude".into(),
            Some("sk-ant-test".into()),
        );
        let chunks: anyhow::Result<Vec<_>> = provider
            .stream_chat(ModelRequest {
                system_prompt: None,
                history: &history,
                exchanges: &[],
                tools: &tools,
                choice: ToolChoice::Auto,
                thinking: Thinking::Auto,
            })
            .await
            .unwrap()
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect();

        let chunks = chunks.unwrap();
        let [ReplyChunk::Replay(_), end] = chunks.as_slice() else {
            panic!("unexpected chunks {chunks:?}");
        };

        assert_eq!(
            *end,
            ReplyChunk::End(RoundEnd::Call(ToolCall {
                id: "toolu_1".into(),
                name: "getTime".into(),
                arguments_json: "{}".into()
            }))
        );
        assert_eq!(
            *headers.lock().unwrap(),
            [("sk-ant-test".to_owned(), API_VERSION.to_owned())]
        );
    }
}
