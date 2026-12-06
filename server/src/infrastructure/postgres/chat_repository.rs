use anyhow::Context;
use async_trait::async_trait;
use sqlx::{FromRow, PgPool};

use crate::domain::chat::{Chat, ChatId, ChatRepository, ChatSummary};

pub struct PostgresChatRepository {
    pool: PgPool,
}

impl PostgresChatRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct ChatRow {
    id: ChatId,
    title: String,
}

impl From<ChatRow> for Chat {
    fn from(row: ChatRow) -> Self {
        Self {
            id: row.id,
            title: row.title,
        }
    }
}

#[derive(FromRow)]
struct ChatSummaryRow {
    id: ChatId,
    title: String,
    generating: bool,
}

impl From<ChatSummaryRow> for ChatSummary {
    fn from(row: ChatSummaryRow) -> Self {
        Self {
            chat: Chat {
                id: row.id,
                title: row.title,
            },
            generating: row.generating,
        }
    }
}

#[async_trait]
impl ChatRepository for PostgresChatRepository {
    async fn create(&self, chat: &Chat) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO chats (id, title) VALUES ($1, $2)")
            .bind(chat.id)
            .bind(&chat.title)
            .execute(&self.pool)
            .await
            .context("failed to create chat")?;

        Ok(())
    }

    async fn find(&self, id: ChatId) -> anyhow::Result<Option<Chat>> {
        let row = sqlx::query_as::<_, ChatRow>("SELECT id, title FROM chats WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .context("failed to find chat")?;

        Ok(row.map(Chat::from))
    }

    async fn list(&self) -> anyhow::Result<Vec<ChatSummary>> {
        // Version 7 ids sort by creation time.
        let rows = sqlx::query_as::<_, ChatSummaryRow>(
            "SELECT id, title, EXISTS (
                 SELECT 1 FROM messages
                 WHERE messages.chat_id = chats.id AND messages.status = 'generating'
             ) AS generating
             FROM chats
             ORDER BY id DESC",
        )
        .fetch_all(&self.pool)
        .await
        .context("failed to list chats")?;

        Ok(rows.into_iter().map(ChatSummary::from).collect())
    }
}
