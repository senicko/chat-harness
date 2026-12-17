pub mod chunker;
mod extraction;
pub mod indexing;
pub mod search;

use std::{path::PathBuf, sync::Arc};

use crate::application::ensure_chat;
use crate::domain::{
    chat::{ChatId, ChatRepository},
    knowledge::indexing::{DocumentIndex, DocumentIndexes},
    knowledge::{
        Attachment, AttachmentId, Document, DocumentFiles, DocumentId, DocumentReader,
        DocumentRepository, Fingerprint, ReadingPosition,
    },
};

#[derive(Debug, thiserror::Error)]
pub enum AttachmentError {
    #[error("chat {0} not found")]
    ChatNotFound(ChatId),

    #[error("attachment {0} not found")]
    AttachmentNotFound(AttachmentId),

    #[error("No file exists at {0}.")]
    FileNotFound(PathBuf),

    #[error("The path must be absolute and valid UTF-8.")]
    InvalidPath,

    #[error("The file is not a PDF.")]
    NotPdf,

    #[error("The chosen file has different content than the attached one.")]
    ContentMismatch,

    #[error("A reading position needs a page from 1 and an offset from 0 to 1.")]
    InvalidReadingPosition,

    #[error(transparent)]
    Unexpected(#[from] anyhow::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListedAttachment {
    pub attachment: Attachment,
    /// Whether the file still exists at its recorded path.
    pub available: bool,
    pub index: DocumentIndex,
    /// Where the document was last read, in any chat.
    pub reading_position: Option<ReadingPosition>,
}

/// Finds an attachment of a chat. Fails with ChatNotFound or AttachmentNotFound.
async fn find_attachment(
    chats: &dyn ChatRepository,
    documents: &dyn DocumentRepository,
    chat_id: ChatId,
    id: AttachmentId,
) -> Result<Attachment, AttachmentError> {
    ensure_chat(chats, chat_id, AttachmentError::ChatNotFound).await?;

    documents
        .find(chat_id, id)
        .await?
        .ok_or(AttachmentError::AttachmentNotFound(id))
}

/// Keeps track of local documents attached to chats.
pub struct AttachmentService {
    chats: Arc<dyn ChatRepository>,
    documents: Arc<dyn DocumentRepository>,
    files: Arc<dyn DocumentFiles>,
    reader: Arc<dyn DocumentReader>,
    indexes: Arc<dyn DocumentIndexes>,
}

impl AttachmentService {
    pub fn new(
        chats: Arc<dyn ChatRepository>,
        documents: Arc<dyn DocumentRepository>,
        files: Arc<dyn DocumentFiles>,
        reader: Arc<dyn DocumentReader>,
        indexes: Arc<dyn DocumentIndexes>,
    ) -> Self {
        Self {
            chats,
            documents,
            files,
            reader,
            indexes,
        }
    }

    /// Lists the attachments of a chat with whether each file still exists, its index state and
    /// where it was last read. Fails with ChatNotFound.
    pub async fn list(&self, chat_id: ChatId) -> Result<Vec<ListedAttachment>, AttachmentError> {
        self.ensure_chat_exists(chat_id).await?;

        let attachments = self.documents.list(chat_id).await?;
        let ids: Vec<_> = attachments.iter().map(|a| a.document.id).collect();
        let indexes = self.indexes.indexes(&ids).await?;
        let positions = self.documents.reading_positions(&ids).await?;
        let mut listed = Vec::new();

        for ((attachment, index), reading_position) in
            attachments.into_iter().zip(indexes).zip(positions)
        {
            let available = self.files.is_available(&attachment.document.path).await;

            listed.push(ListedAttachment {
                attachment,
                available,
                index,
                reading_position,
            });
        }

        Ok(listed)
    }

    /// Attaches the PDF at an absolute path. Attaching content the chat already has returns the
    /// existing attachment at the new location.
    pub async fn attach(
        &self,
        chat_id: ChatId,
        path: PathBuf,
    ) -> Result<ListedAttachment, AttachmentError> {
        self.ensure_chat_exists(chat_id).await?;

        let document = self.read(path).await?;
        let attachment = self
            .documents
            .attach(chat_id, AttachmentId::now_v7(), &document)
            .await?;

        self.listed(attachment).await
    }

