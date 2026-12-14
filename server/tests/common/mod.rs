use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderValue, Request, StatusCode, header},
};
use sse::{
    application::{
        chat_service::ChatService, generation_coordinator::GenerationCoordinator,
        tool_registry::ToolRegistry, turn_runner::TurnRunner,
    },
    domain::{
        chat::{
            Chat, ChatId, ChatRepository, ChatSummary, Message, MessageId, MessagePart,
            MessageRepository, ReplyOutcome, SendNow, Submission,
        },
        llm::{LlmProvider, ModelRequest, ReplyStream},
        message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
    },
    http::{AppState, router},
};
use tower::ServiceExt;

pub struct TestResponse {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub body: String,
}

pub const ALLOWED_ORIGIN: &str = "tauri://localhost";

pub fn app() -> Router {
    router(
        AppState {
            chat_service: Arc::new(ChatService::new(
                Arc::new(EmptyChatRepository),
                Arc::new(UnusedMessageRepository),
                Arc::new(GenerationCoordinator::new(
                    Arc::new(UnusedMessageRepository),
                    Arc::new(EmptyEventLog),
                    Arc::new(TurnRunner::new(
                        Arc::new(UnusedLlmProvider),
                        ToolRegistry::default(),
                    )),
                )),
                Arc::new(EmptyEventLog),
            )),
        },
        vec![HeaderValue::from_static(ALLOWED_ORIGIN)],
    )
}

/// Sends a CORS preflight request and returns the allowed origin from the response.
pub async fn preflight(
    app: Router,
    uri: &str,
    origin: &str,
    method: &str,
    headers: &str,
) -> Option<String> {
    let request = Request::builder()
        .method("OPTIONS")
        .uri(uri)
        .header(header::ORIGIN, origin)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, method)
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, headers)
        .body(Body::empty())
        .unwrap();

    allowed_origin(app, request).await
}

/// Sends a GET request from an origin and returns the allowed origin from the response.
pub async fn get_from(app: Router, uri: &str, origin: &str) -> Option<String> {
    let request = Request::builder()
        .uri(uri)
        .header(header::ORIGIN, origin)
        .body(Body::empty())
        .unwrap();

    allowed_origin(app, request).await
}

async fn allowed_origin(app: Router, request: Request<Body>) -> Option<String> {
    let response = app.oneshot(request).await.unwrap();

    response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .map(|value| value.to_str().unwrap().to_owned())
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

struct EmptyChatRepository;

#[async_trait]
impl ChatRepository for EmptyChatRepository {
    async fn create(&self, _: &Chat) -> anyhow::Result<()> {
        unimplemented!()
    }

    async fn find(&self, _: ChatId) -> anyhow::Result<Option<Chat>> {
        Ok(None)
    }

    async fn list(&self) -> anyhow::Result<Vec<ChatSummary>> {
        Ok(Vec::new())
    }
}

struct UnusedMessageRepository;

#[async_trait]
impl MessageRepository for UnusedMessageRepository {
    async fn find(&self, _: MessageId) -> anyhow::Result<Option<Message>> {
        Ok(None)
    }

    async fn list(&self, _: ChatId) -> anyhow::Result<Vec<Message>> {
        unimplemented!()
    }

    async fn submit(&self, _: &Message, _: MessageId) -> anyhow::Result<Submission> {
        unimplemented!()
    }

    async fn send_now(
        &self,
        _: ChatId,
        _: MessageId,
        _: Option<MessageId>,
        _: MessageId,
    ) -> anyhow::Result<SendNow> {
        unimplemented!()
    }

    async fn finish_and_advance(
        &self,
        _: ChatId,
        _: MessageId,
        _: &[MessagePart],
        _: ReplyOutcome,
        _: MessageId,
    ) -> anyhow::Result<Option<Message>> {
        unimplemented!()
    }

    async fn fail_all_generating(&self) -> anyhow::Result<Vec<MessageId>> {
        unimplemented!()
    }
}

struct UnusedLlmProvider;

#[async_trait]
impl LlmProvider for UnusedLlmProvider {
    async fn stream_chat(&self, _: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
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
