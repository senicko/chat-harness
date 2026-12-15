//! Knowledge read from attached documents, kept in two graphs.
//!
//! The lexical graph holds the original text as ordered chunks with vectors for search.
//! The subject graph holds entities and facts a language model read from those chunks,
//! each linked to the chunk it came from.

pub mod indexing;
pub mod lexical;
pub mod subject;

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use uuid::Uuid;

use self::lexical::Page;
use crate::domain::chat::ChatId;

pub type DocumentId = Uuid;
pub type AttachmentId = Uuid;

/// A file identified by its content and the location it was last seen at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: DocumentId,
    /// Lowercase hex SHA-256 of the file content.
    pub sha256: String,
    pub size: u64,
    pub path: PathBuf,
    pub name: String,
    /// The title the PDF declares in its metadata.
    pub title: Option<String>,
}

impl Document {
    /// The title from the PDF metadata, or the file name when there is none.
    pub fn display_name(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub id: AttachmentId,
    pub chat_id: ChatId,
    pub document: Document,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub sha256: String,
    pub size: u64,
    /// Whether the content starts with a PDF header.
    pub pdf: bool,
}

#[async_trait]
pub trait DocumentRepository: Send + Sync {
    /// Lists the attachments of a chat in the order they were attached.
    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Attachment>>;

    /// Returns an attachment of a chat, or None if it does not exist.
    async fn find(&self, chat_id: ChatId, id: AttachmentId) -> anyhow::Result<Option<Attachment>>;

    /// Attaches a document to a chat. Content that is already stored is reused and moved to the
    /// new location, and content already attached to the chat returns the existing attachment.
    async fn attach(
        &self,
        chat_id: ChatId,
        candidate: AttachmentId,
        document: &Document,
    ) -> anyhow::Result<Attachment>;

    /// Records a new location of a stored document.
    async fn relocate(&self, id: DocumentId, path: &Path, name: &str) -> anyhow::Result<()>;

    /// Points an attachment at different content and removes the previous document once nothing
    /// uses it. Returns the existing attachment when the chat already has that content, or None
    /// if the attachment does not exist.
    async fn repoint(
        &self,
        chat_id: ChatId,
        id: AttachmentId,
        document: &Document,
    ) -> anyhow::Result<Option<Attachment>>;

    /// Removes an attachment and its document once nothing uses it. Returns false if the
    /// attachment does not exist.
    async fn detach(&self, chat_id: ChatId, id: AttachmentId) -> anyhow::Result<bool>;
}

#[async_trait]
pub trait DocumentFiles: Send + Sync {
    /// Hashes a file, or returns None when no regular file exists at the path.
    async fn fingerprint(&self, path: &Path) -> anyhow::Result<Option<Fingerprint>>;

    /// Whether a regular file exists at the path.
    async fn is_available(&self, path: &Path) -> bool;
}

#[async_trait]
pub trait DocumentReader: Send + Sync {
    /// Reads the text of every page of a PDF in reading order. Pages without text are empty.
    async fn pages(&self, path: &Path) -> anyhow::Result<Vec<Page>>;

    /// Reads the title a PDF declares in its metadata. Returns None when it declares no usable
    /// title.
    async fn title(&self, path: &Path) -> anyhow::Result<Option<String>>;
}
