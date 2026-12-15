use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use anyhow::Context;
use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder, SqliteConnection};

use super::{SqliteStore, push_list};
use crate::domain::{
    chat::ChatId,
    knowledge::{
        Attachment, AttachmentId, Document, DocumentId, DocumentRepository, ReadingPosition,
    },
};

#[derive(FromRow)]
struct AttachmentRow {
    id: AttachmentId,
    document_id: DocumentId,
    sha256: String,
    size: i64,
    path: String,
    name: String,
    title: Option<String>,
}

#[derive(FromRow)]
struct ReadingPositionRow {
    document_id: DocumentId,
    page: i64,
    page_offset: f64,
}

macro_rules! select_attachments {
    ($filter:literal) => {
        concat!(
            "SELECT a.id, d.id AS document_id, d.sha256, d.size, d.path, d.name, d.title
             FROM chat_attachments a JOIN documents d ON d.id = a.document_id ",
            $filter
        )
    };
}

fn attachment(chat_id: ChatId, row: AttachmentRow) -> anyhow::Result<Attachment> {
    Ok(Attachment {
        id: row.id,
        chat_id,
        document: Document {
            id: row.document_id,
            sha256: row.sha256,
            size: u64::try_from(row.size)?,
            path: PathBuf::from(row.path),
            name: row.name,
            title: row.title,
        },
    })
}

fn path_text(path: &Path) -> anyhow::Result<&str> {
    path.to_str().context("document path is not valid UTF-8")
}

async fn find(
    connection: &mut SqliteConnection,
    chat_id: ChatId,
    id: AttachmentId,
) -> anyhow::Result<Option<Attachment>> {
    let row =
        sqlx::query_as::<_, AttachmentRow>(select_attachments!("WHERE a.chat_id = ? AND a.id = ?"))
            .bind(chat_id)
            .bind(id)
            .fetch_optional(connection)
            .await?;

    row.map(|row| attachment(chat_id, row)).transpose()
}

/// Stores the document by content and returns the id of the stored row.
async fn upsert(
    connection: &mut SqliteConnection,
    document: &Document,
) -> anyhow::Result<DocumentId> {
    let id = sqlx::query_scalar(
        "INSERT INTO documents (id, sha256, size, path, name, title)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (sha256) DO UPDATE SET path = excluded.path, name = excluded.name,
             title = excluded.title
         RETURNING id",
    )
    .bind(document.id)
    .bind(&document.sha256)
    .bind(i64::try_from(document.size)?)
    .bind(path_text(&document.path)?)
    .bind(&document.name)
    .bind(&document.title)
    .fetch_one(connection)
    .await?;

    Ok(id)
}

/// Removes the listed documents that no chat has attached.
pub(super) async fn remove_unused(
    connection: &mut SqliteConnection,
    documents: &[DocumentId],
) -> anyhow::Result<()> {
    if documents.is_empty() {
        return Ok(());
    }

    let mut query = QueryBuilder::new(
        "DELETE FROM documents
         WHERE NOT EXISTS (SELECT 1 FROM chat_attachments WHERE document_id = documents.id)
         AND id IN ",
    );
    push_list(&mut query, documents.iter().copied());

    query.build().execute(connection).await?;

    Ok(())
}

async fn linked_document(
    connection: &mut SqliteConnection,
    chat_id: ChatId,
    id: AttachmentId,
) -> anyhow::Result<Option<DocumentId>> {
    Ok(
        sqlx::query_scalar("SELECT document_id FROM chat_attachments WHERE chat_id = ? AND id = ?")
            .bind(chat_id)
            .bind(id)
            .fetch_optional(connection)
            .await?,
    )
}

#[async_trait]
impl DocumentRepository for SqliteStore {
    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Attachment>> {
        let rows = sqlx::query_as::<_, AttachmentRow>(select_attachments!(
            "WHERE a.chat_id = ? ORDER BY a.id"
        ))
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
        .context("failed to list attachments")?;

        rows.into_iter()
            .map(|row| attachment(chat_id, row))
            .collect()
    }

