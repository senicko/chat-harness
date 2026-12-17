use crate::domain::chat::{
    Role,
    tool::{ToolCall, ToolDefinition},
};
use async_trait::async_trait;
use futures_util::stream::BoxStream;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyChunk {
    Reasoning(String),
    Content(String),
    /// Opaque provider data about a round that ends in a call. Later rounds of the turn send it
    /// back unchanged with the call result.
    Replay(String),
    End(RoundEnd),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundEnd {
    Answer,
    Call(ToolCall),
}

pub type ReplyStream = BoxStream<'static, anyhow::Result<ReplyChunk>>;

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
    /// Rules sent as a system message right after the result.
    pub instructions: Option<String>,
    /// Opaque provider data from the round that made the call.
    pub replay: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolChoice {
    Auto,
    None,
}

/// How much a model thinks before it answers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Thinking {
    /// The model decides.
    #[default]
    Auto,
    Off,
    Low,
    Medium,
    High,
}

pub struct ModelRequest<'a> {
    pub system_prompt: Option<&'a str>,
    pub history: &'a [ChatMessage],
    pub exchanges: &'a [ToolExchange],
    pub tools: &'a [ToolDefinition],
    pub choice: ToolChoice,
    pub thinking: Thinking,
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Streams one model round. A successful stream has exactly one terminal outcome.
    /// Startup errors are returned directly and later failures arrive as stream items.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream>;
}
