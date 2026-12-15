use std::collections::HashMap;

use anyhow::bail;
use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder};

use super::{SqliteStore, push_list};
use crate::domain::{
    knowledge::DocumentId,
    knowledge::indexing::{DocumentIndex, DocumentIndexes, IndexState},
};

#[derive(FromRow)]
struct IndexRow {
    id: DocumentId,
    state: Option<String>,
    done: i64,
    total: i64,
    message: Option<String>,
    searchable: bool,
}

impl TryFrom<IndexRow> for DocumentIndex {
    type Error = anyhow::Error;

    fn try_from(row: IndexRow) -> anyhow::Result<Self> {
        let done = u64::try_from(row.done)?;
        let total = u64::try_from(row.total)?;

        let state = match row.state.as_deref() {
            None => IndexState::NotIndexed,
            Some("queued") => IndexState::Queued,
            Some("downloading") => IndexState::Downloading {
                received: done,
                total,
            },
            Some("reading") => IndexState::Reading,
            Some("embedding") => IndexState::Embedding { done, total },
            Some("extracting") => IndexState::Extracting { done, total },
            Some("ready") => IndexState::Ready,
            Some("failed") => IndexState::Failed {
                message: row.message.unwrap_or_default(),
            },
            Some(name) => bail!("unknown index state: {name}"),
        };

        Ok(Self {
            state,
            searchable: row.searchable,
        })
    }
}

/// Splits a state into its stored name, counters and message.
fn columns(state: &IndexState) -> anyhow::Result<(&'static str, u64, u64, Option<&str>)> {
    Ok(match state {
        IndexState::NotIndexed => bail!("an index cannot be reset to not indexed"),
        IndexState::Queued => ("queued", 0, 0, None),
        IndexState::Downloading { received, total } => ("downloading", *received, *total, None),
        IndexState::Reading => ("reading", 0, 0, None),
        IndexState::Embedding { done, total } => ("embedding", *done, *total, None),
        IndexState::Extracting { done, total } => ("extracting", *done, *total, None),
        IndexState::Ready => ("ready", 0, 0, None),
        IndexState::Failed { message } => ("failed", 0, 0, Some(message.as_str())),
    })
}

#[async_trait]
impl DocumentIndexes for SqliteStore {
    async fn indexes(&self, documents: &[DocumentId]) -> anyhow::Result<Vec<DocumentIndex>> {
        let mut query = QueryBuilder::new(
            "SELECT d.id, i.state, COALESCE(i.done, 0) AS done, COALESCE(i.total, 0) AS total,
                 i.message, EXISTS (SELECT 1 FROM chunks c WHERE c.document_id = d.id) AS searchable
             FROM documents d LEFT JOIN document_indexes i ON i.document_id = d.id
             WHERE d.id IN ",
        );
        push_list(&mut query, documents.iter().copied());

        let rows: Vec<IndexRow> = query.build_query_as().fetch_all(&self.pool).await?;
        let mut found = HashMap::new();

        for row in rows {
            found.insert(row.id, DocumentIndex::try_from(row)?);
        }

        Ok(documents
            .iter()
            .map(|id| {
                found.remove(id).unwrap_or(DocumentIndex {
                    state: IndexState::NotIndexed,
                    searchable: false,
                })
            })
            .collect())
    }

    async fn set_state(&self, document: DocumentId, state: &IndexState) -> anyhow::Result<()> {
        let (name, done, total, message) = columns(state)?;

        sqlx::query(
            "INSERT INTO document_indexes (document_id, state, done, total, message)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (document_id) DO UPDATE SET
                 state = excluded.state, done = excluded.done,
                 total = excluded.total, message = excluded.message",
        )
        .bind(document)
        .bind(name)
        .bind(i64::try_from(done)?)
        .bind(i64::try_from(total)?)
        .bind(message)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn fail_active(&self, message: &str) -> anyhow::Result<u64> {
        let result = sqlx::query(
            "UPDATE document_indexes SET state = 'failed', done = 0, total = 0, message = ?
             WHERE state NOT IN ('ready', 'failed')",
        )
        .bind(message)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn row(state: &str, done: u64, total: u64, message: Option<&str>) -> IndexRow {
        IndexRow {
            id: Uuid::nil(),
            state: Some(state.into()),
            done: i64::try_from(done).unwrap(),
            total: i64::try_from(total).unwrap(),
            message: message.map(str::to_owned),
            searchable: false,
        }
    }

    #[test]
    fn states_round_trip_and_unknown_names_fail() {
        let states = [
            IndexState::Queued,
            IndexState::Downloading {
                received: 3,
                total: 9,
            },
            IndexState::Reading,
            IndexState::Embedding { done: 1, total: 2 },
            IndexState::Extracting { done: 4, total: 5 },
            IndexState::Ready,
            IndexState::Failed {
                message: "broken".into(),
            },
        ];

        for state in states {
            let (name, done, total, message) = columns(&state).unwrap();
            let index = DocumentIndex::try_from(row(name, done, total, message)).unwrap();

            assert_eq!(index.state, state);
        }

        assert!(DocumentIndex::try_from(row("paused", 0, 0, None)).is_err());
    }
}
