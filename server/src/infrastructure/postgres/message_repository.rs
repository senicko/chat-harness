use anyhow::{Context, anyhow, ensure};
use async_trait::async_trait;
use sqlx::{FromRow, PgExecutor, PgPool};

use crate::domain::{
    chat::{ChatId, InsertExchangeError, Message, MessageId, MessageRepository, MessageStatus},
    llm::Role,
};

const ONE_GENERATING_PER_CHAT_CONSTRAINT: &str = "messages_one_generating_per_chat_idx";

pub struct PostgresMessageRepository {
    pool: PgPool,
}

impl PostgresMessageRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct MessageRow {
    id: MessageId,
    chat_id: ChatId,
    role: String,
    content: String,
    reasoning: String,
    status: String,
}

impl TryFrom<MessageRow> for Message {
    type Error = anyhow::Error;

    fn try_from(row: MessageRow) -> anyhow::Result<Self> {
        Ok(Self {
            id: row.id,
            chat_id: row.chat_id,
            role: decode_role(&row.role)?,
            content: row.content,
            reasoning: row.reasoning,
            status: decode_status(&row.status)?,
        })
    }
}

#[async_trait]
impl MessageRepository for PostgresMessageRepository {
    async fn find(&self, id: MessageId) -> anyhow::Result<Option<Message>> {
        let row = sqlx::query_as::<_, MessageRow>(
            "SELECT id, chat_id, role, content, reasoning, status FROM messages WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .context("failed to find message")?;

        row.map(Message::try_from).transpose()
    }

    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Message>> {
        // Version 7 ids sort by creation time.
        let rows = sqlx::query_as::<_, MessageRow>(
            "SELECT id, chat_id, role, content, reasoning, status FROM messages
             WHERE chat_id = $1
             ORDER BY id",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
        .context("failed to list messages")?;

        rows.into_iter().map(Message::try_from).collect()
    }

    async fn insert_exchange(
        &self,
        prompt: &Message,
        reply: &Message,
    ) -> Result<(), InsertExchangeError> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .context("failed to begin transaction")?;

        for message in [prompt, reply] {
            insert(&mut *transaction, message).await?;
        }

        transaction
            .commit()
            .await
            .context("failed to commit exchange")?;

        Ok(())
    }

    async fn complete(&self, id: MessageId, content: &str, reasoning: &str) -> anyhow::Result<()> {
        let result = sqlx::query(
            "UPDATE messages SET content = $2, reasoning = $3, status = 'completed'
             WHERE id = $1 AND status = 'generating'",
        )
        .bind(id)
        .bind(content)
        .bind(reasoning)
        .execute(&self.pool)
        .await
        .context("failed to complete message")?;

        ensure!(
            result.rows_affected() == 1,
            "message {id} is not generating"
        );

        Ok(())
    }

    async fn fail(&self, id: MessageId) -> anyhow::Result<()> {
        let result = sqlx::query(
            "UPDATE messages SET status = 'failed' WHERE id = $1 AND status = 'generating'",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .context("failed to fail message")?;

        ensure!(
            result.rows_affected() == 1,
            "message {id} is not generating"
        );

        Ok(())
    }

    async fn fail_all_generating(&self) -> anyhow::Result<Vec<MessageId>> {
        sqlx::query_scalar(
            "UPDATE messages SET status = 'failed' WHERE status = 'generating' RETURNING id",
        )
        .fetch_all(&self.pool)
        .await
        .context("failed to fail generating messages")
    }
}

async fn insert(
    executor: impl PgExecutor<'_>,
    message: &Message,
) -> Result<(), InsertExchangeError> {
    let result = sqlx::query(
        "INSERT INTO messages (id, chat_id, role, content, reasoning, status)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(message.id)
    .bind(message.chat_id)
    .bind(encode_role(message.role))
    .bind(&message.content)
    .bind(&message.reasoning)
    .bind(encode_status(message.status))
    .execute(executor)
    .await;

    match result {
        Ok(_) => Ok(()),
        Err(sqlx::Error::Database(error))
            if error.constraint() == Some(ONE_GENERATING_PER_CHAT_CONSTRAINT) =>
        {
            Err(InsertExchangeError::ReplyInProgress)
        }
        Err(error) => Err(anyhow::Error::new(error)
            .context("failed to insert message")
            .into()),
    }
}

fn encode_role(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

fn decode_role(role: &str) -> anyhow::Result<Role> {
    match role {
        "user" => Ok(Role::User),
        "assistant" => Ok(Role::Assistant),
        other => Err(anyhow!("unknown message role: {other}")),
    }
}

fn encode_status(status: MessageStatus) -> &'static str {
    match status {
        MessageStatus::Generating => "generating",
        MessageStatus::Completed => "completed",
        MessageStatus::Failed => "failed",
    }
}

fn decode_status(status: &str) -> anyhow::Result<MessageStatus> {
    match status {
        "generating" => Ok(MessageStatus::Generating),
        "completed" => Ok(MessageStatus::Completed),
        "failed" => Ok(MessageStatus::Failed),
        other => Err(anyhow!("unknown message status: {other}")),
    }
}
