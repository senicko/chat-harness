use async_trait::async_trait;
use serde_json::{Map, Value};

use super::ChatId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments_json: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("invalid tool arguments")]
    InvalidArguments,
    #[error("tool unavailable")]
    Unavailable,
    #[error("tool result too long")]
    ResultTooLong,
}

/// The chat a tool works for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolContext {
    pub chat_id: ChatId,
}

/// Whether a tool is offered in a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Hidden,
    /// Offered with optional instructions that join the system prompt.
    Offered {
        instructions: Option<String>,
    },
}

pub struct ToolOutput {
    /// Structured data passed to the next model round.
    pub observation: Value,
    /// Optional plain text for the public activity timeline.
    pub display: Option<String>,
    /// Optional structured data for the public activity timeline.
    pub details: Option<Value>,
    /// Rules the model receives as a system message right after the observation.
    pub instructions: Option<String>,
}

#[async_trait]
pub trait Tool: Send + Sync {
    /// Describes the operation and its input schema to the model.
    fn definition(&self) -> &ToolDefinition;

    /// Decides whether the tool is offered in the chat. Tools are offered without instructions
    /// unless they say otherwise.
    async fn availability(&self, _context: ToolContext) -> Availability {
        Availability::Offered { instructions: None }
    }

    /// Validates the input and returns a model observation with optional public output.
    /// The caller can drop this future on interruption or timeout.
    /// Keep cancellable work scoped to the future.
    async fn execute(
        &self,
        context: ToolContext,
        arguments: Map<String, Value>,
    ) -> Result<ToolOutput, ToolError>;
}

impl ToolCall {
    pub const MAX_ID_BYTES: usize = 128;
    pub const MAX_ARGUMENT_BYTES: usize = 4096;
}
