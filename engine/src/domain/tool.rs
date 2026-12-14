use async_trait::async_trait;
use serde_json::{Map, Value};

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
}

pub struct ToolOutput {
    /// Structured data passed to the next model round.
    pub observation: Value,
    /// Optional plain text for the public activity timeline.
    pub display: Option<String>,
}

#[async_trait]
pub trait Tool: Send + Sync {
    /// Describes the operation and its input schema to the model.
    fn definition(&self) -> &ToolDefinition;

    /// Validates the input and returns a model observation with optional public output.
    /// The caller can drop this future on interruption or timeout.
    /// Keep cancellable work scoped to the future.
    async fn execute(&self, arguments: Map<String, Value>) -> Result<ToolOutput, ToolError>;
}

impl ToolCall {
    pub const MAX_ARGUMENT_BYTES: usize = 4096;
}
