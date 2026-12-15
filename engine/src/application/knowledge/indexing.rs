use std::{collections::HashSet, sync::Arc, time::Duration};

use anyhow::Context;
use parking_lot::Mutex;
use tokio::{
    sync::mpsc,
    time::{Instant, timeout},
};

use super::{
    AttachmentError,
    chunker::chunk_pages,
    extraction::{ExtractionEnd, extract_with_current_model},
    find_attachment,
};
use crate::domain::{
    chat::{ChatId, ChatRepository},
    inference::{ExtractionModels, ModelStatus},
    knowledge::{
        AttachmentId, Document, DocumentFiles, DocumentId, DocumentReader, DocumentRepository,
    },
    knowledge::{
        indexing::{DocumentIndex, DocumentIndexes, IndexState},
        lexical::{Embedder, EmbeddingInput, LexicalGraph},
        subject::SubjectGraph,
    },
};

const EMBEDDING_BATCH: usize = 32;
const EMBEDDING_TIMEOUT: Duration = Duration::from_secs(120);
const DOWNLOAD_POLL: Duration = Duration::from_millis(500);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// How long a requested download may take to start before the model counts as missing.
const DOWNLOAD_GRACE: Duration = Duration::from_secs(15);

const INTERRUPTED: &str = "Embedding was interrupted. Choose Embed to continue.";

/// Reasons an index fails that the user can act on.
#[derive(Debug, thiserror::Error)]
pub(super) enum IndexFailure {
    #[error("The file was moved or deleted. Relink it and try again.")]
    FileMissing,

    #[error("The file changed since it was attached. Relink it and try again.")]
    FileChanged,

    #[error("This PDF has no selectable text.")]
    NoText,

    #[error("The embedding model could not be downloaded.")]
    ModelDownload,

    #[error("Search is ready, but the model could not read facts. Choose Embed to retry.")]
    ExtractionModel,
}

/// Everything the indexer reads from and writes to.
pub struct IndexingPorts {
    pub chats: Arc<dyn ChatRepository>,
    pub documents: Arc<dyn DocumentRepository>,
    pub files: Arc<dyn DocumentFiles>,
    pub indexes: Arc<dyn DocumentIndexes>,
    pub reader: Arc<dyn DocumentReader>,
    pub embedder: Arc<dyn Embedder>,
    pub lexical: Arc<dyn LexicalGraph>,
    pub subjects: Arc<dyn SubjectGraph>,
    pub models: Arc<dyn ExtractionModels>,
}

struct Job {
    chat_id: ChatId,
    document: Document,
}

/// Turns attached documents into a lexical graph for search and a subject graph of extracted
/// facts. Documents are indexed one at a time in the order they were requested.
pub struct IndexingService {
    chats: Arc<dyn ChatRepository>,
    documents: Arc<dyn DocumentRepository>,
    files: Arc<dyn DocumentFiles>,
    indexes: Arc<dyn DocumentIndexes>,
    active: Arc<Mutex<HashSet<DocumentId>>>,
    jobs: mpsc::UnboundedSender<Job>,
}

impl IndexingService {
    /// Starts the worker that indexes queued documents. Must be called within a Tokio runtime.
    pub fn start(ports: IndexingPorts) -> Self {
        let (jobs, queue) = mpsc::unbounded_channel();
        let active = Arc::new(Mutex::new(HashSet::new()));

        let service = Self {
            chats: ports.chats.clone(),
            documents: ports.documents.clone(),
            files: ports.files.clone(),
            indexes: ports.indexes.clone(),
            active: active.clone(),
            jobs,
        };

        tokio::spawn(Indexer { ports }.work(queue, active));

        service
    }

    /// Queues an attached document for indexing. A waiting, running or finished index is returned
    /// unchanged, and a failed one continues where it stopped.
    pub async fn index(
        &self,
        chat_id: ChatId,
        attachment_id: AttachmentId,
    ) -> Result<DocumentIndex, AttachmentError> {
        let document = find_attachment(
            self.chats.as_ref(),
            self.documents.as_ref(),
            chat_id,
            attachment_id,
        )
        .await?
        .document;

        if !self.files.is_available(&document.path).await {
            return Err(AttachmentError::FileNotFound(document.path));
        }

        let current = self.indexes.index(document.id).await?;

        if current.state == IndexState::Ready || !self.active.lock().insert(document.id) {
            return Ok(current);
        }

        let id = document.id;
        let queued = async {
            self.indexes.set_state(id, &IndexState::Queued).await?;

            self.jobs
                .send(Job { chat_id, document })
                .ok()
                .context("indexer stopped")
        };

        if let Err(error) = queued.await {
            self.active.lock().remove(&id);
            return Err(error.into());
        }

        Ok(DocumentIndex {
            state: IndexState::Queued,
            searchable: current.searchable,
        })
    }

    /// Fails the indexes that a previous run of the engine left waiting or running, and returns
    /// how many there were. Indexing them again continues where they stopped.
    pub async fn fail_interrupted(&self) -> anyhow::Result<u64> {
        self.indexes.fail_active(INTERRUPTED).await
    }
}

struct Indexer {
    ports: IndexingPorts,
}

