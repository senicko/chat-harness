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

/// Streams replies from an endpoint that speaks the Responses API without keeping state on it.
pub struct Responses {
    http_client: Client,
    url: Url,
    model: String,
    key: Option<String>,
}

impl Responses {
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
impl LlmProvider for Responses {
    /// Streams one response and resolves its outcome at the completed event. A request that the
    /// endpoint refuses over the reasoning summary is sent once more without one.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let mut body = request_body(&self.model, request)?;
        let post = |body: Value| async move {
            endpoint::post(&self.http_client, &self.url, self.key.as_deref(), &body).await
        };
        let mut outcome = post(body.clone()).await?;

        if let Err(refusal) = &outcome
            && body["reasoning"].get("summary").is_some()
            && refusal.names_param("reasoning.summary")
        {
            tracing::warn!(
                "{} refused a reasoning summary, retrying without one",
                self.model
            );

            if let Some(reasoning) = body["reasoning"].as_object_mut() {
                reasoning.remove("summary");
            }

            outcome = post(body).await?;
        }

        let response = outcome.map_err(endpoint::Refusal::into_error)?;

        let stream = try_stream! {
            let mut chunks = response.bytes_stream();
            let mut decoder = Decoder::default();
            let mut round = Round::default();

            while !round.completed() {
                let chunk = timeout(IDLE_TIMEOUT, chunks.next())
                    .await
                    .context("inference endpoint stopped sending")?
                    .context("stream ended before the response completed")?
                    .context("failed to read the response stream")?;

                for data in decoder.feed(&chunk)? {
                    if data == "[DONE]" {
                        continue;
                    }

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

/// Encodes chat history followed by this turn's calls and their results as input items.
fn request_body(model: &str, request: ModelRequest<'_>) -> anyhow::Result<Value> {
    let mut input = Vec::new();

    for message in request.history {
        let role = match message.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };

        input.push(json!({"type": "message", "role": role, "content": message.content}));
    }

    for exchange in request.exchanges {
        push_exchange(&mut input, exchange)?;
    }

    let mut body = json!({
        "model": model,
        "stream": true,
        "store": false,
        "input": input,
    });

    if let Some(prompt) = request.system_prompt {
        body["instructions"] = json!(prompt);
    }

    body["reasoning"] = match request.thinking {
        Thinking::Auto => json!({"summary": "auto"}),
        Thinking::Off => json!({"effort": "none"}),
        level => json!({"effort": effort(level), "summary": "auto"}),
    };

    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.input_schema,
                    "strict": false
                })
            })
            .collect();

        body["tool_choice"] = match request.choice {
            ToolChoice::Auto => json!("auto"),
            ToolChoice::None => json!("none"),
        };
        body["parallel_tool_calls"] = json!(false);
    }

    Ok(body)
}

/// Adds the output items that led to a call, its result and any rules that follow the result.
fn push_exchange(input: &mut Vec<Value>, exchange: &ToolExchange) -> anyhow::Result<()> {
    let call = &exchange.call;

    if let Some(replay) = &exchange.replay {
        let items: Vec<Value> =
            serde_json::from_str(replay).context("invalid replay data for a tool call")?;

        input.extend(items);
    } else {
        if !exchange.preamble.is_empty() {
            input.push(json!({
                "type": "message", "role": "assistant", "content": exchange.preamble
            }));
        }

        input.push(json!({
            "type": "function_call",
            "call_id": call.id,
            "name": call.name,
            "arguments": call.arguments_json
        }));
    }

    input.push(json!({
        "type": "function_call_output",
        "call_id": call.id,
        "output": exchange.result_json
    }));

    if let Some(instructions) = &exchange.instructions {
        input.push(json!({"type": "message", "role": "developer", "content": instructions}));
    }

    Ok(())
}

