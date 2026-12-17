use std::sync::Arc;

use reqwest::{Client, Url};

use super::{
    anthropic::AnthropicMessages, chat_completions::ChatCompletions, responses::Responses,
};
use crate::domain::inference::{Provider, RemoteModels, Selection, llm::LlmProvider};

/// Streams from external endpoints. OpenAI uses the Responses API and Anthropic the Messages API.
/// Custom servers use the Responses API when the URL path ends in responses and Chat Completions
/// otherwise.
pub struct RemoteClient(pub Client);

impl RemoteModels for RemoteClient {
    fn provider(
        &self,
        selection: &Selection,
        key: Option<String>,
    ) -> anyhow::Result<Arc<dyn LlmProvider>> {
        let url: Url = selection.endpoint.parse()?;
        let model = selection.model.clone();

        if selection.provider == Provider::Anthropic {
            return Ok(Arc::new(AnthropicMessages::new(
                self.0.clone(),
                url,
                model,
                key,
            )));
        }

        if selection.provider == Provider::OpenAi || speaks_responses(&url) {
            return Ok(Arc::new(Responses::new(self.0.clone(), url, model, key)));
        }

        Ok(Arc::new(ChatCompletions::new(
            self.0.clone(),
            url,
            model,
            key,
        )))
    }
}

/// Whether the last path segment, ignoring one trailing slash, is responses.
fn speaks_responses(url: &Url) -> bool {
    let path = url.path();
    let path = path.strip_suffix('/').unwrap_or(path);

    path.rsplit('/').next() == Some("responses")
}

#[cfg(test)]
mod tests {
    use axum::{Router, routing::post};
    use futures_util::StreamExt;
    use serde_json::json;
    use uuid::Uuid;

    use super::*;
    use crate::domain::{
        chat::Role,
        inference::{
            Provider,
            llm::{ChatMessage, ModelRequest, ReplyChunk, RoundEnd, Thinking, ToolChoice},
        },
    };

    #[test]
    fn only_urls_ending_in_responses_use_the_responses_api() {
        for (url, expected) in [
            ("https://api.openai.com/v1/responses", true),
            ("https://api.openai.com/v1/responses/", true),
            ("https://example.org/v1/responses?api-version=1", true),
            ("https://api.openai.com/v1/chat/completions", false),
            ("https://api.openai.com/v1/chat/completions/", false),
            ("https://api.openai.com/v1/responses//", false),
            ("https://example.org/responses/v1", false),
            ("https://example.org/v1/my-responses", false),
            ("http://127.0.0.1:8080/", false),
        ] {
            assert_eq!(speaks_responses(&url.parse().unwrap()), expected, "{url}");
        }
    }

    #[tokio::test]
    async fn each_url_shape_streams_through_its_own_api() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let responses = || async {
            let delta = json!({"type": "response.output_text.delta", "delta": "hi"});
            let done = json!({"type": "response.completed", "response": {"output": []}});

            format!("data: {delta}\n\ndata: {done}\n\n")
        };
        let completions = || async {
            let frame = json!({"choices": [{"delta": {"content": "hi"}, "finish_reason": "stop"}]});

            format!("data: {frame}\n\ndata: [DONE]\n\n")
        };
        let router = Router::new()
            .route("/v1/responses", post(responses))
            .route("/v1/responses/", post(responses))
            .route("/v1/chat/completions", post(completions));

        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let history = [ChatMessage {
            role: Role::User,
            content: "Hi".into(),
        }];

        for path in ["v1/responses", "v1/responses/", "v1/chat/completions"] {
            let selection = Selection {
                revision: Uuid::now_v7(),
                provider: Provider::Custom,
                endpoint: format!("http://{addr}/{path}"),
                model: "gpt".into(),
                has_key: false,
            };

            let provider = RemoteClient(Client::new())
                .provider(&selection, None)
                .unwrap();
            let stream = provider
                .stream_chat(ModelRequest {
                    system_prompt: None,
                    history: &history,
                    exchanges: &[],
                    tools: &[],
                    choice: ToolChoice::None,
                    thinking: Thinking::Auto,
                })
                .await
                .unwrap();
            let chunks: anyhow::Result<Vec<_>> =
                stream.collect::<Vec<_>>().await.into_iter().collect();

            assert_eq!(
                chunks.unwrap(),
                [
                    ReplyChunk::Content("hi".into()),
                    ReplyChunk::End(RoundEnd::Answer)
                ],
                "{path}"
            );
        }
    }
}
