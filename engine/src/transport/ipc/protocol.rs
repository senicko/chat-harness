use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::subscriptions::SubscriptionError;
use crate::{
    application::{chat::ChatError, inference::InvalidSetting, knowledge::AttachmentError},
    domain::{
        chat::{ChatId, MessageId},
        inference::{ContextSize, SelectionConflict},
        knowledge::AttachmentId,
    },
    transport::wire::{ErrorCode, Frame, ProviderDto, ThinkingDto},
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
    AddEndpoint {
        provider: ProviderDto,
        model: String,
        endpoint: String,
        key: Option<String>,
        make_default: bool,
    },
    UpdateEndpoint {
        revision: Uuid,
        provider: ProviderDto,
        model: String,
        endpoint: String,
        key: Option<String>,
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
    SetModelAvailable {
        revision: Uuid,
        available: bool,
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

/// A context size in tokens. Requests with a size that cannot be chosen are invalid.
#[derive(Deserialize)]
#[serde(try_from = "u32")]
pub(super) struct ContextTokens(pub ContextSize);

impl TryFrom<u32> for ContextTokens {
    type Error = String;

    fn try_from(tokens: u32) -> Result<Self, Self::Error> {
        ContextSize::try_from(tokens).map(Self)
    }
}

pub(super) fn result(id: &str, value: Value) -> Frame {
    Frame::Result {
        id: id.to_owned(),
        value,
    }
}

pub(super) fn failure(id: &str, error: anyhow::Error) -> Frame {
    let (code, message) = classify(&error);

    if code == ErrorCode::Internal {
        tracing::error!("request {id} failed: {error:#}");
    }

    Frame::Error {
        id: Some(id.to_owned()),
        code,
        message,
    }
}

/// Chooses the error code and the message shown to the user. Errors the user cannot act on are
/// internal and keep their details out of the message.
fn classify(error: &anyhow::Error) -> (ErrorCode, String) {
    if let Some(chat) = error.downcast_ref::<ChatError>() {
        let code = match chat {
            ChatError::Unexpected(inner) => return classify(inner),
            ChatError::RequestConflict | ChatError::ChatBusy(_) => ErrorCode::Conflict,
            ChatError::ChatNotFound(_) | ChatError::MessageNotFound(_) => ErrorCode::NotFound,
        };

        return (code, chat.to_string());
    }

    if let Some(attachment) = error.downcast_ref::<AttachmentError>() {
        let code = match attachment {
            AttachmentError::Unexpected(inner) => return classify(inner),
            AttachmentError::InvalidPath
            | AttachmentError::NotPdf
            | AttachmentError::InvalidReadingPosition => ErrorCode::Invalid,
            AttachmentError::ContentMismatch => ErrorCode::Mismatch,
            AttachmentError::ChatNotFound(_)
            | AttachmentError::AttachmentNotFound(_)
            | AttachmentError::FileNotFound(_) => ErrorCode::NotFound,
        };

        return (code, attachment.to_string());
    }

    if let Some(subscription) = error.downcast_ref::<SubscriptionError>() {
        let code = match subscription {
            SubscriptionError::Limit => ErrorCode::Invalid,
            SubscriptionError::Duplicate => ErrorCode::Conflict,
        };

        return (code, subscription.to_string());
    }

    if let Some(invalid) = error.downcast_ref::<InvalidSetting>() {
        return (ErrorCode::Invalid, invalid.to_string());
    }

    if error.is::<SelectionConflict>() {
        return (ErrorCode::Conflict, SelectionConflict.to_string());
    }

    (
        ErrorCode::Internal,
        "Could not complete the request.".into(),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    fn encoded(frame: Frame) -> Value {
        serde_json::to_value(frame).unwrap()
    }

    fn code(error: impl Into<anyhow::Error>) -> Value {
        encoded(failure("1", error.into()))["code"].clone()
    }

    #[test]
    fn errors_map_to_their_wire_codes() {
        let id = Uuid::nil();

        assert_eq!(code(ChatError::ChatNotFound(id)), "notFound");
        assert_eq!(code(ChatError::MessageNotFound(id)), "notFound");
        assert_eq!(code(ChatError::ChatBusy(id)), "conflict");
        assert_eq!(code(ChatError::RequestConflict), "conflict");
        assert_eq!(code(AttachmentError::NotPdf), "invalid");
        assert_eq!(code(AttachmentError::InvalidPath), "invalid");
        assert_eq!(code(AttachmentError::InvalidReadingPosition), "invalid");
        assert_eq!(code(AttachmentError::ContentMismatch), "mismatch");
        assert_eq!(
            code(AttachmentError::FileNotFound(PathBuf::new())),
            "notFound"
        );
        assert_eq!(code(AttachmentError::AttachmentNotFound(id)), "notFound");
        assert_eq!(code(SubscriptionError::Duplicate), "conflict");
        assert_eq!(code(SubscriptionError::Limit), "invalid");
        assert_eq!(code(InvalidSetting("Enter a model ID.")), "invalid");
        assert_eq!(code(SelectionConflict), "conflict");
        assert_eq!(code(anyhow::anyhow!("disk full")), "internal");
    }

    #[test]
    fn wrapped_errors_are_classified_by_their_cause() {
        let conflict = ChatError::Unexpected(SelectionConflict.into());
        let internal = AttachmentError::Unexpected(anyhow::anyhow!("disk full"));

        assert_eq!(code(conflict), "conflict");
        assert_eq!(
            encoded(failure("1", internal.into()))["message"],
            "Could not complete the request."
        );
    }

    #[test]
    fn messages_of_known_errors_reach_the_user() {
        let frame = encoded(failure("9", InvalidSetting("Enter a model ID.").into()));

        assert_eq!(
            frame,
            json!({"type": "error", "id": "9", "code": "invalid", "message": "Enter a model ID."})
        );
    }

    #[test]
    fn only_listed_context_sizes_can_be_requested() {
        let request = |tokens: u32| {
            serde_json::from_value::<Request>(json!({
                "id": "1", "method": "setContextSize", "params": {"tokens": tokens}
            }))
        };

        assert!(request(32_768).is_ok());
        assert!(request(4_096).is_err());
    }
}
