pub mod event_log;
pub mod tool;

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

pub type ChatId = Uuid;
pub type MessageId = Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: ChatId,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivedChat {
    pub chat: Chat,
    /// Seconds since the Unix epoch.
    pub archived_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSummary {
    pub chat: Chat,
    pub generating: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageStatus {
    Queued,
    Generating,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Running,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolActivity {
    pub id: String,
    pub name: String,
    pub status: ToolStatus,
    pub result: Option<String>,
    /// Structured result for the activity timeline, in a shape that depends on the tool.
    pub details: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagePart {
    Reasoning { text: String },
    Text { text: String },
    Tool(ToolActivity),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueAction {
    Pause,
    Advance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyOutcome {
    Completed,
    Interrupted(QueueAction),
    Failed,
}

impl ReplyOutcome {
    /// The status a reply keeps after ending this way.
    pub fn status(self) -> MessageStatus {
        match self {
            Self::Completed => MessageStatus::Completed,
            Self::Interrupted(_) => MessageStatus::Interrupted,
            Self::Failed => MessageStatus::Failed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub client_request_id: Option<Uuid>,
    pub id: MessageId,
    pub chat_id: ChatId,
    pub role: Role,
    pub content: String,
    /// Combined reasoning across all rounds, empty for user messages.
    pub reasoning: String,
    /// Ordered reply fragments, empty for messages saved before timeline support.
    pub parts: Vec<MessagePart>,
    pub status: MessageStatus,
}

/// The text of a reply timeline, with fragments of each kind joined in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplyText {
    pub content: String,
    pub reasoning: String,
}

impl ReplyText {
    /// Joins the text and reasoning fragments of a timeline. Tool activity adds nothing.
    pub fn from_parts(parts: &[MessagePart]) -> Self {
        let mut text = Self::default();

        for part in parts {
            match part {
                MessagePart::Text { text: fragment } => text.content.push_str(fragment),
                MessagePart::Reasoning { text: fragment } => text.reasoning.push_str(fragment),
                MessagePart::Tool(_) => {}
            }
        }

        text
    }
}

#[derive(Debug)]
pub enum Submission {
    Started(Message),
    Queued(Message),
    Duplicate(Message),
}

#[derive(Debug)]
pub enum SendNow {
    Interrupt(MessageId),
    Started(Message),
    Stale,
}

/// Whether a stop request reached a generating reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopRequest {
    /// The reply will stop and its waiting prompts stay queued.
    Accepted,
    /// The reply already ended or another request stopped it first.
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatDeletion {
    Deleted,
    NotFound,
    /// A reply of the chat is generating, so nothing was deleted.
    Busy,
}

#[async_trait]
pub trait ChatRepository: Send + Sync {
    /// Saves a new chat with the selected model revision.
    async fn create(&self, chat: &Chat, revision: Uuid) -> anyhow::Result<()>;

    /// Returns the chat with the given id, or None if it does not exist.
    async fn find_chat(&self, id: ChatId) -> anyhow::Result<Option<Chat>>;

    /// Lists chats that are not archived, newest first, each marked with whether it has a reply
    /// generating.
    async fn list_chats(&self) -> anyhow::Result<Vec<ChatSummary>>;

    /// Lists archived chats, most recently archived first.
    async fn list_archived(&self) -> anyhow::Result<Vec<ArchivedChat>>;

    /// Archives or restores a chat. Archiving an archived chat keeps its archive time. Returns
    /// false if the chat does not exist.
    async fn set_archived(&self, id: ChatId, archived: bool) -> anyhow::Result<bool>;

    /// Deletes a chat with its messages and attachments, and documents no other chat uses.
    /// Deletes nothing while one of its replies is generating.
    async fn delete(&self, id: ChatId) -> anyhow::Result<ChatDeletion>;
}

#[async_trait]
pub trait MessageRepository: Send + Sync {
    /// Returns the message with the given id, or None if it does not exist.
    async fn find(&self, id: MessageId) -> anyhow::Result<Option<Message>>;

    /// Lists the messages of a chat, oldest first.
    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Message>>;

    /// Saves the prompt once and starts a reply if the chat is idle.
    async fn submit(
        &self,
        prompt: &Message,
        candidate: MessageId,
        revision: uuid::Uuid,
    ) -> anyhow::Result<Submission>;

    /// Checks the targeted reply or starts a waiting batch in an idle chat.
    async fn send_now(
        &self,
        chat_id: ChatId,
        queued_id: MessageId,
        expected: Option<MessageId>,
        candidate: MessageId,
        revision: uuid::Uuid,
    ) -> anyhow::Result<SendNow>;

    /// Finalizes the active reply and claims waiting prompts on completion or explicit advance.
    async fn finish_and_advance(
        &self,
        chat_id: ChatId,
        id: MessageId,
        parts: &[MessagePart],
        outcome: ReplyOutcome,
        candidate: MessageId,
    ) -> anyhow::Result<Option<Message>>;

    /// Marks every generating reply as failed and returns their ids. Run at startup to release
    /// replies interrupted by a restart.
    async fn fail_all_generating(&self) -> anyhow::Result<Vec<MessageId>>;
}
