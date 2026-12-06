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
use serde::Deserialize;
use serde_json::json;

use crate::domain::{
    llm::{ChatMessage, Role},
    message_event_log::{EntryId, MessageEvent, MessageId},
};

use super::{AppState, problem::ProblemDetails};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", post(create_message_handler))
        .route("/{id}/events", get(message_events_handler))
}

#[derive(Deserialize)]
struct CreateMessageRequest {
    messages: Vec<MessageDto>,
}

#[derive(Deserialize)]
struct MessageDto {
    role: RoleDto,
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum RoleDto {
    User,
    Assistant,
}

impl From<MessageDto> for ChatMessage {
    fn from(message: MessageDto) -> Self {
        let role = match message.role {
            RoleDto::User => Role::User,
            RoleDto::Assistant => Role::Assistant,
        };

        Self {
            role,
            content: message.content,
        }
    }
}

async fn create_message_handler(
    State(state): State<AppState>,
    body: Result<Json<CreateMessageRequest>, JsonRejection>,
) -> Result<impl IntoResponse, ProblemDetails> {
    let Json(req) = body?;
    let messages = req.messages.into_iter().map(ChatMessage::from).collect();
    let id = state.chat_service.submit(messages).await?;

    Ok((StatusCode::ACCEPTED, Json(json!({ "id": id }))))
}

async fn message_events_handler(
    State(state): State<AppState>,
    path: Result<Path<MessageId>, PathRejection>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ProblemDetails> {
    let Path(message_id) = path?;

    let after = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);

    let events = state
        .chat_service
        .events(message_id, after)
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

// Every event carries JSON data, as browsers drop events without data.
fn to_sse(entry_id: EntryId, event: MessageEvent) -> Event {
    let (name, data) = match event {
        MessageEvent::Started => ("started", json!({})),
        MessageEvent::Delta(text) => ("delta", json!({ "text": text })),
        MessageEvent::Finished => ("finished", json!({})),
        MessageEvent::Failed => ("failed", json!({})),
    };

    Event::default()
        .id(entry_id)
        .event(name)
        .data(data.to_string())
}