impl Indexer {
    async fn work(
        self,
        mut queue: mpsc::UnboundedReceiver<Job>,
        active: Arc<Mutex<HashSet<DocumentId>>>,
    ) {
        while let Some(job) = queue.recv().await {
            let id = job.document.id;

            if let Err(error) = self.run(&job).await {
                tracing::warn!(document = %id, "indexing failed: {error:#}");

                let message = match error.downcast_ref::<IndexFailure>() {
                    Some(failure) => failure.to_string(),
                    None => "Embedding stopped because of an unexpected error.".into(),
                };
                let failed = IndexState::Failed { message };

                if let Err(error) = self.ports.indexes.set_state(id, &failed).await {
                    tracing::warn!(document = %id, "could not record the failure: {error:#}");
                }
            }

            active.lock().remove(&id);
        }
    }

    async fn run(&self, job: &Job) -> anyhow::Result<()> {
        let document = &job.document;

        self.prepare_embedder(document.id).await?;
        self.chunk(document).await?;
        self.embed(document).await?;
        self.extract(job.chat_id, document).await?;

        self.ports
            .indexes
            .set_state(document.id, &IndexState::Ready)
            .await
    }

    async fn set(&self, document: DocumentId, state: IndexState) -> anyhow::Result<()> {
        self.ports.indexes.set_state(document, &state).await
    }

    /// Downloads the embedding model once when it is missing and waits until it is installed.
    async fn prepare_embedder(&self, document: DocumentId) -> anyhow::Result<()> {
        timeout(DOWNLOAD_TIMEOUT, self.wait_for_embedder(document))
            .await
            .map_err(|_| IndexFailure::ModelDownload)?
    }

    async fn wait_for_embedder(&self, document: DocumentId) -> anyhow::Result<()> {
        let embedder = &self.ports.embedder;
        let mut requested: Option<Instant> = None;

        loop {
            match (embedder.status().await?, requested) {
                (ModelStatus::Ready, _) => return Ok(()),
                (ModelStatus::Missing | ModelStatus::Paused { .. }, None) => {
                    embedder.install().await?;
                    requested = Some(Instant::now());
                }
                (ModelStatus::Missing | ModelStatus::Paused { .. }, Some(at))
                    if at.elapsed() >= DOWNLOAD_GRACE =>
                {
                    return Err(IndexFailure::ModelDownload.into());
                }
                (ModelStatus::Missing | ModelStatus::Paused { .. }, Some(_)) => {}
                (ModelStatus::Downloading { received, total }, _) => {
                    self.set(document, IndexState::Downloading { received, total })
                        .await?;
                }
            }

            tokio::time::sleep(DOWNLOAD_POLL).await;
        }
    }

    /// Cuts the document into chunks unless it already has them. Fails when the file no longer
    /// has the attached content.
    async fn chunk(&self, document: &Document) -> anyhow::Result<()> {
        if self.ports.lexical.chunk_count(document.id).await? > 0 {
            return Ok(());
        }

        self.set(document.id, IndexState::Reading).await?;

        let fingerprint = self
            .ports
            .files
            .fingerprint(&document.path)
            .await?
            .ok_or(IndexFailure::FileMissing)?;
        if fingerprint.sha256 != document.sha256 {
            return Err(IndexFailure::FileChanged.into());
        }

        let pages = self.ports.reader.pages(&document.path).await?;
        let chunks = chunk_pages(&pages);
        if chunks.is_empty() {
            return Err(IndexFailure::NoText.into());
        }

        self.ports
            .lexical
            .replace_chunks(document.id, &chunks)
            .await
    }

    async fn embed(&self, document: &Document) -> anyhow::Result<()> {
        let model = self.ports.embedder.model();
        let pending = self
            .ports
            .lexical
            .chunks_without_embedding(document.id, model)
            .await?;
        let total = u64::from(self.ports.lexical.chunk_count(document.id).await?);
        let mut done = total - pending.len() as u64;
        let title = embedding_title(&document.name);

        for batch in pending.chunks(EMBEDDING_BATCH) {
            self.set(document.id, IndexState::Embedding { done, total })
                .await?;

            let inputs: Vec<_> = batch
                .iter()
                .map(|chunk| EmbeddingInput::Passage {
                    title,
                    text: &chunk.text,
                })
                .collect();
            let vectors = timeout(EMBEDDING_TIMEOUT, self.ports.embedder.embed(&inputs))
                .await
                .context("embedding timed out")??;
            let embeddings: Vec<_> = batch.iter().map(|chunk| chunk.id).zip(vectors).collect();

            self.ports
                .lexical
                .store_embeddings(model, &embeddings)
                .await?;

            done += batch.len() as u64;
        }

        Ok(())
    }

    /// Reads entities and facts from every chunk with the fact reading model. Replies that break the
    /// schema count as read with nothing found. Model failures leave the chunk unread.
    async fn extract(&self, chat_id: ChatId, document: &Document) -> anyhow::Result<()> {
        let ports = &self.ports;
        let id = document.id;
        let progress = move |done, total| self.set(id, IndexState::Extracting { done, total });

        loop {
            let end = extract_with_current_model(
                ports.models.as_ref(),
                ports.subjects.as_ref(),
                ports.lexical.as_ref(),
                chat_id,
                document,
                &progress,
            )
            .await?;

            if end == ExtractionEnd::Done {
                return Ok(());
            }
        }
    }
}

/// The document title given to the embedding model, which is the file name without its extension.
fn embedding_title(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_drop_the_extension() {
        assert_eq!(embedding_title("Agentic GraphRAG.pdf"), "Agentic GraphRAG");
        assert_eq!(embedding_title("notes"), "notes");
    }
}
