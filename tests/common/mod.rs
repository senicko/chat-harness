use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use sse::{
    application::chat_service::ChatService,
    domain::{
        llm::{ChatMessage, LlmProvider, TextStream},
        message_event_log::{
            EntryId, MessageEvent, MessageEventLog, MessageEventStream, MessageId,
        },
    },
    http::{AppState, router},
};
use tower::ServiceExt;

pub struct TestResponse {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub body: String,
}

pub fn app() -> Router {
    router(AppState {
        chat_service: Arc::new(ChatService::new(
            Arc::new(UnusedLlmProvider),
            Arc::new(EmptyEventLog),
        )),
    })
}

pub async fn send(app: Router, method: &str, uri: &str) -> TestResponse {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_owned());
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();

    TestResponse {
        status,
        content_type,
        body: String::from_utf8(body.to_vec()).unwrap(),
    }
}

struct UnusedLlmProvider;

#[async_trait]
impl LlmProvider for UnusedLlmProvider {
    async fn stream_chat(&self, _: &[ChatMessage]) -> anyhow::Result<TextStream> {
        unimplemented!()
    }
}

struct EmptyEventLog;

#[async_trait]
impl MessageEventLog for EmptyEventLog {
    async fn append(&self, _: MessageId, _: &MessageEvent) -> anyhow::Result<EntryId> {
        unimplemented!()
    }

    async fn exists(&self, _: MessageId) -> anyhow::Result<bool> {
        Ok(false)
    }

    fn read(&self, _: MessageId, _: Option<EntryId>) -> MessageEventStream {
        unimplemented!()
    }
}
