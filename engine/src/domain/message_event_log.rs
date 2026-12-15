use async_trait::async_trait;
use futures_util::stream::BoxStream;

use super::chat::{MessageId, ToolActivity};

/// Position of an event in a message stream.
pub type EntryId = String;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageEvent {
    Started,
    /// Text appended to the reasoning of the message.
    Reasoning(String),
    /// Text appended to the content of the message.
    Delta(String),
    Tool(ToolActivity),
    Finished,
    Interrupted,
    Failed,
}

impl MessageEvent {
    /// No events follow a terminal event.
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::Interrupted | Self::Failed)
    }
}

pub type MessageEventStream = BoxStream<'static, anyhow::Result<(EntryId, MessageEvent)>>;

/// Events produced while generating a single message.
#[async_trait]
pub trait MessageEventLog: Send + Sync {
    /// Appends an event to the stream of the message, creating the stream on the first event, and
    /// returns the id of the new entry.
    async fn append(&self, message_id: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId>;

    /// Returns whether the message has a stream that has not expired.
    async fn exists(&self, message_id: MessageId) -> anyhow::Result<bool>;

    /// Streams the events after the given entry, or from the start, waiting for new events until
    /// a terminal event arrives or the stream expires.
    fn read(&self, message_id: MessageId, after: Option<EntryId>) -> MessageEventStream;
}
