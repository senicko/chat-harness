use anyhow::Context;
use async_trait::async_trait;

use crate::domain::knowledge::DocumentId;

/// Progress of turning a document into knowledge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexState {
    /// Nobody asked to index the document.
    NotIndexed,
    Queued,
    /// The embedding model is downloading.
    Downloading {
        received: u64,
        total: u64,
    },
    /// The text is being read and cut into chunks.
    Reading,
    Embedding {
        done: u64,
        total: u64,
    },
    /// A language model is reading entities and facts from the chunks.
    Extracting {
        done: u64,
        total: u64,
    },
    Ready,
    Failed {
        message: String,
    },
}

impl IndexState {
    /// Whether indexing is waiting or running.
    pub fn is_active(&self) -> bool {
        !matches!(self, Self::NotIndexed | Self::Ready | Self::Failed { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentIndex {
    pub state: IndexState,
    /// Whether the document has chunks that searches can return.
    pub searchable: bool,
}

#[async_trait]
pub trait DocumentIndexes: Send + Sync {
    /// Reads the index of each document, in the given order.
    async fn indexes(&self, documents: &[DocumentId]) -> anyhow::Result<Vec<DocumentIndex>>;

    /// Reads the index of one document.
    async fn index(&self, document: DocumentId) -> anyhow::Result<DocumentIndex> {
        self.indexes(&[document])
            .await?
            .pop()
            .context("missing document index")
    }

    /// Records the progress of a document.
    async fn set_state(&self, document: DocumentId, state: &IndexState) -> anyhow::Result<()>;

    /// Fails every waiting or running index with the message and returns how many there were.
    async fn fail_active(&self, message: &str) -> anyhow::Result<u64>;
}
