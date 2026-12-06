use anyhow::{Context, anyhow};
use async_stream::try_stream;
use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde_json::{Value, json};

use crate::domain::llm::{ChatMessage, LlmProvider, Role, TextStream};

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
    async fn stream_chat(&self, messages: &[ChatMessage]) -> anyhow::Result<TextStream> {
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

                    if let Some(text) = message["choices"][0]["delta"]["content"].as_str() {
                        if !text.is_empty() {
                            yield text.to_owned();
                        }
                    }
                }
            }
        };

        Ok(Box::pin(stream))
    }
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}
