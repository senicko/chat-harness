use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use anyhow::Context;

use crate::domain::{
    chat::ChatId,
    inference::ModelStatus,
    knowledge::{Document, DocumentId, DocumentRepository},
    knowledge::{
        lexical::{ChunkId, Embedder, EmbeddingInput, LexicalGraph, Passage},
        subject::{EntityFacts, Fact, Statement, SubjectGraph, entity_key},
    },
};

/// How many passages each ranking contributes before they are merged.
const CANDIDATES: u32 = 20;

/// Rank offset of reciprocal rank fusion. Larger values flatten the advantage of top ranks.
const FUSION_OFFSET: f64 = 60.0;

const MAX_FACTS: usize = 12;

/// How many entities an entity lookup matches.
const MAX_ENTITIES: u32 = 8;

/// Passages that answer a query, with the facts read from them.
#[derive(Debug, Default, PartialEq)]
pub struct Findings {
    /// Best match first.
    pub passages: Vec<Passage>,
    /// Facts read from the passages, most confident first.
    pub facts: Vec<Fact>,
}

/// Searches the documents attached to a chat.
pub struct DocumentSearch {
    documents: Arc<dyn DocumentRepository>,
    lexical: Arc<dyn LexicalGraph>,
    subjects: Arc<dyn SubjectGraph>,
    embedder: Arc<dyn Embedder>,
}

impl DocumentSearch {
    pub fn new(
        documents: Arc<dyn DocumentRepository>,
        lexical: Arc<dyn LexicalGraph>,
        subjects: Arc<dyn SubjectGraph>,
        embedder: Arc<dyn Embedder>,
    ) -> Self {
        Self {
            documents,
            lexical,
            subjects,
            embedder,
        }
    }

    /// Lists the documents attached to a chat that have searchable text, in attachment order.
    pub async fn searchable(&self, chat_id: ChatId) -> anyhow::Result<Vec<Document>> {
        let attached: Vec<_> = self
            .documents
            .list(chat_id)
            .await?
            .into_iter()
            .map(|attachment| attachment.document)
            .collect();
        let ids: Vec<_> = attached.iter().map(|document| document.id).collect();
        let chunked: HashSet<_> = self.lexical.chunked(&ids).await?.into_iter().collect();

        Ok(attached
            .into_iter()
            .filter(|document| chunked.contains(&document.id))
            .collect())
    }

    /// Finds the passages of a chat's documents that best match a query. Keyword and vector
    /// rankings are merged, and keyword results alone are used while vectors are unavailable.
    pub async fn search(
        &self,
        chat_id: ChatId,
        query: &str,
        limit: usize,
    ) -> anyhow::Result<Findings> {
        let documents: Vec<_> = self
            .searchable(chat_id)
            .await?
            .into_iter()
            .map(|document| document.id)
            .collect();

        if documents.is_empty() {
            return Ok(Findings::default());
        }

        let keyword = self
            .lexical
            .keyword_search(&documents, query, CANDIDATES)
            .await?;
        let semantic = self
            .semantic(&documents, query)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!("vector search failed: {error:#}");
                Vec::new()
            });

        let passages = fuse([keyword, semantic], limit);
        let chunks: Vec<_> = passages.iter().map(|passage| passage.chunk_id).collect();
        let facts = distinct(
            self.subjects.facts(&chunks).await?,
            |fact| &fact.statement,
            MAX_FACTS,
        );

        Ok(Findings { passages, facts })
    }

    /// Lists the searchable documents of a chat that have extracted entities, in attachment order.
    pub async fn extracted(&self, chat_id: ChatId) -> anyhow::Result<Vec<Document>> {
        let searchable = self.searchable(chat_id).await?;
        let ids: Vec<_> = searchable.iter().map(|document| document.id).collect();
        let extracted: HashSet<_> = self.subjects.extracted(&ids).await?.into_iter().collect();

        Ok(searchable
            .into_iter()
            .filter(|document| extracted.contains(&document.id))
            .collect())
    }

    /// Finds entities of a chat's documents whose names contain every word of a name, and up to
    /// limit facts about them from any page, without repeated statements.
    pub async fn entity(
        &self,
        chat_id: ChatId,
        name: &str,
        limit: usize,
    ) -> anyhow::Result<EntityFacts> {
        let documents: Vec<_> = self
            .extracted(chat_id)
            .await?
            .into_iter()
            .map(|document| document.id)
            .collect();
        let fetched = u32::try_from(limit.saturating_mul(2)).unwrap_or(u32::MAX);

        let mut found = self
            .subjects
            .entity_facts(&documents, name, MAX_ENTITIES, fetched)
            .await?;

        found.facts = distinct(found.facts, |fact| &fact.statement, limit);

        Ok(found)
    }

    async fn semantic(
        &self,
        documents: &[DocumentId],
        query: &str,
    ) -> anyhow::Result<Vec<Passage>> {
        if !matches!(self.embedder.status().await, Ok(ModelStatus::Ready)) {
            return Ok(Vec::new());
        }

        let vector = self
            .embedder
            .embed(&[EmbeddingInput::Query(query)])
            .await?
            .pop()
            .context("missing query vector")?;

        self.lexical
            .vector_search(documents, self.embedder.model(), &vector, CANDIDATES)
            .await
    }
}

