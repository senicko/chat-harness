use async_trait::async_trait;
use uuid::Uuid;

use super::lexical::{ChunkId, Pages, StoredChunk};
use crate::domain::knowledge::DocumentId;

pub type RunId = Uuid;

/// An entity named in a chunk, as a model read it.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedEntity {
    pub name: String,
    /// One lowercase word such as person, organization or concept.
    pub kind: String,
}

/// A statement read from a chunk. The subject names an entity and the object names an entity
/// or holds a value.
#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    /// How clearly the chunk states the fact, from 0 to 1.
    pub confidence: f32,
}

/// Everything a model read in one chunk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChunkExtraction {
    pub entities: Vec<ExtractedEntity>,
    pub facts: Vec<Statement>,
}

/// A stored fact with the chunk it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub statement: Statement,
    pub chunk_id: ChunkId,
}

/// An entity whose name matches a lookup.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityMatch {
    pub name: String,
    pub kind: String,
    /// How many chunks mention the entity.
    pub mentions: u32,
}

/// A stored fact with the pages it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct SourcedFact {
    pub statement: Statement,
    pub document_id: DocumentId,
    pub document_name: String,
    pub pages: Pages,
}

/// Entities that match a lookup and the facts about them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EntityFacts {
    /// Closest match first.
    pub entities: Vec<EntityMatch>,
    /// Facts about closer matches first, then the most confident.
    pub facts: Vec<SourcedFact>,
}

/// Identifies an entity within one run, so that different spellings of a name share one node.
pub fn entity_key(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

#[async_trait]
pub trait SubjectGraph: Send + Sync {
    /// Returns the run of a document by the same model and prompt, finished or not, or starts one.
    async fn open_run(
        &self,
        document: DocumentId,
        model: &str,
        prompt_version: u32,
    ) -> anyhow::Result<RunId>;

    /// Lists the chunks of the run's document in reading order that the run has not read yet.
    async fn unread_chunks(&self, run: RunId) -> anyhow::Result<Vec<StoredChunk>>;

    /// Records what the run read in one chunk. Entities with the same key share one node within
    /// the run, and every entity and fact links to the chunk.
    async fn record(
        &self,
        run: RunId,
        chunk: ChunkId,
        extraction: &ChunkExtraction,
    ) -> anyhow::Result<()>;

    /// Completes the run and removes the other runs of its document.
    async fn complete_run(&self, run: RunId) -> anyhow::Result<()>;

    /// Lists facts read from the chunks, most confident first. Each document contributes facts
    /// from one run, the completed one if there is one and otherwise the newest.
    async fn facts(&self, chunks: &[ChunkId]) -> anyhow::Result<Vec<Fact>>;

    /// Lists the documents that have recorded entities.
    async fn extracted(&self, documents: &[DocumentId]) -> anyhow::Result<Vec<DocumentId>>;

    /// Finds up to entity_limit entities of the documents whose names contain every word of a
    /// name, an exact name first and then the shortest. Returns them with up to fact_limit facts
    /// that have one of them as subject or object. Each document contributes from one run, as
    /// with facts.
    async fn entity_facts(
        &self,
        documents: &[DocumentId],
        name: &str,
        entity_limit: u32,
        fact_limit: u32,
    ) -> anyhow::Result<EntityFacts>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_case_spacing_and_punctuation() {
        assert_eq!(entity_key("  Canon_A "), entity_key("canon a"));
        assert_eq!(entity_key("ACME, Corp."), "acme corp");
        assert_eq!(entity_key("Łódź"), "łódź");
        assert_eq!(entity_key("..."), "");
    }
}