fn effort(level: Thinking) -> &'static str {
    match level {
        Thinking::Auto | Thinking::Medium => "medium",
        Thinking::Off => "none",
        Thinking::Low => "low",
        Thinking::High => "high",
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
                id: "c1".into(),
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
            "gpt",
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
    fn history_and_prompt_become_stateless_input() {
        let body = body(&[], ToolChoice::Auto, Thinking::Auto);

        assert_eq!(body["model"], "gpt");
        assert_eq!(body["stream"], true);
        assert_eq!(body["store"], false);
        assert!(body.get("previous_response_id").is_none());
        assert_eq!(body["instructions"], "Use tools for current facts.");
        assert_eq!(
            body["input"],
            json!([
                {"type": "message", "role": "user", "content": "Hi"},
                {"type": "message", "role": "assistant", "content": "Hello"}
            ])
        );
    }

    #[test]
    fn tools_use_the_function_shape_with_one_call_at_a_time() {
        let auto = body(&[], ToolChoice::Auto, Thinking::Auto);

        assert_eq!(
            auto["tools"],
            json!([{
                "type": "function", "name": "getTime", "description": "Current time",
                "parameters": {"type": "object"}, "strict": false
            }])
        );
        assert_eq!(auto["tool_choice"], "auto");
        assert_eq!(auto["parallel_tool_calls"], false);
        assert_eq!(
            body(&[], ToolChoice::None, Thinking::Auto)["tool_choice"],
            "none"
        );

        let without_tools = request_body(
            "gpt",
            ModelRequest {
                system_prompt: None,
                history: &history(),
                exchanges: &[],
                tools: &[],
                choice: ToolChoice::None,
                thinking: Thinking::Auto,
            },
        )
        .unwrap();
        assert!(without_tools.get("tools").is_none());
        assert!(without_tools.get("tool_choice").is_none());
        assert!(without_tools.get("instructions").is_none());
    }

    #[test]
    fn exchanges_round_trip_as_call_output_and_developer_rules() {
        let body = body(
            &[exchange("Checking.", None)],
            ToolChoice::None,
            Thinking::Auto,
        );

        assert_eq!(
            body["input"].as_array().unwrap()[2..],
            [
                json!({"type": "message", "role": "assistant", "content": "Checking."}),
                json!({
                    "type": "function_call", "call_id": "c1", "name": "getTime", "arguments": "{}"
                }),
                json!({
                    "type": "function_call_output", "call_id": "c1",
                    "output": r#"{"timeZone":"UTC"}"#
                }),
                json!({"type": "message", "role": "developer", "content": "Name the time zone."}),
            ]
        );

        let silent = super::tests::body(&[exchange("", None)], ToolChoice::None, Thinking::Auto);
        assert_eq!(silent["input"][2]["type"], "function_call");
    }

    #[test]
    fn replayed_output_items_replace_the_rebuilt_call() {
        let items = json!([
            {"type": "reasoning", "id": "rs1", "summary": [], "encrypted_content": "opaque"},
            {"type": "function_call", "id": "fc1", "call_id": "c1", "name": "getTime", "arguments": "{}"}
        ]);
        let replay = Some(items.to_string());

        let body = body(
            &[exchange("ignored", replay)],
            ToolChoice::Auto,
            Thinking::High,
        );
        let input = body["input"].as_array().unwrap();

        assert_eq!(input[2..4], items.as_array().unwrap()[..]);
        assert_eq!(input[4]["type"], "function_call_output");
        assert_eq!(input[5]["role"], "developer");
        assert_eq!(input.len(), 6);

        let broken = request_body(
            "gpt",
            ModelRequest {
                system_prompt: None,
                history: &[],
                exchanges: &[exchange("", Some("not json".into()))],
                tools: &[],
                choice: ToolChoice::None,
                thinking: Thinking::Auto,
            },
        );
        assert!(broken.is_err());
    }

    #[test]
    fn thinking_levels_become_reasoning_efforts_with_summaries() {
        for (thinking, reasoning) in [
            (Thinking::Auto, json!({"summary": "auto"})),
            (Thinking::Off, json!({"effort": "none"})),
            (Thinking::Low, json!({"effort": "low", "summary": "auto"})),
            (
                Thinking::Medium,
                json!({"effort": "medium", "summary": "auto"}),
            ),
            (Thinking::High, json!({"effort": "high", "summary": "auto"})),
        ] {
            assert_eq!(
                body(&[], ToolChoice::Auto, thinking)["reasoning"],
                reasoning,
                "{thinking:?}"
            );
        }
    }

    /// Serves a Responses endpoint that streams a reasoned tool call and refuses reasoning
    /// summaries when asked to. Returns its URL and the bodies it received.
    async fn endpoint(refuse_summaries: bool) -> (Url, Arc<Mutex<Vec<Value>>>) {
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let seen = bodies.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let router = Router::new().route(
            "/v1/responses",
            post(move |Json(body): Json<Value>| async move {
                let asks_summary = body["reasoning"].get("summary").is_some();

                seen.lock().unwrap().push(body);

                if refuse_summaries && asks_summary {
                    let error = json!({"error": {
                        "message": "Reasoning summaries are not available.",
                        "type": "invalid_request_error",
                        "param": "reasoning.summary",
                        "code": "unsupported_value"
                    }});

                    return (http::StatusCode::BAD_REQUEST, error.to_string());
                }

                let reasoning = json!({
                    "type": "reasoning", "id": "rs1", "summary": [], "encrypted_content": "opaque"
                });
                let call = json!({
                    "type": "function_call", "id": "fc1", "call_id": "c1",
                    "name": "getTime", "arguments": ""
                });
                let events = [
                    json!({"type": "response.created", "response": {"status": "in_progress"}}),
                    json!({"type": "response.output_item.added", "item": reasoning}),
                    json!({"type": "response.reasoning_summary_text.delta", "delta": "Need time"}),
                    json!({"type": "response.output_item.added", "item": call}),
                    json!({
                        "type": "response.function_call_arguments.delta",
                        "item_id": "fc1", "delta": "{}"
                    }),
                    json!({"type": "response.completed", "response": {
                        "status": "completed", "output": [reasoning, call]
                    }}),
                ];
                let stream = events
                    .iter()
                    .map(|event| format!("event: {}\ndata: {event}\n\n", event["type"]))
                    .collect::<String>();

                (http::StatusCode::OK, stream)
            }),
        );

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        (
            format!("http://{addr}/v1/responses").parse().unwrap(),
            bodies,
        )
    }

    async fn stream(url: Url) -> anyhow::Result<Vec<ReplyChunk>> {
        let history = history();
        let tools = tools();

        let provider = Responses::new(Client::new(), url, "gpt".into(), Some("sk-test".into()));
        let stream = provider
            .stream_chat(ModelRequest {
                system_prompt: None,
                history: &history,
                exchanges: &[],
                tools: &tools,
                choice: ToolChoice::Auto,
                thinking: Thinking::High,
            })
            .await?;

        stream.collect::<Vec<_>>().await.into_iter().collect()
    }

    #[tokio::test]
    async fn streams_a_reasoned_call_with_its_replay_data() {
        let (url, bodies) = endpoint(false).await;

        let chunks = stream(url).await.unwrap();

        let [reasoning, ReplyChunk::Replay(replay), end] = chunks.as_slice() else {
            panic!("unexpected chunks {chunks:?}");
        };

        assert_eq!(*reasoning, ReplyChunk::Reasoning("Need time".into()));
        assert_eq!(
            *end,
            ReplyChunk::End(RoundEnd::Call(ToolCall {
                id: "c1".into(),
                name: "getTime".into(),
                arguments_json: "{}".into()
            }))
        );

        let items: Value = serde_json::from_str(replay).unwrap();
        assert_eq!(items[0]["encrypted_content"], "opaque");
        assert_eq!(bodies.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn refused_summaries_are_retried_without_one() {
        let (url, bodies) = endpoint(true).await;

        assert!(stream(url).await.is_ok());

        let reasoning: Vec<_> = bodies
            .lock()
            .unwrap()
            .iter()
            .map(|body| body["reasoning"].clone())
            .collect();
        assert_eq!(
            reasoning,
            [
                json!({"effort": "high", "summary": "auto"}),
                json!({"effort": "high"})
            ]
        );
    }

    #[tokio::test]
    async fn refusals_and_streams_without_a_terminal_event_fail() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = Router::new()
            .route(
                "/refused/responses",
                post(|| async { (http::StatusCode::UNAUTHORIZED, "bad key") }),
            )
            .route(
                "/cut/responses",
                post(|| async {
                    let delta = json!({"type": "response.output_text.delta", "delta": "hi"});

                    format!("data: {delta}\n\n")
                }),
            );

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let refused = stream(format!("http://{addr}/refused/responses").parse().unwrap())
            .await
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "inference endpoint returned 401 Unauthorized: bad key"
        );

        let cut = stream(format!("http://{addr}/cut/responses").parse().unwrap())
            .await
            .unwrap_err();
        assert!(cut.to_string().contains("before the response completed"));
    }
}
