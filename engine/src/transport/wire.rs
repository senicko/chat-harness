use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    application::{
        chat::ChatError,
        inference::{InferenceError, LibraryItem},
        knowledge::{AttachmentError, ListedAttachment},
    },
    domain::{
        chat::event_log::{EntryId, MessageEvent},
        chat::{
            ArchivedChat, Chat, ChatId, ChatSummary, Message, MessageId, MessagePart,
            MessageStatus, Role, SendNow, StopRequest, Submission, ToolActivity, ToolStatus,
        },
        inference::llm::Thinking,
        inference::{
            Connection, ContextSize, ModelStatus, Provider, Selection, UnsupportedContextSize,
        },
        knowledge::indexing::{DocumentIndex, IndexState},
        knowledge::{AttachmentId, DocumentId},
    },
};

/// A line written to the client.
#[derive(Debug, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum Frame {
    Ready {
        version: u32,
    },
    Result {
        id: String,
        value: Value,
    },
    Error {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        code: ErrorCode,
        message: String,
    },
    /// A reply event, or the end of a subscription without entry and data.
    Event {
        subscription_id: String,
        event: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        entry_id: Option<EntryId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        data: Option<Value>,
    },
}

impl Frame {
    /// Tells a subscriber that its stream ended before a terminal event.
    pub(super) fn disconnected(subscription_id: String) -> Self {
        Self::Event {
            subscription_id,
            event: "disconnected",
            entry_id: None,
            data: None,
        }
    }

    /// The request id a result or error answers.
    pub(super) fn id(&self) -> Option<&str> {
        match self {
            Self::Result { id, .. } => Some(id),
            Self::Error { id, .. } => id.as_deref(),
            Self::Ready { .. } | Self::Event { .. } => None,
        }
    }

