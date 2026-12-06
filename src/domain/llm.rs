use async_trait::async_trait;
use futures_util::stream::BoxStream;

/// Stream of generated text chunks.
pub type TextStream = BoxStream<'static, anyhow::Result<String>>;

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
    /// Fails if generation cannot start. Errors during generation are returned as stream items.
    async fn stream_chat(&self, messages: &[ChatMessage]) -> anyhow::Result<TextStream>;
}
