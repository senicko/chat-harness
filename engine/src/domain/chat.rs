use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::llm::Role;

pub type ChatId = Uuid;
pub type MessageId = Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: ChatId,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSummary {
    pub chat: Chat,
    pub generating: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageStatus {
    Queued,
    Generating,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolActivity {
    pub id: String,
    pub name: String,
    pub status: ToolStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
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

#[async_trait]
pub trait ChatRepository: Send + Sync {
    /// Saves a new chat with the selected model revision.
    async fn create(&self, chat: &Chat, revision: Uuid) -> anyhow::Result<()>;

    /// Returns the chat with the given id, or None if it does not exist.
    async fn find_chat(&self, id: ChatId) -> anyhow::Result<Option<Chat>>;

    /// Lists all chats, newest first, each marked with whether it has a reply generating.
    async fn list_chats(&self) -> anyhow::Result<Vec<ChatSummary>>;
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