    async fn find(&self, chat_id: ChatId, id: AttachmentId) -> anyhow::Result<Option<Attachment>> {
        let mut connection = self.pool.acquire().await?;

        find(&mut connection, chat_id, id).await
    }

    async fn attach(
        &self,
        chat_id: ChatId,
        candidate: AttachmentId,
        document: &Document,
    ) -> anyhow::Result<Attachment> {
        let mut tx = self.pool.begin().await?;

        let document_id = upsert(&mut tx, document).await?;

        sqlx::query(
            "INSERT INTO chat_attachments (id, chat_id, document_id) VALUES (?, ?, ?)
             ON CONFLICT (chat_id, document_id) DO NOTHING",
        )
        .bind(candidate)
        .bind(chat_id)
        .bind(document_id)
        .execute(&mut *tx)
        .await?;

        let row = sqlx::query_as::<_, AttachmentRow>(select_attachments!(
            "WHERE a.chat_id = ? AND a.document_id = ?"
        ))
        .bind(chat_id)
        .bind(document_id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;

        attachment(chat_id, row)
    }

    async fn relocate(&self, id: DocumentId, path: &Path, name: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE documents SET path = ?, name = ? WHERE id = ?")
            .bind(path_text(path)?)
            .bind(name)
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn repoint(
        &self,
        chat_id: ChatId,
        id: AttachmentId,
        document: &Document,
    ) -> anyhow::Result<Option<Attachment>> {
        let mut tx = self.pool.begin().await?;

        let Some(previous) = linked_document(&mut tx, chat_id, id).await? else {
            return Ok(None);
        };

        let document_id = upsert(&mut tx, document).await?;

        let existing: Option<AttachmentId> = sqlx::query_scalar(
            "SELECT id FROM chat_attachments WHERE chat_id = ? AND document_id = ?",
        )
        .bind(chat_id)
        .bind(document_id)
        .fetch_optional(&mut *tx)
        .await?;

        let kept = match existing {
            Some(existing) => {
                if existing != id {
                    sqlx::query("DELETE FROM chat_attachments WHERE id = ?")
                        .bind(id)
                        .execute(&mut *tx)
                        .await?;
                }

                existing
            }
            None => {
                sqlx::query("UPDATE chat_attachments SET document_id = ? WHERE id = ?")
                    .bind(document_id)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;

                id
            }
        };

        if previous != document_id {
            remove_unused(&mut tx, &[previous]).await?;
        }

        let attachment = find(&mut tx, chat_id, kept).await?;

        tx.commit().await?;

        Ok(attachment)
    }

    async fn detach(&self, chat_id: ChatId, id: AttachmentId) -> anyhow::Result<bool> {
        let mut tx = self.pool.begin().await?;

        let Some(document_id) = linked_document(&mut tx, chat_id, id).await? else {
            return Ok(false);
        };

        sqlx::query("DELETE FROM chat_attachments WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        remove_unused(&mut tx, &[document_id]).await?;

        tx.commit().await?;

        Ok(true)
    }

    async fn reading_positions(
        &self,
        ids: &[DocumentId],
    ) -> anyhow::Result<Vec<Option<ReadingPosition>>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut query = QueryBuilder::new(
            "SELECT document_id, page, page_offset FROM reading_positions WHERE document_id IN ",
        );
        push_list(&mut query, ids.iter().copied());

        let rows: Vec<ReadingPositionRow> = query
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .context("failed to read reading positions")?;
        let mut found = HashMap::new();

        for row in rows {
            let position = ReadingPosition::new(u32::try_from(row.page)?, row.page_offset)
                .context("stored reading position is out of range")?;

            found.insert(row.document_id, position);
        }

        Ok(ids.iter().map(|id| found.get(id).copied()).collect())
    }

    async fn save_reading_position(
        &self,
        id: DocumentId,
        position: ReadingPosition,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO reading_positions (document_id, page, page_offset) VALUES (?, ?, ?)
             ON CONFLICT (document_id) DO UPDATE SET page = excluded.page,
                 page_offset = excluded.page_offset",
        )
        .bind(id)
        .bind(i64::from(position.page))
        .bind(position.offset)
        .execute(&self.pool)
        .await
        .context("failed to save the reading position")?;

        Ok(())
    }
}
