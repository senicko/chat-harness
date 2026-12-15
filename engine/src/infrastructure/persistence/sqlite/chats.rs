use async_trait::async_trait;
use uuid::Uuid;

use super::SqliteStore;
use crate::domain::{
    chat::{Chat, ChatId, ChatRepository, ChatSummary},
    inference::SelectionConflict,
};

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
        if created.rows_affected() != 1 {
            return Err(SelectionConflict.into());
        }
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
        let rows = sqlx::query_as::<_, (Uuid, String, bool)>(
            "SELECT id, title, EXISTS(
                SELECT 1 FROM messages
                WHERE chat_id = chats.id AND status = 'generating'
             ) FROM chats ORDER BY id DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, title, generating)| ChatSummary {
                chat: Chat { id, title },
                generating,
            })
            .collect())
    }
}
