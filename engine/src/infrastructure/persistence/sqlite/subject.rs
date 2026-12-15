use async_trait::async_trait;
use sqlx::{QueryBuilder, Sqlite, SqliteConnection};

use super::{
    SqliteStore,
    lexical::{pages, stored_chunk},
    push_list,
};
use crate::domain::{
    knowledge::DocumentId,
    knowledge::{
        lexical::{ChunkId, StoredChunk},
        subject::{
            ChunkExtraction, EntityFacts, EntityMatch, Fact, RunId, SourcedFact, Statement,
            SubjectGraph, entity_key,
        },
    },
};

/// Kind of an entity that appears only as the subject of a fact.
const UNKNOWN_KIND: &str = "unknown";

/// Words of a lookup name beyond this count are ignored.
const MAX_LOOKUP_WORDS: usize = 8;

/// Selects the run of document d that its facts come from, the completed one if there is one and
/// otherwise the newest.
const CURRENT_RUN: &str = "SELECT r.id FROM extraction_runs r WHERE r.document_id = d.id
     ORDER BY r.completed_at IS NULL, r.started_at DESC, r.id DESC LIMIT 1";

/// Starts a query with a runs table that holds the run each document's facts come from.
fn with_current_runs(documents: &[DocumentId]) -> QueryBuilder<Sqlite> {
    let mut query = QueryBuilder::new(format!(
        "WITH runs (run_id) AS (SELECT ({CURRENT_RUN}) FROM documents d WHERE d.id IN "
    ));
    push_list(&mut query, documents.iter().copied());
    query.push(") ");

    query
}

fn now() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// Returns the node of the named entity in the run, creating it when needed. A known kind
/// replaces an unknown one.
async fn entity(
    connection: &mut SqliteConnection,
    run: RunId,
    name: &str,
    kind: &str,
) -> anyhow::Result<Option<i64>> {
    let key = entity_key(name);
    if key.is_empty() {
        return Ok(None);
    }

    let id = sqlx::query_scalar(
        "INSERT INTO subject_entities (run_id, key, name, kind) VALUES (?, ?, ?, ?)
         ON CONFLICT (run_id, key) DO UPDATE SET kind = CASE
             WHEN subject_entities.kind = ? THEN excluded.kind
             ELSE subject_entities.kind
         END
         RETURNING id",
    )
    .bind(run)
    .bind(key)
    .bind(name.trim())
    .bind(kind)
    .bind(UNKNOWN_KIND)
    .fetch_one(connection)
    .await?;

    Ok(Some(id))
}

async fn existing_entity(
    connection: &mut SqliteConnection,
    run: RunId,
    name: &str,
) -> anyhow::Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM subject_entities WHERE run_id = ? AND key = ?")
            .bind(run)
            .bind(entity_key(name))
            .fetch_optional(connection)
            .await?,
    )
}

async fn mention(
    connection: &mut SqliteConnection,
    entity: i64,
    chunk: ChunkId,
) -> anyhow::Result<()> {
    sqlx::query("INSERT OR IGNORE INTO subject_mentions (entity_id, chunk_id) VALUES (?, ?)")
        .bind(entity)
        .bind(chunk)
        .execute(connection)
        .await?;

    Ok(())
}

#[async_trait]
impl SubjectGraph for SqliteStore {
    async fn open_run(
        &self,
        document: DocumentId,
        model: &str,
        prompt_version: u32,
    ) -> anyhow::Result<RunId> {
        let mut tx = self.pool.begin().await?;

        let existing: Option<RunId> = sqlx::query_scalar(
            "SELECT id FROM extraction_runs
             WHERE document_id = ? AND model = ? AND prompt_version = ?
             ORDER BY started_at DESC LIMIT 1",
        )
        .bind(document)
        .bind(model)
        .bind(i64::from(prompt_version))
        .fetch_optional(&mut *tx)
        .await?;

        let run = match existing {
            Some(run) => run,
            None => {
                let run = RunId::now_v7();

                sqlx::query(
                    "INSERT INTO extraction_runs (id, document_id, model, prompt_version, started_at)
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(run)
                .bind(document)
                .bind(model)
                .bind(i64::from(prompt_version))
                .bind(now())
                .execute(&mut *tx)
                .await?;

                run
            }
        };

        tx.commit().await?;

        Ok(run)
    }

    async fn unread_chunks(&self, run: RunId) -> anyhow::Result<Vec<StoredChunk>> {
        let rows: Vec<(ChunkId, String)> = sqlx::query_as(
            "SELECT c.id, c.text FROM chunks c
             JOIN extraction_runs r ON r.document_id = c.document_id
             WHERE r.id = ? AND NOT EXISTS (
                 SELECT 1 FROM extracted_chunks x WHERE x.run_id = r.id AND x.chunk_id = c.id
             )
             ORDER BY c.ordinal",
        )
        .bind(run)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(stored_chunk).collect())
    }

    async fn record(
        &self,
        run: RunId,
        chunk: ChunkId,
        extraction: &ChunkExtraction,
    ) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;

        for found in &extraction.entities {
            if let Some(id) = entity(&mut tx, run, &found.name, &found.kind).await? {
                mention(&mut tx, id, chunk).await?;
            }
        }

