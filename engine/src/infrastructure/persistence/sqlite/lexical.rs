use std::collections::HashSet;

use anyhow::ensure;
use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder};

use super::{SqliteStore, push_list};
use crate::domain::{
    knowledge::DocumentId,
    knowledge::lexical::{Chunk, ChunkId, LexicalGraph, Pages, Passage, StoredChunk},
};

#[derive(FromRow)]
struct PassageRow {
    chunk_id: ChunkId,
    document_id: DocumentId,
    document_name: String,
    first_page: i64,
    last_page: i64,
    text: String,
}

const PASSAGE_COLUMNS: &str =
    "SELECT c.id AS chunk_id, c.document_id, coalesce(d.title, d.name) AS document_name,
     c.first_page, c.last_page, c.text ";

/// How many distinct words of a query become search terms.
const MAX_TERMS: usize = 32;

impl TryFrom<PassageRow> for Passage {
    type Error = anyhow::Error;

    fn try_from(row: PassageRow) -> anyhow::Result<Self> {
        Ok(Self {
            chunk_id: row.chunk_id,
            document_id: row.document_id,
            document_name: row.document_name,
            pages: pages(row.first_page, row.last_page)?,
            text: row.text,
        })
    }
}

/// Converts stored page numbers into a page range.
pub(super) fn pages(first: i64, last: i64) -> anyhow::Result<Pages> {
    Ok(Pages {
        first: u32::try_from(first)?,
        last: u32::try_from(last)?,
    })
}

pub(super) fn stored_chunk((id, text): (ChunkId, String)) -> StoredChunk {
    StoredChunk { id, text }
}

/// Turns free text into an FTS5 expression that matches any of its words. Words of four or more
/// characters also match longer words that start with them, so inflected forms are found.
fn match_expression(query: &str) -> Option<String> {
    let mut seen = HashSet::new();
    let terms: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 2)
        .map(str::to_lowercase)
        .filter(|word| seen.insert(word.clone()))
        .take(MAX_TERMS)
        .map(|word| {
            if word.chars().count() >= 4 {
                format!("\"{word}\"*")
            } else {
                format!("\"{word}\"")
            }
        })
        .collect();

    (!terms.is_empty()).then(|| terms.join(" OR "))
}

fn vector_blob(vector: &[f32]) -> Vec<u8> {
    vector
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[async_trait]
impl LexicalGraph for SqliteStore {
    async fn chunked(&self, documents: &[DocumentId]) -> anyhow::Result<Vec<DocumentId>> {
        self.filter_documents(
            "SELECT DISTINCT document_id FROM chunks WHERE document_id IN ",
            documents,
        )
        .await
    }

    async fn replace_chunks(&self, document: DocumentId, chunks: &[Chunk]) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query("DELETE FROM chunks WHERE document_id = ?")
            .bind(document)
            .execute(&mut *tx)
            .await?;

        for chunk in chunks {
            sqlx::query(
                "INSERT INTO chunks (document_id, ordinal, first_page, last_page, text)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(document)
            .bind(i64::from(chunk.ordinal))
            .bind(i64::from(chunk.pages.first))
            .bind(i64::from(chunk.pages.last))
            .bind(&chunk.text)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(())
    }

    async fn chunks_without_embedding(
        &self,
        document: DocumentId,
        model: &str,
    ) -> anyhow::Result<Vec<StoredChunk>> {
        let rows: Vec<(ChunkId, String)> = sqlx::query_as(
            "SELECT c.id, c.text FROM chunks c
             LEFT JOIN chunk_embeddings e ON e.chunk_id = c.id AND e.model = ?
             WHERE c.document_id = ? AND e.chunk_id IS NULL
             ORDER BY c.ordinal",
        )
        .bind(model)
        .bind(document)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(stored_chunk).collect())
    }

    async fn chunk_count(&self, document: DocumentId) -> anyhow::Result<u32> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM chunks WHERE document_id = ?")
            .bind(document)
            .fetch_one(&self.pool)
            .await?;

        Ok(u32::try_from(count)?)
    }

    async fn store_embeddings(
        &self,
        model: &str,
        embeddings: &[(ChunkId, Vec<f32>)],
    ) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;

        for (chunk, vector) in embeddings {
            sqlx::query(
                "INSERT INTO chunk_embeddings (chunk_id, model, embedding) VALUES (?, ?, ?)
                 ON CONFLICT (chunk_id) DO UPDATE
                 SET model = excluded.model, embedding = excluded.embedding",
            )
            .bind(chunk)
            .bind(model)
            .bind(vector_blob(vector))
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        Ok(())
    }

    async fn keyword_search(
        &self,
        documents: &[DocumentId],
        query: &str,
        limit: u32,
    ) -> anyhow::Result<Vec<Passage>> {
        let Some(expression) = match_expression(query) else {
            return Ok(Vec::new());
        };

        let mut search = QueryBuilder::new(PASSAGE_COLUMNS);
        search
            .push(
                "FROM chunk_search
                 JOIN chunks c ON c.id = chunk_search.rowid
                 JOIN documents d ON d.id = c.document_id
                 WHERE chunk_search MATCH ",
            )
            .push_bind(expression)
            .push(" AND c.document_id IN ");
        push_list(&mut search, documents.iter().copied());
        search
            .push(" ORDER BY bm25(chunk_search) LIMIT ")
            .push_bind(i64::from(limit));

        let rows: Vec<PassageRow> = search.build_query_as().fetch_all(&self.pool).await?;

        rows.into_iter().map(Passage::try_from).collect()
    }

    async fn vector_search(
        &self,
        documents: &[DocumentId],
        model: &str,
        vector: &[f32],
        limit: u32,
    ) -> anyhow::Result<Vec<Passage>> {
        ensure!(self.vectors, "vector search is unavailable");
        ensure!(!vector.is_empty(), "empty query vector");

        let mut connection = self.pool.acquire().await?;

        sqlx::query("SELECT vector_init('chunk_embeddings', 'embedding', ?)")
            .bind(format!(
                "type=FLOAT32,dimension={},distance=COSINE",
                vector.len()
            ))
            .execute(&mut *connection)
            .await?;

        let mut search = QueryBuilder::new(PASSAGE_COLUMNS);
        search
            .push("FROM vector_full_scan('chunk_embeddings', 'embedding', ")
            .push_bind(vector_blob(vector))
            .push(
                ") v
                 JOIN chunk_embeddings e ON e.chunk_id = v.rowid
                 JOIN chunks c ON c.id = e.chunk_id
                 JOIN documents d ON d.id = c.document_id
                 WHERE e.model = ",
            )
            .push_bind(model)
            .push(" AND c.document_id IN ");
        push_list(&mut search, documents.iter().copied());
        search
            .push(" ORDER BY v.distance LIMIT ")
            .push_bind(i64::from(limit));

        let rows: Vec<PassageRow> = search.build_query_as().fetch_all(&mut *connection).await?;

        rows.into_iter().map(Passage::try_from).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_become_quoted_terms_with_prefixes_for_longer_words() {
        assert_eq!(
            match_expression("What lens issues? lens AI \"x\" OR"),
            Some("\"what\"* OR \"lens\"* OR \"issues\"* OR \"ai\" OR \"or\"".into())
        );
        assert_eq!(match_expression("? - !"), None);
    }

    #[test]
    fn vectors_are_little_endian_floats() {
        assert_eq!(vector_blob(&[1.0]), vec![0, 0, 128, 63]);
    }
}
