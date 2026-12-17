use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::subscriptions::SubscriptionError;
use crate::{
    domain::{
        chat::{ChatId, MessageId},
        knowledge::AttachmentId,
    },
    transport::wire::{ContextTokens, ErrorCode, Frame, ProviderDto, ThinkingDto, classify},
};

#[derive(Deserialize)]
pub(super) struct Request {
    pub id: String,
    #[serde(flatten)]
    pub command: Command,
}

#[derive(Deserialize)]
#[serde(
    tag = "method",
    content = "params",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum Command {
    ListChats {},
    ListArchivedChats {},
    ArchiveChat {
        chat_id: ChatId,
    },
    RestoreChat {
        chat_id: ChatId,
    },
    DeleteChat {
        chat_id: ChatId,
    },
    CreateChat {
        title: String,
        revision: Uuid,
    },
    ListMessages {
        chat_id: ChatId,
    },
    SendMessage {
        chat_id: ChatId,
        content: String,
        client_request_id: Uuid,
        revision: Uuid,
    },
    StopReply {
        chat_id: ChatId,
        reply_id: MessageId,
    },
    SendNow {
        chat_id: ChatId,
        queued_id: MessageId,
        expected_reply_id: Option<MessageId>,
        revision: Uuid,
    },
    Subscribe {
        chat_id: ChatId,
        reply_id: MessageId,
        after: Option<String>,
        subscription_id: String,
    },
    Unsubscribe {
        subscription_id: String,
    },
    GetInference {
        chat_id: Option<ChatId>,
    },
    ListConnections {},
    AddConnection {
        provider: ProviderDto,
        #[serde(default)]
        endpoint: String,
        key: Option<String>,
    },
    UpdateConnection {
        id: Uuid,
        provider: ProviderDto,
        #[serde(default)]
        endpoint: String,
        key: Option<String>,
    },
    RemoveConnection {
        id: Uuid,
    },
    AddModel {
        connection_id: Uuid,
        model: String,
    },
    ListModels {},
    ChooseModel {
        chat_id: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    },
    HideModel {
        revision: Uuid,
    },
    GetThinking {},
    SetThinking {
        level: ThinkingDto,
    },
    GetContextSize {},
    SetContextSize {
        tokens: ContextTokens,
    },
    GetExtractionModel {},
    ChooseExtractionModel {
        revision: Uuid,
    },
    InstallModel {
        model: String,
    },
    PauseModel {
        model: String,
    },
    UninstallModel {
        model: String,
    },
    PinModel {
        revision: Uuid,
        pinned: bool,
    },
    ListAttachments {
        chat_id: ChatId,
    },
    AttachDocument {
        chat_id: ChatId,
        path: PathBuf,
    },
    RelinkAttachment {
        chat_id: ChatId,
        attachment_id: AttachmentId,
        path: PathBuf,
        #[serde(default)]
        replace: bool,
    },
    DetachAttachment {
        chat_id: ChatId,
        attachment_id: AttachmentId,
    },
    IndexDocument {
        chat_id: ChatId,
        attachment_id: AttachmentId,
    },
    SaveReadingPosition {
        chat_id: ChatId,
        attachment_id: AttachmentId,
        page: u32,
        offset: f64,
    },
}

pub(super) fn result(id: &str, value: Value) -> Frame {
    Frame::Result {
        id: id.to_owned(),
        value,
    }
}

pub(super) fn failure(id: &str, error: anyhow::Error) -> Frame {
    let (code, message) = if let Some(subscription) = error.downcast_ref::<SubscriptionError>() {
        let code = match subscription {
            SubscriptionError::Limit => ErrorCode::Invalid,
            SubscriptionError::Duplicate => ErrorCode::Conflict,
        };

        (code, subscription.to_string())
    } else {
        classify(&error)
    };

    if code == ErrorCode::Internal {
        tracing::error!("request {id} failed: {error:#}");
    }

    Frame::Error {
        id: Some(id.to_owned()),
        code,
        message,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::application::inference::{InferenceError, InvalidSetting};

    fn encoded(frame: Frame) -> Value {
        serde_json::to_value(frame).unwrap()
    }

    fn code(error: impl Into<anyhow::Error>) -> Value {
        encoded(failure("1", error.into()))["code"].clone()
    }

    #[test]
    fn subscription_errors_map_to_their_wire_codes() {
        assert_eq!(code(SubscriptionError::Duplicate), "conflict");
        assert_eq!(code(SubscriptionError::Limit), "invalid");
    }

    #[test]
    fn messages_of_known_errors_reach_the_user() {
        let invalid = InferenceError::from(InvalidSetting("Enter a model ID."));
        let frame = encoded(failure("9", invalid.into()));

        assert_eq!(
            frame,
            json!({"type": "error", "id": "9", "code": "invalid", "message": "Enter a model ID."})
        );
    }

    #[test]
    fn only_listed_context_sizes_can_be_requested() {
        let request = |tokens: Option<u32>| {
            serde_json::from_value::<Request>(json!({
                "id": "1", "method": "setContextSize", "params": {"tokens": tokens}
            }))
        };

        assert!(request(Some(32_768)).is_ok());
        assert!(request(None).is_ok());
        assert!(request(Some(4_096)).is_err());
    }
}