    /// Points an attachment at a new location. A file with different content is refused with
    /// ContentMismatch unless replace is set.
    pub async fn relink(
        &self,
        chat_id: ChatId,
        id: AttachmentId,
        path: PathBuf,
        replace: bool,
    ) -> Result<ListedAttachment, AttachmentError> {
        let current =
            find_attachment(self.chats.as_ref(), self.documents.as_ref(), chat_id, id).await?;

        let document = self.read(path).await?;

        let attachment = if document.sha256 == current.document.sha256 {
            self.documents
                .relocate(current.document.id, &document.path, &document.name)
                .await?;

            Attachment {
                document: Document {
                    id: current.document.id,
                    ..document
                },
                ..current
            }
        } else if replace {
            self.documents
                .repoint(chat_id, id, &document)
                .await?
                .ok_or(AttachmentError::AttachmentNotFound(id))?
        } else {
            return Err(AttachmentError::ContentMismatch);
        };

        self.listed(attachment).await
    }

    /// Removes an attachment from a chat and forgets its document once no chat attaches it. Fails
    /// with ChatNotFound or AttachmentNotFound.
    pub async fn detach(&self, chat_id: ChatId, id: AttachmentId) -> Result<(), AttachmentError> {
        self.ensure_chat_exists(chat_id).await?;

        if !self.documents.detach(chat_id, id).await? {
            return Err(AttachmentError::AttachmentNotFound(id));
        }

        Ok(())
    }

    /// Records where the document of an attachment was last read. Every chat that attached the
    /// same document shares the position. Fails with InvalidReadingPosition for a page of 0 or an
    /// offset outside 0 to 1.
    pub async fn save_reading_position(
        &self,
        chat_id: ChatId,
        id: AttachmentId,
        page: u32,
        offset: f64,
    ) -> Result<(), AttachmentError> {
        let position =
            ReadingPosition::new(page, offset).ok_or(AttachmentError::InvalidReadingPosition)?;

        let attachment =
            find_attachment(self.chats.as_ref(), self.documents.as_ref(), chat_id, id).await?;

        self.documents
            .save_reading_position(attachment.document.id, position)
            .await?;

        Ok(())
    }

    async fn read(&self, path: PathBuf) -> Result<Document, AttachmentError> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned);
        let Some(name) = name.filter(|_| path.is_absolute() && path.to_str().is_some()) else {
            return Err(AttachmentError::InvalidPath);
        };

        let Fingerprint { sha256, size, pdf } = self
            .files
            .fingerprint(&path)
            .await?
            .ok_or_else(|| AttachmentError::FileNotFound(path.clone()))?;
        if !pdf {
            return Err(AttachmentError::NotPdf);
        }

        let title = self.title(&path).await;

        Ok(Document {
            id: DocumentId::now_v7(),
            sha256,
            size,
            path,
            name,
            title,
        })
    }

    /// Reads the title from the PDF metadata. A file whose metadata cannot be read has no title.
    async fn title(&self, path: &std::path::Path) -> Option<String> {
        self.reader.title(path).await.unwrap_or_else(|error| {
            tracing::debug!("could not read the PDF title: {error:#}");

            None
        })
    }

    /// Lists an attachment whose file was just found at its path.
    async fn listed(&self, attachment: Attachment) -> Result<ListedAttachment, AttachmentError> {
        let id = attachment.document.id;
        let index = self.indexes.index(id).await?;
        let reading_position = self
            .documents
            .reading_positions(&[id])
            .await?
            .into_iter()
            .next()
            .flatten();

        Ok(ListedAttachment {
            attachment,
            available: true,
            index,
            reading_position,
        })
    }

    async fn ensure_chat_exists(&self, chat_id: ChatId) -> Result<(), AttachmentError> {
        ensure_chat(self.chats.as_ref(), chat_id, AttachmentError::ChatNotFound).await
    }
}
