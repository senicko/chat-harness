use std::convert::Infallible;

use axum::{
    Json, Router,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderMap, StatusCode},
    response::{
        IntoResponse,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use futures_util::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::domain::{
    chat::{
        Chat, ChatId, ChatSummary, Message, MessageId, MessagePart, MessageStatus, SendNow,
        Submission,
    },
    llm::Role,
    message_event_log::{EntryId, MessageEvent},
};

use super::{AppState, problem::ProblemDetails};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_chats_handler).post(create_chat_handler))
        .route(
            "/{id}/messages",
            get(list_messages_handler).post(send_message_handler),
        )
        .route(
            "/{chat_id}/messages/{message_id}/events",
            get(message_events_handler),
        )
        .route("/{chat_id}/messages/{message_id}/stop", post(stop_handler))
        .route(
            "/{chat_id}/messages/{queued_id}/send-now",
            post(send_now_handler),
        )
}

#[derive(Deserialize)]
struct CreateChatRequest {
    title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SendMessageRequest {
    content: String,
    client_request_id: Option<uuid::Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SendNowRequest {
    expected_reply_id: Option<MessageId>,
}

#[derive(Serialize)]
struct ChatDto {
    id: ChatId,
    title: String,
    generating: bool,
}

impl From<Chat> for ChatDto {
    fn from(chat: Chat) -> Self {
        Self {
            id: chat.id,
            title: chat.title,
            generating: false,
        }
    }
}

impl From<ChatSummary> for ChatDto {
    fn from(summary: ChatSummary) -> Self {
        Self {
            generating: summary.generating,
            ..Self::from(summary.chat)
        }
    }
}

#[derive(Serialize)]
struct MessageDto {
    #[serde(rename = "clientRequestId", skip_serializing_if = "Option::is_none")]
    client_request_id: Option<uuid::Uuid>,
    id: MessageId,
    role: RoleDto,
    content: String,
    reasoning: String,
    parts: Vec<MessagePart>,
    status: StatusDto,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum RoleDto {
    User,
    Assistant,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum StatusDto {
    Queued,
    Interrupted,
    Generating,
    Completed,
    Failed,
}

impl From<Message> for MessageDto {
    fn from(message: Message) -> Self {
        let role = match message.role {
            Role::User => RoleDto::User,
            Role::Assistant => RoleDto::Assistant,
        };

        let status = match message.status {
            MessageStatus::Queued => StatusDto::Queued,
            MessageStatus::Interrupted => StatusDto::Interrupted,
            MessageStatus::Generating => StatusDto::Generating,
            MessageStatus::Completed => StatusDto::Completed,
            MessageStatus::Failed => StatusDto::Failed,
        };

        Self {
            id: message.id,
            client_request_id: message.client_request_id,
            role,
            content: message.content,
            reasoning: message.reasoning,
            parts: message.parts,
            status,
        }
    }
}

async fn create_chat_handler(
    State(state): State<AppState>,
    body: Result<Json<CreateChatRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ProblemDetails> {
    let Json(req) = body?;
    let chat = state.chat_service.create_chat(req.title).await?;

    Ok((StatusCode::CREATED, Json(ChatDto::from(chat))))
}

async fn list_chats_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<ChatDto>>, ProblemDetails> {
    let chats = state.chat_service.list_chats().await?;

    Ok(Json(chats.into_iter().map(ChatDto::from).collect()))
}

async fn list_messages_handler(
    State(state): State<AppState>,
    path: Result<Path<ChatId>, PathRejection>,
) -> Result<Json<Vec<MessageDto>>, ProblemDetails> {
    let Path(chat_id) = path?;
    let messages = state.chat_service.list_messages(chat_id).await?;

    Ok(Json(messages.into_iter().map(MessageDto::from).collect()))
}

async fn send_message_handler(
    State(state): State<AppState>,
    path: Result<Path<ChatId>, PathRejection>,
    body: Result<Json<SendMessageRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ProblemDetails> {
    let Path(chat_id) = path?;
    let Json(req) = body?;
    let result = state
        .chat_service
        .send(chat_id, req.content, req.client_request_id)
        .await?;
    let (status, message) = match result {
        Submission::Started(message) | Submission::Queued(message) => {
            (StatusCode::ACCEPTED, message)
        }
        Submission::Duplicate(message) => (StatusCode::OK, message),
    };

    Ok((status, Json(MessageDto::from(message))))
}

async fn stop_handler(
    State(state): State<AppState>,
    path: Result<Path<(ChatId, MessageId)>, PathRejection>,
) -> Result<impl IntoResponse, ProblemDetails> {
    let Path((chat_id, reply_id)) = path?;
    let (status, action) = if state.chat_service.stop(chat_id, reply_id) {
        (StatusCode::ACCEPTED, "interruptRequested")
    } else {
        (StatusCode::OK, "stale")
    };

    Ok((status, Json(json!({ "action": action }))))
}

async fn send_now_handler(
    State(state): State<AppState>,
    path: Result<Path<(ChatId, MessageId)>, PathRejection>,
    body: Result<Json<SendNowRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ProblemDetails> {
    let Path((chat_id, queued_id)) = path?;
    let Json(req) = body?;
    let result = state
        .chat_service
        .send_now(chat_id, queued_id, req.expected_reply_id)
        .await?;
    let (status, action) = match result {
        SendNow::Interrupt(_) => (StatusCode::ACCEPTED, "interruptRequested"),
        SendNow::Started(_) => (StatusCode::ACCEPTED, "started"),
        SendNow::Stale => (StatusCode::OK, "stale"),
    };

    Ok((status, Json(json!({ "action": action }))))
}

async fn message_events_handler(
    State(state): State<AppState>,
    path: Result<Path<(ChatId, MessageId)>, PathRejection>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ProblemDetails> {
    let Path((chat_id, message_id)) = path?;

    let after = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);

    let events = state
        .chat_service
        .events(chat_id, message_id, after)
        .await?
        .take_while(|item| {
            if let Err(e) = item {
                tracing::error!(error = format!("{e:#}"), "message event stream failed");
            }

            std::future::ready(item.is_ok())
        })
        .filter_map(|item| std::future::ready(item.ok()))
        .map(|(entry_id, event)| Ok(to_sse(entry_id, event)));

    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}

/// Encodes a browser event with a resumable cursor and a JSON payload, including empty events.
fn to_sse(entry_id: EntryId, event: MessageEvent) -> Event {
    let (name, data) = match event {
        MessageEvent::Started => ("started", json!({})),
        MessageEvent::Reasoning(text) => ("reasoning", json!({ "text": text })),
        MessageEvent::Delta(text) => ("delta", json!({ "text": text })),
        MessageEvent::Tool(activity) => ("tool", json!(activity)),
        MessageEvent::Interrupted => ("interrupted", json!({})),
        MessageEvent::Finished => ("finished", json!({})),
        MessageEvent::Failed => ("failed", json!({})),
    };

    Event::default()
        .id(entry_id)
        .event(name)
        .data(data.to_string())
}
