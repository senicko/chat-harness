use async_trait::async_trait;
use futures_util::stream::BoxStream;
use uuid::Uuid;

pub type MessageId = Uuid;

/// Position of an event in a message stream.
pub type EntryId = String;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageEvent {
    Started,
    Delta(String),
    Finished,
    Failed,
}

impl MessageEvent {
    /// No events follow a terminal event.
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished | Self::Failed)
    }
}

pub type MessageEventStream = BoxStream<'static, anyhow::Result<(EntryId, MessageEvent)>>;

/// Events produced while generating a single message.
#[async_trait]
pub trait MessageEventLog: Send + Sync {
    async fn append(&self, message_id: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId>;
    async fn exists(&self, message_id: MessageId) -> anyhow::Result<bool>;
    fn read(&self, message_id: MessageId, after: Option<EntryId>) -> MessageEventStream;
}
