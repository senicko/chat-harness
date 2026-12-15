use anyhow::anyhow;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json};

use crate::domain::chat::{
    ChatId, Message, MessageId, MessagePart, MessageStatus, Role, ToolActivity, ToolStatus,
};

const STATUSES: [MessageStatus; 5] = [
    MessageStatus::Queued,
    MessageStatus::Generating,
    MessageStatus::Completed,
    MessageStatus::Interrupted,
    MessageStatus::Failed,
];

const ROLES: [Role; 2] = [Role::User, Role::Assistant];

#[derive(FromRow)]
pub(super) struct MessageRow {
    client_request_id: Option<uuid::Uuid>,
    id: MessageId,
    chat_id: ChatId,
    role: String,
    content: String,
    reasoning: String,
    parts: Json<Vec<StoredPart>>,
    status: String,
}

/// The stored form of a reply timeline fragment.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum StoredPart {
    Reasoning { text: String },
    Text { text: String },
    Tool(StoredToolActivity),
}

#[derive(Serialize, Deserialize)]
pub(super) struct StoredToolActivity {
    id: String,
    name: String,
    status: StoredToolStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    details: Option<Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum StoredToolStatus {
    Running,
    Completed,
    Interrupted,
    Failed,
}

impl From<&MessagePart> for StoredPart {
    fn from(part: &MessagePart) -> Self {
        match part {
            MessagePart::Reasoning { text } => Self::Reasoning { text: text.clone() },
            MessagePart::Text { text } => Self::Text { text: text.clone() },
            MessagePart::Tool(activity) => Self::Tool(StoredToolActivity {
                id: activity.id.clone(),
                name: activity.name.clone(),
                status: match activity.status {
                    ToolStatus::Running => StoredToolStatus::Running,
                    ToolStatus::Completed => StoredToolStatus::Completed,
                    ToolStatus::Interrupted => StoredToolStatus::Interrupted,
                    ToolStatus::Failed => StoredToolStatus::Failed,
                },
                result: activity.result.clone(),
                details: activity.details.clone(),
            }),
        }
    }
}

impl From<StoredPart> for MessagePart {
    fn from(part: StoredPart) -> Self {
        match part {
            StoredPart::Reasoning { text } => Self::Reasoning { text },
            StoredPart::Text { text } => Self::Text { text },
            StoredPart::Tool(activity) => Self::Tool(ToolActivity {
                id: activity.id,
                name: activity.name,
                status: match activity.status {
                    StoredToolStatus::Running => ToolStatus::Running,
                    StoredToolStatus::Completed => ToolStatus::Completed,
                    StoredToolStatus::Interrupted => ToolStatus::Interrupted,
                    StoredToolStatus::Failed => ToolStatus::Failed,
                },
                result: activity.result,
                details: activity.details,
            }),
        }
    }
}

/// Encodes a reply timeline for storage.
pub(super) fn stored_parts(parts: &[MessagePart]) -> Json<Vec<StoredPart>> {
    Json(parts.iter().map(StoredPart::from).collect())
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
            parts: row.parts.0.into_iter().map(MessagePart::from).collect(),
            status: decode_status(&row.status)?,
        })
    }
}

/// The stored name of a message status.
pub(super) fn status_name(status: MessageStatus) -> &'static str {
    match status {
        MessageStatus::Queued => "queued",
        MessageStatus::Generating => "generating",
        MessageStatus::Completed => "completed",
        MessageStatus::Interrupted => "interrupted",
        MessageStatus::Failed => "failed",
    }
}

/// The stored name of a message role.
pub(super) fn role_name(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

fn decode_status(name: &str) -> anyhow::Result<MessageStatus> {
    STATUSES
        .into_iter()
        .find(|&status| status_name(status) == name)
        .ok_or_else(|| anyhow!("unknown message status: {name}"))
}

fn decode_role(name: &str) -> anyhow::Result<Role> {
    ROLES
        .into_iter()
        .find(|&role| role_name(role) == name)
        .ok_or_else(|| anyhow!("unknown message role: {name}"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parts_keep_their_stored_json() {
        let tool = ToolActivity {
            id: "c1".into(),
            name: "getTime".into(),
            status: ToolStatus::Running,
            result: None,
            details: None,
        };
        let parts = [
            MessagePart::Reasoning { text: "r".into() },
            MessagePart::Text { text: "t".into() },
            MessagePart::Tool(tool.clone()),
            MessagePart::Tool(ToolActivity {
                status: ToolStatus::Interrupted,
                result: Some("x".into()),
                details: Some(json!({"facts": []})),
                ..tool
            }),
        ];

        let encoded = serde_json::to_string(&stored_parts(&parts)).unwrap();

        assert_eq!(
            encoded,
            concat!(
                r#"[{"type":"reasoning","text":"r"},{"type":"text","text":"t"},"#,
                r#"{"type":"tool","id":"c1","name":"getTime","status":"running"},"#,
                r#"{"type":"tool","id":"c1","name":"getTime","status":"interrupted","result":"x","details":{"facts":[]}}]"#
            )
        );

        let decoded: Json<Vec<StoredPart>> = serde_json::from_str(&encoded).unwrap();
        let decoded: Vec<_> = decoded.0.into_iter().map(MessagePart::from).collect();

        assert_eq!(decoded, parts);
    }

    #[test]
    fn every_status_and_role_round_trips() {
        for status in STATUSES {
            assert_eq!(decode_status(status_name(status)).unwrap(), status);
        }

        for role in ROLES {
            assert_eq!(decode_role(role_name(role)).unwrap(), role);
        }

        assert_eq!(status_name(MessageStatus::Generating), "generating");

        assert!(decode_status("paused").is_err());
        assert!(decode_role("system").is_err());
    }
}
