use anyhow::ensure;
use async_trait::async_trait;
use sqlx::FromRow;
use uuid::Uuid;

use super::{SqliteStore, documents::remove_unused, message_row::status_name};
use crate::domain::{
    chat::{ArchivedChat, Chat, ChatDeletion, ChatId, ChatRepository, ChatSummary, MessageStatus},
    inference::SelectionConflict,
    knowledge::DocumentId,
};

#[derive(FromRow)]
struct SummaryRow {
    id: ChatId,
    title: String,
    generating: bool,
}

#[derive(FromRow)]
struct ArchivedRow {
    id: ChatId,
    title: String,
    archived_at: i64,
}

#[async_trait]
impl ChatRepository for SqliteStore {
    async fn create(&self, chat: &Chat, revision: Uuid) -> anyhow::Result<()> {
        let created = sqlx::query(
            "INSERT INTO chats (id, title, profile)
             SELECT ?, ?, id FROM profiles WHERE id = ? AND listed = 1",
        )
        .bind(chat.id)
        .bind(&chat.title)
        .bind(revision)
        .execute(&self.pool)
        .await?;

        ensure!(created.rows_affected() == 1, SelectionConflict);

        Ok(())
    }

    async fn find_chat(&self, id: ChatId) -> anyhow::Result<Option<Chat>> {
        let title = sqlx::query_scalar("SELECT title FROM chats WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(title.map(|title| Chat { id, title }))
    }

    async fn list_chats(&self) -> anyhow::Result<Vec<ChatSummary>> {
        let rows = sqlx::query_as::<_, SummaryRow>(
            "SELECT id, title, EXISTS(
                SELECT 1 FROM messages WHERE chat_id = chats.id AND status = ?
             ) AS generating
             FROM chats WHERE archived_at IS NULL ORDER BY id DESC",
        )
        .bind(status_name(MessageStatus::Generating))
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| ChatSummary {
                chat: Chat {
                    id: row.id,
                    title: row.title,
                },
                generating: row.generating,
            })
            .collect())
    }

    async fn list_archived(&self) -> anyhow::Result<Vec<ArchivedChat>> {
        let rows = sqlx::query_as::<_, ArchivedRow>(
            "SELECT id, title, archived_at FROM chats
             WHERE archived_at IS NOT NULL
             ORDER BY archived_at DESC, id DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| ArchivedChat {
                chat: Chat {
                    id: row.id,
                    title: row.title,
                },
                archived_at: row.archived_at,
            })
            .collect())
    }

    async fn set_archived(&self, id: ChatId, archived: bool) -> anyhow::Result<bool> {
        let updated = sqlx::query(
            "UPDATE chats SET archived_at = CASE
                WHEN ? THEN COALESCE(archived_at, CAST(strftime('%s', 'now') AS INTEGER))
             END
             WHERE id = ?",
        )
        .bind(archived)
        .bind(id)
        .execute(&self.pool)
        .await?;

        Ok(updated.rows_affected() == 1)
    }

    async fn delete(&self, id: ChatId) -> anyhow::Result<ChatDeletion> {
        let mut transaction = self.pool.begin().await?;

        let generating: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE chat_id = ? AND status = ?)",
        )
        .bind(id)
        .bind(status_name(MessageStatus::Generating))
        .fetch_one(&mut *transaction)
        .await?;

        if generating {
            return Ok(ChatDeletion::Busy);
        }

        let documents: Vec<DocumentId> =
            sqlx::query_scalar("SELECT document_id FROM chat_attachments WHERE chat_id = ?")
                .bind(id)
                .fetch_all(&mut *transaction)
                .await?;

        sqlx::query("DELETE FROM messages WHERE chat_id = ?")
            .bind(id)
            .execute(&mut *transaction)
            .await?;

        let deleted = sqlx::query("DELETE FROM chats WHERE id = ?")
            .bind(id)
            .execute(&mut *transaction)
            .await?;

        if deleted.rows_affected() != 1 {
            return Ok(ChatDeletion::NotFound);
        }

        remove_unused(&mut transaction, &documents).await?;

        transaction.commit().await?;

        Ok(ChatDeletion::Deleted)
    }
}