    /// Encodes the frame as JSON with the keys of every object in sorted order.
    pub(super) fn encode(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&serde_json::to_value(self)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum ErrorCode {
    Invalid,
    NotFound,
    Conflict,
    Mismatch,
    Oversize,
    Internal,
}

/// Chooses the error code and the message shown to the user. Errors the user cannot act on are
/// internal and keep their details out of the message.
pub(super) fn classify(error: &anyhow::Error) -> (ErrorCode, String) {
    if let Some(chat) = error.downcast_ref::<ChatError>() {
        let code = match chat {
            ChatError::Unexpected(_) => return internal(),
            ChatError::RequestConflict
            | ChatError::ChatBusy(_)
            | ChatError::SelectionConflict(_) => ErrorCode::Conflict,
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

    if let Some(inference) = error.downcast_ref::<InferenceError>() {
        let code = match inference {
            InferenceError::Unexpected(_) => return internal(),
            InferenceError::Invalid(_) => ErrorCode::Invalid,
            InferenceError::Conflict(_) => ErrorCode::Conflict,
        };

        return (code, inference.to_string());
    }

    internal()
}

/// The code and message of an error the user cannot act on.
fn internal() -> (ErrorCode, String) {
    (
        ErrorCode::Internal,
        "Could not complete the request.".into(),
    )
}

#[derive(Serialize)]
pub(super) struct ChatDto {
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
pub(super) struct MessageDto {
    #[serde(rename = "clientRequestId", skip_serializing_if = "Option::is_none")]
    client_request_id: Option<Uuid>,
    id: MessageId,
    role: RoleDto,
    content: String,
    reasoning: String,
    parts: Vec<MessagePartDto>,
    status: StatusDto,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum MessagePartDto {
    Reasoning { text: String },
    Text { text: String },
    Tool(ToolActivityDto),
}

#[derive(Serialize)]
struct ToolActivityDto {
    id: String,
    name: String,
    status: ToolStatusDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum ToolStatusDto {
    Running,
    Completed,
    Interrupted,
    Failed,
}

impl From<MessagePart> for MessagePartDto {
    fn from(part: MessagePart) -> Self {
        match part {
            MessagePart::Reasoning { text } => Self::Reasoning { text },
            MessagePart::Text { text } => Self::Text { text },
            MessagePart::Tool(activity) => Self::Tool(activity.into()),
        }
    }
}

impl From<ToolActivity> for ToolActivityDto {
    fn from(activity: ToolActivity) -> Self {
        let status = match activity.status {
            ToolStatus::Running => ToolStatusDto::Running,
            ToolStatus::Completed => ToolStatusDto::Completed,
            ToolStatus::Interrupted => ToolStatusDto::Interrupted,
            ToolStatus::Failed => ToolStatusDto::Failed,
        };

        Self {
            id: activity.id,
            name: activity.name,
            status,
            result: activity.result,
            details: activity.details,
        }
    }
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
            parts: message.parts.into_iter().map(Into::into).collect(),
            status,
        }
    }
}

/// Names a reply event and encodes its data for a subscription frame.
pub(super) fn event_data(event: MessageEvent) -> (&'static str, Value) {
    match event {
        MessageEvent::Started => ("started", json!({})),
        MessageEvent::Reasoning(text) => ("reasoning", json!({ "text": text })),
        MessageEvent::Delta(text) => ("delta", json!({ "text": text })),
        MessageEvent::Tool(activity) => ("tool", json!(ToolActivityDto::from(activity))),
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

impl From<StopRequest> for ReplyAction {
    fn from(request: StopRequest) -> Self {
        match request {
            StopRequest::Accepted => Self::InterruptRequested,
            StopRequest::Stale => Self::Stale,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SelectionDto {
    revision: Uuid,
    provider: ProviderDto,
    endpoint: String,
    model: String,
    has_key: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum ProviderDto {
    Custom,
    Local,
    #[serde(rename = "openai")]
    OpenAi,
    Anthropic,
}

impl From<Provider> for ProviderDto {
    fn from(provider: Provider) -> Self {
        match provider {
            Provider::Custom => Self::Custom,
            Provider::Local => Self::Local,
            Provider::OpenAi => Self::OpenAi,
            Provider::Anthropic => Self::Anthropic,
        }
    }
}

impl From<ProviderDto> for Provider {
    fn from(provider: ProviderDto) -> Self {
        match provider {
            ProviderDto::Custom => Self::Custom,
            ProviderDto::Local => Self::Local,
            ProviderDto::OpenAi => Self::OpenAi,
            ProviderDto::Anthropic => Self::Anthropic,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum ThinkingDto {
    Auto,
    Off,
    Low,
    Medium,
    High,
}

impl From<Thinking> for ThinkingDto {
    fn from(thinking: Thinking) -> Self {
        match thinking {
            Thinking::Auto => Self::Auto,
            Thinking::Off => Self::Off,
            Thinking::Low => Self::Low,
            Thinking::Medium => Self::Medium,
            Thinking::High => Self::High,
        }
    }
}

impl From<ThinkingDto> for Thinking {
    fn from(thinking: ThinkingDto) -> Self {
        match thinking {
            ThinkingDto::Auto => Self::Auto,
            ThinkingDto::Off => Self::Off,
            ThinkingDto::Low => Self::Low,
            ThinkingDto::Medium => Self::Medium,
            ThinkingDto::High => Self::High,
        }
    }
}

/// A context size in tokens, or null for Auto. Requests with a size that cannot be chosen are
/// invalid.
#[derive(Deserialize)]
#[serde(try_from = "Option<u32>")]
pub(super) struct ContextTokens(pub ContextSize);

impl TryFrom<Option<u32>> for ContextTokens {
    type Error = UnsupportedContextSize;

    fn try_from(tokens: Option<u32>) -> Result<Self, Self::Error> {
        ContextSize::try_from(tokens).map(Self)
    }
}

/// A context size in tokens, or null for Auto.
#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct ContextSizeDto(Option<u32>);

impl From<ContextSize> for ContextSizeDto {
    fn from(size: ContextSize) -> Self {
        Self(size.tokens())
    }
}

impl From<Selection> for SelectionDto {
    fn from(selection: Selection) -> Self {
        Self {
            revision: selection.revision,
            provider: selection.provider.into(),
            endpoint: selection.endpoint,
            model: selection.model,
            has_key: selection.has_key,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LibraryItemDto {
    #[serde(flatten)]
    selection: SelectionDto,
    status: ModelStatusDto,
    size: Option<u64>,
    pinned: bool,
    connection_id: Option<Uuid>,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum ModelStatusDto {
    Missing,
    Downloading { received: u64, total: u64 },
    Paused { received: u64, total: u64 },
    Ready,
}

impl From<LibraryItem> for LibraryItemDto {
    fn from(item: LibraryItem) -> Self {
        let status = match item.status {
            ModelStatus::Missing => ModelStatusDto::Missing,
            ModelStatus::Downloading { received, total } => {
                ModelStatusDto::Downloading { received, total }
            }
            ModelStatus::Paused { received, total } => ModelStatusDto::Paused { received, total },
            ModelStatus::Ready => ModelStatusDto::Ready,
        };

        Self {
            selection: item.selection.into(),
            status,
            size: item.size,
            pinned: item.pinned,
            connection_id: item.connection,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ConnectionDto {
    id: Uuid,
    provider: ProviderDto,
    endpoint: String,
    has_key: bool,
}

impl From<Connection> for ConnectionDto {
    fn from(connection: Connection) -> Self {
        Self {
            id: connection.id,
            provider: connection.provider.into(),
            endpoint: connection.endpoint,
            has_key: connection.credential.is_some(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ArchivedChatDto {
    id: ChatId,
    title: String,
    archived_at: i64,
}

impl From<ArchivedChat> for ArchivedChatDto {
    fn from(archived: ArchivedChat) -> Self {
        Self {
            id: archived.chat.id,
            title: archived.chat.title,
            archived_at: archived.archived_at,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AttachmentDto {
    id: AttachmentId,
    document_id: DocumentId,
    name: String,
    /// The title from the PDF metadata, when it has one.
    title: Option<String>,
    path: PathBuf,
    size: u64,
    available: bool,
    index: IndexDto,
    /// Where the document was last read, null when it was never opened.
    reading_position: Option<ReadingPositionDto>,
}

#[derive(Serialize)]
pub(super) struct ReadingPositionDto {
    page: u32,
    offset: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct IndexDto {
    #[serde(flatten)]
    state: IndexStateDto,
    searchable: bool,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum IndexStateDto {
    None,
    Queued,
    Downloading { received: u64, total: u64 },
    Reading,
    Embedding { done: u64, total: u64 },
    Extracting { done: u64, total: u64 },
    Ready,
    Failed { message: String },
}

impl From<DocumentIndex> for IndexDto {
    fn from(index: DocumentIndex) -> Self {
        let state = match index.state {
            IndexState::NotIndexed => IndexStateDto::None,
            IndexState::Queued => IndexStateDto::Queued,
            IndexState::Downloading { received, total } => {
                IndexStateDto::Downloading { received, total }
            }
            IndexState::Reading => IndexStateDto::Reading,
            IndexState::Embedding { done, total } => IndexStateDto::Embedding { done, total },
            IndexState::Extracting { done, total } => IndexStateDto::Extracting { done, total },
            IndexState::Ready => IndexStateDto::Ready,
            IndexState::Failed { message } => IndexStateDto::Failed { message },
        };

        Self {
            state,
            searchable: index.searchable,
        }
    }
}

impl From<ListedAttachment> for AttachmentDto {
    fn from(listed: ListedAttachment) -> Self {
        let document = listed.attachment.document;

        Self {
            id: listed.attachment.id,
            document_id: document.id,
            title: document.title,
            name: document.name,
            path: document.path,
            size: document.size,
            available: listed.available,
            index: listed.index.into(),
            reading_position: listed.reading_position.map(|position| ReadingPositionDto {
                page: position.page,
                offset: position.offset,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{application::inference::InvalidSetting, domain::inference::SelectionConflict};

    const PROVIDERS: [(Provider, &str); 4] = [
        (Provider::Custom, "custom"),
        (Provider::Local, "local"),
        (Provider::OpenAi, "openai"),
        (Provider::Anthropic, "anthropic"),
    ];

    fn selection(provider: Provider) -> Selection {
        Selection {
            revision: Uuid::nil(),
            provider,
            endpoint: "https://example.invalid/v1".into(),
            model: "m".into(),
            has_key: true,
        }
    }

    fn code(error: impl Into<anyhow::Error>) -> ErrorCode {
        classify(&error.into()).0
    }

    #[test]
    fn selections_keep_their_wire_shape() {
        for (provider, name) in PROVIDERS {
            assert_eq!(
                json!(SelectionDto::from(selection(provider))),
                json!({
                    "revision": Uuid::nil(), "provider": name,
                    "endpoint": "https://example.invalid/v1", "model": "m", "hasKey": true
                })
            );
        }
    }

    #[test]
    fn thinking_levels_and_providers_read_and_write_the_same_names() {
        for (level, name) in [
            (Thinking::Auto, "auto"),
            (Thinking::Off, "off"),
            (Thinking::Low, "low"),
            (Thinking::Medium, "medium"),
            (Thinking::High, "high"),
        ] {
            assert_eq!(json!(ThinkingDto::from(level)), json!(name));
            assert_eq!(
                Thinking::from(serde_json::from_value::<ThinkingDto>(json!(name)).unwrap()),
                level
            );
        }

        for (provider, name) in PROVIDERS {
            assert_eq!(
                Provider::from(serde_json::from_value::<ProviderDto>(json!(name)).unwrap()),
                provider
            );
        }
    }

    #[test]
    fn frames_encode_with_sorted_keys() {
        let encode = |frame: Frame| String::from_utf8(frame.encode().unwrap()).unwrap();

        assert_eq!(
            encode(Frame::Ready { version: 1 }),
            r#"{"type":"ready","version":1}"#
        );
        assert_eq!(
            encode(Frame::Result {
                id: "1".into(),
                value: json!({"b": 1, "a": 2})
            }),
            r#"{"id":"1","type":"result","value":{"a":2,"b":1}}"#
        );
        assert_eq!(
            encode(Frame::Error {
                id: Some("2".into()),
                code: ErrorCode::NotFound,
                message: "Gone.".into()
            }),
            r#"{"code":"notFound","id":"2","message":"Gone.","type":"error"}"#
        );
        assert_eq!(
            encode(Frame::Error {
                id: None,
                code: ErrorCode::Oversize,
                message: "Too long.".into()
            }),
            r#"{"code":"oversize","message":"Too long.","type":"error"}"#
        );
        assert_eq!(
            encode(Frame::Event {
                subscription_id: "s".into(),
                event: "delta",
                entry_id: Some("3".into()),
                data: Some(json!({"text": "hi"}))
            }),
            r#"{"data":{"text":"hi"},"entryId":"3","event":"delta","subscriptionId":"s","type":"event"}"#
        );
        assert_eq!(
            encode(Frame::disconnected("s".into())),
            r#"{"event":"disconnected","subscriptionId":"s","type":"event"}"#
        );
    }

    #[test]
    fn library_items_flatten_the_selection() {
        let item = LibraryItem {
            selection: selection(Provider::Local),
            status: ModelStatus::Downloading {
                received: 1,
                total: 2,
            },
            size: None,
            pinned: false,
            connection: Some(Uuid::nil()),
        };

        assert_eq!(
            json!(LibraryItemDto::from(item)),
            json!({
                "revision": Uuid::nil(), "provider": "local", "endpoint": "https://example.invalid/v1",
                "model": "m", "hasKey": true, "size": null, "pinned": false,
                "connectionId": Uuid::nil(),
                "status": {"state": "downloading", "received": 1, "total": 2}
            })
        );
    }

    #[test]
    fn paused_downloads_report_the_bytes_they_kept() {
        let item = LibraryItem {
            selection: selection(Provider::Local),
            status: ModelStatus::Paused {
                received: 3,
                total: 4,
            },
            size: None,
            pinned: true,
            connection: None,
        };

        assert_eq!(
            json!(LibraryItemDto::from(item))["status"],
            json!({"state": "paused", "received": 3, "total": 4})
        );
    }

    #[test]
    fn message_parts_and_tool_events_keep_their_wire_shape() {
        let activity = ToolActivity {
            id: "c1".into(),
            name: "getTime".into(),
            status: ToolStatus::Running,
            result: None,
            details: None,
        };
        let parts = [
            MessagePart::Reasoning { text: "r".into() },
            MessagePart::Text { text: "t".into() },
            MessagePart::Tool(activity.clone()),
            MessagePart::Tool(ToolActivity {
                status: ToolStatus::Completed,
                result: Some("x".into()),
                details: Some(json!({"facts": []})),
                ..activity.clone()
            }),
        ];

        let encoded: Vec<_> = parts.into_iter().map(MessagePartDto::from).collect();

        assert_eq!(
            json!(encoded),
            json!([
                {"type": "reasoning", "text": "r"},
                {"type": "text", "text": "t"},
                {"type": "tool", "id": "c1", "name": "getTime", "status": "running"},
                {
                    "type": "tool", "id": "c1", "name": "getTime", "status": "completed",
                    "result": "x", "details": {"facts": []}
                }
            ])
        );
        assert_eq!(
            event_data(MessageEvent::Tool(activity)),
            (
                "tool",
                json!({"id": "c1", "name": "getTime", "status": "running"})
            )
        );
    }

    #[test]
    fn stop_requests_answer_with_reply_actions() {
        assert_eq!(
            json!(ReplyAction::from(StopRequest::Accepted)),
            json!({"action": "interruptRequested"})
        );
        assert_eq!(
            json!(ReplyAction::from(StopRequest::Stale)),
            json!({"action": "stale"})
        );
    }

    #[test]
    fn documents_without_an_index_report_none() {
        let index = DocumentIndex {
            state: IndexState::NotIndexed,
            searchable: false,
        };

        assert_eq!(
            json!(IndexDto::from(index)),
            json!({"state": "none", "searchable": false})
        );
    }

    #[test]
    fn errors_map_to_their_wire_codes() {
        let id = Uuid::nil();

        assert_eq!(code(ChatError::ChatNotFound(id)), ErrorCode::NotFound);
        assert_eq!(code(ChatError::MessageNotFound(id)), ErrorCode::NotFound);
        assert_eq!(code(ChatError::ChatBusy(id)), ErrorCode::Conflict);
        assert_eq!(code(ChatError::RequestConflict), ErrorCode::Conflict);
        assert_eq!(code(AttachmentError::NotPdf), ErrorCode::Invalid);
        assert_eq!(code(AttachmentError::InvalidPath), ErrorCode::Invalid);
        assert_eq!(
            code(AttachmentError::InvalidReadingPosition),
            ErrorCode::Invalid
        );
        assert_eq!(code(AttachmentError::ContentMismatch), ErrorCode::Mismatch);
        assert_eq!(
            code(AttachmentError::FileNotFound(PathBuf::new())),
            ErrorCode::NotFound
        );
        assert_eq!(
            code(AttachmentError::AttachmentNotFound(id)),
            ErrorCode::NotFound
        );
        assert_eq!(
            code(InferenceError::from(InvalidSetting("Enter a model ID."))),
            ErrorCode::Invalid
        );
        assert_eq!(
            code(InferenceError::from(SelectionConflict)),
            ErrorCode::Conflict
        );
        assert_eq!(code(anyhow::anyhow!("disk full")), ErrorCode::Internal);
    }

    #[test]
    fn wrapped_errors_are_classified_by_their_cause() {
        let conflict = ChatError::from(anyhow::Error::from(SelectionConflict));
        let inference = InferenceError::from(anyhow::Error::from(SelectionConflict));
        let internal = AttachmentError::Unexpected(anyhow::anyhow!("disk full"));

        assert_eq!(
            classify(&conflict.into()),
            (ErrorCode::Conflict, SelectionConflict.to_string())
        );
        assert_eq!(
            classify(&inference.into()),
            (ErrorCode::Conflict, SelectionConflict.to_string())
        );
        assert_eq!(
            classify(&internal.into()),
            (
                ErrorCode::Internal,
                "Could not complete the request.".into()
            )
        );
    }
}
