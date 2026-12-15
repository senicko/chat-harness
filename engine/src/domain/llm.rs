use async_trait::async_trait;
use futures_util::stream::BoxStream;

use super::tool::{ToolCall, ToolDefinition};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyChunk {
    Reasoning(String),
    Content(String),
    End(RoundEnd),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundEnd {
    Answer,
    Call(ToolCall),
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

/// A complete assistant request and its correlated result within this turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolExchange {
    pub preamble: String,
    pub call: ToolCall,
    pub result_json: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolChoice {
    Auto,
    None,
}

pub struct ModelRequest<'a> {
    pub system_prompt: Option<&'a str>,
    pub history: &'a [ChatMessage],
    pub exchanges: &'a [ToolExchange],
    pub tools: &'a [ToolDefinition],
    pub choice: ToolChoice,
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Streams one model round. A successful stream has exactly one terminal outcome.
    /// Startup errors are returned directly and later failures arrive as stream items.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream>;
}