/// Merges rankings with reciprocal rank fusion, so passages ranked high by either ranking come
/// first and passages found by both rise above the rest.
fn fuse(rankings: impl IntoIterator<Item = Vec<Passage>>, limit: usize) -> Vec<Passage> {
    let mut scored: HashMap<ChunkId, (f64, Passage)> = HashMap::new();

    for ranking in rankings {
        for (rank, passage) in ranking.into_iter().enumerate() {
            let score = 1.0 / (FUSION_OFFSET + rank as f64 + 1.0);

            scored.entry(passage.chunk_id).or_insert((0.0, passage)).0 += score;
        }
    }

    let mut merged: Vec<_> = scored.into_values().collect();
    merged.sort_by(|(a, first), (b, second)| {
        b.total_cmp(a)
            .then_with(|| first.chunk_id.cmp(&second.chunk_id))
    });

    merged
        .into_iter()
        .take(limit)
        .map(|(_, passage)| passage)
        .collect()
}

/// Keeps the first copy of each statement, up to limit. Statements are compared by entity key and
/// lowercase predicate.
fn distinct<T>(items: Vec<T>, statement: impl Fn(&T) -> &Statement, limit: usize) -> Vec<T> {
    let mut seen = HashSet::new();

    items
        .into_iter()
        .filter(|item| {
            let statement = statement(item);

            seen.insert((
                entity_key(&statement.subject),
                statement.predicate.to_lowercase(),
                entity_key(&statement.object),
            ))
        })
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::domain::knowledge::lexical::Pages;

    fn passage(chunk_id: ChunkId) -> Passage {
        Passage {
            chunk_id,
            document_id: Uuid::nil(),
            document_name: "Book.pdf".into(),
            pages: Pages { first: 1, last: 1 },
            text: String::new(),
        }
    }

    fn ids(passages: &[Passage]) -> Vec<ChunkId> {
        passages.iter().map(|passage| passage.chunk_id).collect()
    }

    #[test]
    fn passages_found_by_both_rankings_come_first() {
        let keyword = vec![passage(1), passage(2), passage(3)];
        let semantic = vec![passage(4), passage(3), passage(5)];

        assert_eq!(ids(&fuse([keyword, semantic], 3)), vec![3, 1, 4]);
    }

    #[test]
    fn a_single_ranking_keeps_its_order() {
        assert_eq!(
            ids(&fuse([vec![passage(9), passage(2)], Vec::new()], 5)),
            vec![9, 2]
        );
    }

    #[test]
    fn repeated_statements_collapse_to_the_most_confident() {
        let fact = |subject: &str, confidence| Fact {
            statement: Statement {
                subject: subject.into(),
                predicate: "has_issue".into(),
                object: "lens".into(),
                confidence,
            },
            chunk_id: 1,
        };

        assert_eq!(
            distinct(
                vec![fact("Canon_A", 0.9), fact("canon a", 0.5)],
                |fact| &fact.statement,
                MAX_FACTS,
            ),
            vec![fact("Canon_A", 0.9)]
        );
    }
}
