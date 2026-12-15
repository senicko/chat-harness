use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    application::{chat_service::ChatError, inference::InvalidSetting},
    domain::{
        chat::{ChatId, MessageId},
        inference::{Provider, SelectionConflict},
    },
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
        provider: Provider,
        model: String,
        endpoint: String,
        key: Option<String>,
        make_default: bool,
    },
    UpdateEndpoint {
        revision: Uuid,
        provider: Provider,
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
    InstallModel {
        model: String,
    },
    CancelInstall {
        model: String,
    },
    UninstallModel {
        model: String,
    },
}

pub(super) fn result(id: &str, value: Value) -> Value {
    json!({"type":"result","id":id,"value":value})
}

pub(super) fn failure(id: &str, error: anyhow::Error) -> Value {
    let error = match error.downcast_ref::<ChatError>() {
        Some(ChatError::Unexpected(inner)) => inner,
        _ => &error,
    };
    let (code, message) = if let Some(invalid) = error.downcast_ref::<InvalidSetting>() {
        ("invalid", invalid.to_string())
    } else if error.is::<SelectionConflict>() {
        ("conflict", SelectionConflict.to_string())
    } else if let Some(chat) = error.downcast_ref::<ChatError>()
        && !matches!(chat, ChatError::Unexpected(_))
    {
        (
            if matches!(chat, ChatError::RequestConflict) {
                "conflict"
            } else {
                "notFound"
            },
            chat.to_string(),
        )
    } else {
        ("internal", "Could not complete the request.".to_string())
    };
    json!({"type":"error","id":id,"code":code,"message":message})
}
