use crate::domain::{
    chat::{ChatId, Message, MessageId, MessagePart, MessageStatus, ReplyOutcome},
    llm::Role,
};
use anyhow::anyhow;
use sqlx::{FromRow, types::Json};

#[derive(FromRow)]
pub(super) struct MessageRow {
    client_request_id: Option<uuid::Uuid>,
    id: MessageId,
    chat_id: ChatId,
    role: String,
    content: String,
    reasoning: String,
    parts: Json<Vec<MessagePart>>,
    status: String,
}

impl TryFrom<MessageRow> for Message {
    type Error = anyhow::Error;

    fn try_from(row: MessageRow) -> anyhow::Result<Self> {
        Ok(Self {
            id: row.id,
            client_request_id: row.client_request_id,
            chat_id: row.chat_id,
            role: decode_role(&row.role)?,
            content: row.content,
            reasoning: row.reasoning,
            parts: row.parts.0,
            status: decode_status(&row.status)?,
        })
    }
}

fn decode_role(role: &str) -> anyhow::Result<Role> {
    match role {
        "user" => Ok(Role::User),
        "assistant" => Ok(Role::Assistant),
        other => Err(anyhow!("unknown message role: {other}")),
    }
}

fn decode_status(status: &str) -> anyhow::Result<MessageStatus> {
    match status {
        "queued" => Ok(MessageStatus::Queued),
        "interrupted" => Ok(MessageStatus::Interrupted),
        "generating" => Ok(MessageStatus::Generating),
        "completed" => Ok(MessageStatus::Completed),
        "failed" => Ok(MessageStatus::Failed),
        other => Err(anyhow!("unknown message status: {other}")),
    }
}

pub(super) fn final_fields(
    parts: &[MessagePart],
    outcome: ReplyOutcome,
) -> (&'static str, String, String) {
    let status = match outcome {
        ReplyOutcome::Interrupted(_) => "interrupted",
        ReplyOutcome::Completed => "completed",
        ReplyOutcome::Failed => "failed",
    };

    let mut content = String::new();
    let mut reasoning = String::new();
    for part in parts {
        match part {
            MessagePart::Text { text } => {
                content.push_str(text);
            }
            MessagePart::Reasoning { text } => {
                reasoning.push_str(text);
            }
            MessagePart::Tool(_) => {}
        }
    }

    (status, content, reasoning)
}
