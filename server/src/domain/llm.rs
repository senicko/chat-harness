use async_trait::async_trait;
use futures_util::stream::BoxStream;

/// Piece of a streamed assistant message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyChunk {
    /// Text the model writes while thinking, before and apart from its answer.
    Reasoning(String),
    /// Text of the answer.
    Content(String),
}

pub type ReplyStream = BoxStream<'static, anyhow::Result<ReplyChunk>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

/// Generates the next assistant message of a conversation.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Streams the reasoning and content of the next assistant message of the conversation. Fails
    /// if generation cannot start. Errors during generation are returned as stream items.
    async fn stream_chat(&self, messages: &[ChatMessage]) -> anyhow::Result<ReplyStream>;
}
