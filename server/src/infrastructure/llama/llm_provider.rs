use anyhow::{Context, anyhow};
use async_stream::try_stream;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde_json::{Value, json};

use crate::domain::llm::{ChatMessage, LlmProvider, ReplyChunk, ReplyStream, Role};

use super::sse::Decoder;

pub struct LlamaLlmProvider {
    http_client: Client,
    url: Url,
    model: String,
}

impl LlamaLlmProvider {
    pub fn new(http_client: Client, url: Url, model: String) -> Self {
        Self {
            http_client,
            url,
            model,
        }
    }
}

#[async_trait]
impl LlmProvider for LlamaLlmProvider {
    async fn stream_chat(&self, messages: &[ChatMessage]) -> anyhow::Result<ReplyStream> {
        let messages: Vec<Value> = messages
            .iter()
            .map(|message| {
                json!({
                    "role": role_name(message.role),
                    "content": message.content,
                })
            })
            .collect();

        let response = self
            .http_client
            .post(self.url.clone())
            .json(&json!({
                "model": self.model,
                "stream": true,
                "messages": messages,
                "chat_template_kwargs": { "enable_thinking": true },
            }))
            .send()
            .await
            .context("failed to reach llama.cpp")?
            .error_for_status()
            .context("llama.cpp returned an error status")?;

        let stream = try_stream! {
            let mut chunks = response.bytes_stream();
            let mut decoder = Decoder::default();

            'response: loop {
                let chunk = chunks
                    .next()
                    .await
                    .context("stream ended before [DONE]")?
                    .context("failed to read llama.cpp response")?;

                for data in decoder.feed(&chunk) {
                    if data == "[DONE]" {
                        break 'response;
                    }

                    let message: Value = serde_json::from_str(&data)
                        .with_context(|| format!("invalid JSON in llama.cpp event: {data}"))?;

                    if let Some(error) = message.get("error") {
                        Err(anyhow!("llama.cpp stream: {error}"))?;
                    }

                    for chunk in reply_chunks(&message) {
                        yield chunk;
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }
}

/// Returns the chunks carried by a streamed chat completion event.
fn reply_chunks(event: &Value) -> Vec<ReplyChunk> {
    let delta = &event["choices"][0]["delta"];
    let text = |field: &str| {
        delta[field]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };

    [
        text("reasoning_content").map(ReplyChunk::Reasoning),
        text("content").map(ReplyChunk::Content),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ReplyChunk, reply_chunks};

    #[test]
    fn reasoning_comes_before_content() {
        let event = json!({
            "choices": [{ "delta": { "content": "hi", "reasoning_content": "hmm" } }]
        });

        assert_eq!(
            reply_chunks(&event),
            [
                ReplyChunk::Reasoning("hmm".to_owned()),
                ReplyChunk::Content("hi".to_owned()),
            ]
        );
    }

    #[test]
    fn empty_and_missing_text_is_skipped() {
        let event = json!({
            "choices": [{ "delta": { "role": "assistant", "content": null, "reasoning_content": "" } }]
        });

        assert!(reply_chunks(&event).is_empty());
    }
}
