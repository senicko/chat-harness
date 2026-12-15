use async_trait::async_trait;

use crate::domain::{inference::ModelStatus, knowledge::DocumentId};

pub type ChunkId = i64;

/// Text of one page, numbered from 1 in reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub number: u32,
    pub text: String,
}

/// Inclusive range of page numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pages {
    pub first: u32,
    pub last: u32,
}

/// A passage cut from a document, before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Position in reading order, starting at 0.
    pub ordinal: u32,
    pub pages: Pages,
    pub text: String,
}

/// A stored chunk waiting to be embedded or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredChunk {
    pub id: ChunkId,
    pub text: String,
}

/// A stored chunk returned by a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub chunk_id: ChunkId,
    pub document_id: DocumentId,
    pub document_name: String,
    pub pages: Pages,
    pub text: String,
}

/// Text to embed. Queries and passages are embedded with different prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingInput<'a> {
    Query(&'a str),
    Passage { title: &'a str, text: &'a str },
}

#[async_trait]
pub trait Embedder: Send + Sync {
    /// Names the model. Vectors are compared only with vectors of the same model.
    fn model(&self) -> &'static str;

    /// Reports whether the model is downloaded or downloading.
    async fn status(&self) -> anyhow::Result<ModelStatus>;

    /// Starts the model download unless the model is downloaded or downloading.
    async fn install(&self) -> anyhow::Result<()>;

    /// Returns one unit length vector per input, in input order. Fails unless the model is downloaded.
    async fn embed(&self, inputs: &[EmbeddingInput<'_>]) -> anyhow::Result<Vec<Vec<f32>>>;
}

#[async_trait]
pub trait LexicalGraph: Send + Sync {
    /// Lists the documents that have stored chunks.
    async fn chunked(&self, documents: &[DocumentId]) -> anyhow::Result<Vec<DocumentId>>;

    /// Stores the chunks of a document in place of any earlier ones.
    async fn replace_chunks(&self, document: DocumentId, chunks: &[Chunk]) -> anyhow::Result<()>;

    /// Lists the chunks of a document in reading order that have no vector from the model.
    async fn chunks_without_embedding(
        &self,
        document: DocumentId,
        model: &str,
    ) -> anyhow::Result<Vec<StoredChunk>>;

    /// Counts the chunks of a document.
    async fn chunk_count(&self, document: DocumentId) -> anyhow::Result<u32>;

    /// Stores chunk vectors from the model, replacing vectors from any model.
    async fn store_embeddings(
        &self,
        model: &str,
        embeddings: &[(ChunkId, Vec<f32>)],
    ) -> anyhow::Result<()>;

    /// Finds chunks of the documents that contain the words of a query, best match first.
    async fn keyword_search(
        &self,
        documents: &[DocumentId],
        query: &str,
        limit: u32,
    ) -> anyhow::Result<Vec<Passage>>;

    /// Finds chunks of the documents whose vectors from the model are closest to a query vector,
    /// closest first. Fails when vector search is unavailable.
    async fn vector_search(
        &self,
        documents: &[DocumentId],
        model: &str,
        vector: &[f32],
        limit: u32,
    ) -> anyhow::Result<Vec<Passage>>;
}
