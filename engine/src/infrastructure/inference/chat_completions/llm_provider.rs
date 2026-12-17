use anyhow::Context;
use async_stream::try_stream;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Url};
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
    infrastructure::inference::{
        endpoint::{self, IDLE_TIMEOUT, Refusal},
        event_stream::Decoder,
    },
};

/// Streams replies from an endpoint that speaks Chat Completions. Thinking is requested through
/// the reasoning effort parameter unless with_thinking_budget is set.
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

    /// Posts one request. A response without a success status comes back as a refusal.
    async fn post(&self, body: &Value) -> anyhow::Result<Result<reqwest::Response, Refusal>> {
        endpoint::post(&self.http_client, &self.url, self.key.as_deref(), body).await
    }
}

#[async_trait]
impl LlmProvider for ChatCompletions {
    /// Streams one completion and validates its finish reason after the final SSE marker.
    /// A request with tools that the endpoint refuses over its reasoning effort is sent once
    /// more with reasoning off.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let mut body = request_body(&self.model, request, self.control);
        let mut outcome = self.post(&body).await?;

        if let Err(refusal) = &outcome
            && refuses_reasoning_with_tools(&body, refusal)
        {
            tracing::warn!(
                "{} refused reasoning with tools, retrying with reasoning off",
                self.model
            );

            body["reasoning_effort"] = json!("none");
            outcome = self.post(&body).await?;
        }

        let response = outcome.map_err(Refusal::into_error)?;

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

/// Whether the endpoint refused a request with tools because of its reasoning effort and has not
/// yet been asked with reasoning off.
fn refuses_reasoning_with_tools(body: &Value, refusal: &Refusal) -> bool {
    body.get("tools").is_some()
        && body["reasoning_effort"] != "none"
        && refusal.names_param("reasoning_effort")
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
    use std::sync::{Arc, Mutex};

    use axum::{Json, Router, http, routing::post};

    use super::*;
    use crate::domain::{
        chat::tool::{ToolCall, ToolDefinition},
        inference::llm::{ChatMessage, RoundEnd, ToolExchange},
    };

    /// Serves an endpoint that accepts tools only with reasoning off. When the flag is unset it
    /// refuses every request over its model instead. Returns its URL and the reasoning efforts
    /// it received.
    async fn endpoint(tools_need_reasoning_off: bool) -> (Url, Arc<Mutex<Vec<Value>>>) {
        let efforts = Arc::new(Mutex::new(Vec::new()));
        let seen = efforts.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let router = Router::new().route(
            "/generate",
            post(move |Json(body): Json<Value>| async move {
                seen.lock().unwrap().push(body["reasoning_effort"].clone());

                if !tools_need_reasoning_off {
                    let error = json!({"error": {"message": "Unknown model.", "param": "model"}});

                    return (http::StatusCode::BAD_REQUEST, error.to_string());
                }

                if body["reasoning_effort"] != "none" {
                    let error = json!({"error": {
                        "message": "Function tools with reasoning_effort are not supported.",
                        "type": "invalid_request_error",
                        "param": "reasoning_effort",
                        "code": null
                    }});

                    return (http::StatusCode::BAD_REQUEST, error.to_string());
                }

                let frame = json!({"choices":[{"delta":{"content":"hi"},"finish_reason":"stop"}]});

                (
                    http::StatusCode::OK,
                    format!("data: {frame}\n\ndata: [DONE]\n\n"),
                )
            }),
        );

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        (format!("http://{addr}/generate").parse().unwrap(), efforts)
    }

    async fn stream_with_tools(url: Url, thinking: Thinking) -> anyhow::Result<Vec<ReplyChunk>> {
        let history = [ChatMessage {
            role: Role::User,
            content: "Now?".into(),
        }];
        let tools = [ToolDefinition {
            name: "getTime".into(),
            description: "Current time".into(),
            input_schema: json!({"type": "object"}),
        }];

        let provider = ChatCompletions::new(Client::new(), url, "gemma".into(), None);
        let stream = provider
            .stream_chat(ModelRequest {
                system_prompt: None,
                history: &history,
                tools: &tools,
                exchanges: &[],
                choice: ToolChoice::Auto,
                thinking,
            })
            .await?;

        stream.collect::<Vec<_>>().await.into_iter().collect()
    }

    #[tokio::test]
    async fn tools_refused_over_reasoning_are_retried_with_reasoning_off() {
        for (thinking, first) in [
            (Thinking::Auto, Value::Null),
            (Thinking::High, json!("high")),
        ] {
            let (url, efforts) = endpoint(true).await;

            let chunks = stream_with_tools(url, thinking).await.unwrap();

            assert_eq!(
                chunks,
                [
                    ReplyChunk::Content("hi".into()),
                    ReplyChunk::End(RoundEnd::Answer)
                ]
            );
            assert_eq!(*efforts.lock().unwrap(), [first, json!("none")]);
        }
    }

    #[tokio::test]
    async fn other_refusals_fail_without_a_retry() {
        let (url, efforts) = endpoint(false).await;

        let error = stream_with_tools(url, Thinking::High).await.unwrap_err();

        assert!(error.to_string().contains("400 Bad Request"));
        assert!(error.to_string().contains("Unknown model."));
        assert_eq!(*efforts.lock().unwrap(), [json!("high")]);
    }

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
            replay: None,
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