        for fact in &extraction.facts {
            let Some(subject) = entity(&mut tx, run, &fact.subject, UNKNOWN_KIND).await? else {
                continue;
            };
            let object = existing_entity(&mut tx, run, &fact.object).await?;

            mention(&mut tx, subject, chunk).await?;

            if let Some(object) = object {
                mention(&mut tx, object, chunk).await?;
            }

            sqlx::query(
                "INSERT INTO subject_facts
                 (run_id, subject_id, predicate, object_id, object, chunk_id, confidence)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(run)
            .bind(subject)
            .bind(fact.predicate.trim())
            .bind(object)
            .bind(fact.object.trim())
            .bind(chunk)
            .bind(fact.confidence)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query("INSERT OR IGNORE INTO extracted_chunks (run_id, chunk_id) VALUES (?, ?)")
            .bind(run)
            .bind(chunk)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        Ok(())
    }

    async fn complete_run(&self, run: RunId) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query("UPDATE extraction_runs SET completed_at = ? WHERE id = ?")
            .bind(now())
            .bind(run)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "DELETE FROM extraction_runs WHERE id != ?1
             AND document_id = (SELECT document_id FROM extraction_runs WHERE id = ?1)",
        )
        .bind(run)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(())
    }

    async fn facts(&self, chunks: &[ChunkId]) -> anyhow::Result<Vec<Fact>> {
        let mut query = QueryBuilder::new(format!(
            "SELECT s.name, f.predicate, COALESCE(o.name, f.object), f.confidence, f.chunk_id
             FROM subject_facts f
             JOIN subject_entities s ON s.id = f.subject_id
             LEFT JOIN subject_entities o ON o.id = f.object_id
             JOIN chunks c ON c.id = f.chunk_id
             JOIN documents d ON d.id = c.document_id
             WHERE f.run_id = ({CURRENT_RUN}) AND f.chunk_id IN "
        ));
        push_list(&mut query, chunks.iter().copied());
        query.push(" ORDER BY f.confidence DESC, f.id");

        let rows: Vec<(String, String, String, f32, ChunkId)> =
            query.build_query_as().fetch_all(&self.pool).await?;

        Ok(rows
            .into_iter()
            .map(|(subject, predicate, object, confidence, chunk_id)| Fact {
                statement: Statement {
                    subject,
                    predicate,
                    object,
                    confidence,
                },
                chunk_id,
            })
            .collect())
    }

    async fn extracted(&self, documents: &[DocumentId]) -> anyhow::Result<Vec<DocumentId>> {
        self.filter_documents(
            "SELECT DISTINCT r.document_id FROM extraction_runs r
             JOIN subject_entities e ON e.run_id = r.id
             WHERE r.document_id IN ",
            documents,
        )
        .await
    }

    async fn entity_facts(
        &self,
        documents: &[DocumentId],
        name: &str,
        entity_limit: u32,
        fact_limit: u32,
    ) -> anyhow::Result<EntityFacts> {
        let key = entity_key(name);

        if key.is_empty() || documents.is_empty() {
            return Ok(EntityFacts::default());
        }

        let mut lookup = with_current_runs(documents);
        lookup.push(
            "SELECT e.id, e.name, e.kind,
             (SELECT count(*) FROM subject_mentions m WHERE m.entity_id = e.id) AS mentions
             FROM subject_entities e JOIN runs ON runs.run_id = e.run_id WHERE 1",
        );

        for word in key.split(' ').take(MAX_LOOKUP_WORDS) {
            lookup
                .push(" AND (' ' || e.key || ' ') LIKE ")
                .push_bind(format!("% {word} %"));
        }

        lookup
            .push(" ORDER BY e.key = ")
            .push_bind(key)
            .push(" DESC, length(e.key), mentions DESC, e.id LIMIT ")
            .push_bind(i64::from(entity_limit));

        let entities: Vec<(i64, String, String, i64)> =
            lookup.build_query_as().fetch_all(&self.pool).await?;

        if entities.is_empty() {
            return Ok(EntityFacts::default());
        }

        let mut query = QueryBuilder::new("WITH matched (id, rank) AS (VALUES ");
        let mut values = query.separated(", ");

        for (rank, (id, ..)) in entities.iter().enumerate() {
            values
                .push("(")
                .push_bind_unseparated(*id)
                .push_unseparated(", ")
                .push_bind_unseparated(i64::try_from(rank)?)
                .push_unseparated(")");
        }

        query
            .push(
                ") SELECT s.name, f.predicate, COALESCE(o.name, f.object), f.confidence,
                 c.document_id, coalesce(d.title, d.name), c.first_page, c.last_page
                 FROM subject_facts f
                 JOIN matched m ON m.id = f.subject_id OR m.id = f.object_id
                 JOIN subject_entities s ON s.id = f.subject_id
                 LEFT JOIN subject_entities o ON o.id = f.object_id
                 JOIN chunks c ON c.id = f.chunk_id
                 JOIN documents d ON d.id = c.document_id
                 GROUP BY f.id
                 ORDER BY min(m.rank), f.confidence DESC, f.id LIMIT ",
            )
            .push_bind(i64::from(fact_limit));

        type FactRow = (String, String, String, f32, DocumentId, String, i64, i64);
        let rows: Vec<FactRow> = query.build_query_as().fetch_all(&self.pool).await?;

        let facts = rows
            .into_iter()
            .map(
                |(
                    subject,
                    predicate,
                    object,
                    confidence,
                    document_id,
                    document_name,
                    first,
                    last,
                )| {
                    Ok(SourcedFact {
                        statement: Statement {
                            subject,
                            predicate,
                            object,
                            confidence,
                        },
                        document_id,
                        document_name,
                        pages: pages(first, last)?,
                    })
                },
            )
            .collect::<anyhow::Result<_>>()?;

        let entities = entities
            .into_iter()
            .map(|(_, name, kind, mentions)| {
                Ok(EntityMatch {
                    name,
                    kind,
                    mentions: u32::try_from(mentions)?,
                })
            })
            .collect::<anyhow::Result<_>>()?;

        Ok(EntityFacts { entities, facts })
    }
}
