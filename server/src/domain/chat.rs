use async_trait::async_trait;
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
    Generating,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: MessageId,
    pub chat_id: ChatId,
    pub role: Role,
    pub content: String,
    /// What the model thought before writing the content of a reply. Empty for user messages.
    pub reasoning: String,
    pub status: MessageStatus,
}

#[derive(Debug, thiserror::Error)]
pub enum InsertExchangeError {
    #[error("chat already has a reply in progress")]
    ReplyInProgress,

    #[error(transparent)]
    Unexpected(#[from] anyhow::Error),
}

#[async_trait]
pub trait ChatRepository: Send + Sync {
    /// Saves a new chat.
    async fn create(&self, chat: &Chat) -> anyhow::Result<()>;

    /// Returns the chat with the given id, or None if it does not exist.
    async fn find(&self, id: ChatId) -> anyhow::Result<Option<Chat>>;

    /// Lists all chats, newest first, each marked with whether it has a reply generating.
    async fn list(&self) -> anyhow::Result<Vec<ChatSummary>>;
}

#[async_trait]
pub trait MessageRepository: Send + Sync {
    /// Returns the message with the given id, or None if it does not exist.
    async fn find(&self, id: MessageId) -> anyhow::Result<Option<Message>>;

    /// Lists the messages of a chat, oldest first.
    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Message>>;

    /// Inserts a user message and the assistant reply to it atomically. Fails with ReplyInProgress
    /// if the chat already has a reply generating.
    async fn insert_exchange(
        &self,
        prompt: &Message,
        reply: &Message,
    ) -> Result<(), InsertExchangeError>;

    /// Stores the final content and reasoning of a generating reply and marks it completed. Fails
    /// if the reply is not generating.
    async fn complete(&self, id: MessageId, content: &str, reasoning: &str) -> anyhow::Result<()>;

    /// Marks a generating reply as failed. Fails if the reply is not generating.
    async fn fail(&self, id: MessageId) -> anyhow::Result<()>;

    /// Marks every generating reply as failed and returns their ids. Run at startup to release
    /// replies interrupted by a restart.
    async fn fail_all_generating(&self) -> anyhow::Result<Vec<MessageId>>;
}
