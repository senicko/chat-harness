use crate::domain::{
    chat::{
        Chat, ChatId, ChatSummary, Message, MessageId, MessagePart, MessageStatus, SendNow,
        Submission,
    },
    llm::Role,
    message_event_log::MessageEvent,
};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub(crate) struct ChatDto {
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
pub(crate) struct MessageDto {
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

pub(crate) fn event_data(event: MessageEvent) -> (&'static str, Value) {
    match event {
        MessageEvent::Started => ("started", json!({})),
        MessageEvent::Reasoning(text) => ("reasoning", json!({ "text": text })),
        MessageEvent::Delta(text) => ("delta", json!({ "text": text })),
        MessageEvent::Tool(activity) => ("tool", json!(activity)),
        MessageEvent::Interrupted => ("interrupted", json!({})),
        MessageEvent::Finished => ("finished", json!({})),
        MessageEvent::Failed => ("failed", json!({})),
    }
}

impl From<Submission> for MessageDto {
    fn from(result: Submission) -> Self {
        match result {
            Submission::Started(message)
            | Submission::Queued(message)
            | Submission::Duplicate(message) => message.into(),
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(super) enum ReplyAction {
    InterruptRequested,
    Started,
    Stale,
}

impl From<SendNow> for ReplyAction {
    fn from(result: SendNow) -> Self {
        match result {
            SendNow::Interrupt(_) => Self::InterruptRequested,
            SendNow::Started(_) => Self::Started,
            SendNow::Stale => Self::Stale,
        }
    }
}

impl From<bool> for ReplyAction {
    fn from(interrupted: bool) -> Self {
        if interrupted {
            Self::InterruptRequested
        } else {
            Self::Stale
        }
    }
}
