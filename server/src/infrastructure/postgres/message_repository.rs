use anyhow::{Context, anyhow, ensure};
use async_trait::async_trait;
use sqlx::{FromRow, PgConnection, PgPool, types::Json};

use crate::domain::{
    chat::{
        ChatId, Message, MessageId, MessagePart, MessageRepository, MessageStatus, QueueAction,
        ReplyOutcome, SendNow, Submission,
    },
    llm::Role,
};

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
    client_request_id: Option<uuid::Uuid>,
    id: MessageId,
    chat_id: ChatId,
    role: String,
    content: String,
    reasoning: String,
    parts: Json<Vec<MessagePart>>,
    status: String,
}

impl TryFrom<MessageRow> for Message {
    type Error = anyhow::Error;

    fn try_from(row: MessageRow) -> anyhow::Result<Self> {
        Ok(Self {
            id: row.id,
            client_request_id: row.client_request_id,
            chat_id: row.chat_id,
            role: decode_role(&row.role)?,
            content: row.content,
            reasoning: row.reasoning,
            parts: row.parts.0,
            status: decode_status(&row.status)?,
        })
    }
}

#[async_trait]
impl MessageRepository for PostgresMessageRepository {
    async fn find(&self, id: MessageId) -> anyhow::Result<Option<Message>> {
        let row = sqlx::query_as::<_, MessageRow>(
            "SELECT client_request_id, id, chat_id, role, content, reasoning, parts, status FROM messages WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .context("failed to find message")?;

        row.map(Message::try_from).transpose()
    }

    /// Lists messages in acceptance order.
    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Message>> {
        let rows = sqlx::query_as::<_, MessageRow>(
            "SELECT client_request_id, id, chat_id, role, content, reasoning, parts, status FROM messages
             WHERE chat_id = $1
             ORDER BY position",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
        .context("failed to list messages")?;

        rows.into_iter().map(Message::try_from).collect()
    }

    async fn submit(&self, prompt: &Message, candidate: MessageId) -> anyhow::Result<Submission> {
        let chat_id = prompt.chat_id;
        let mut tx = self.pool.begin().await?;
        lock_chat(&mut tx, chat_id).await?;

        if let Some(request_id) = prompt.client_request_id {
            let existing = sqlx::query_as::<_, MessageRow>(
                "SELECT client_request_id, id, chat_id, role, content, reasoning, parts, status
                 FROM messages WHERE chat_id = $1 AND client_request_id = $2",
            )
            .bind(chat_id)
            .bind(request_id)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(row) = existing {
                tx.commit().await?;
                return Ok(Submission::Duplicate(row.try_into()?));
            }
        }

        let row = sqlx::query_as::<_, MessageRow>(
            "INSERT INTO messages (id, chat_id, client_request_id, role, content, status, position)
             SELECT $1, $2, $3, 'user', $4, 'queued', COALESCE(MAX(position), 0) + 1
             FROM messages WHERE chat_id = $2
             RETURNING client_request_id, id, chat_id, role, content, reasoning, parts, status",
        )
        .bind(prompt.id)
        .bind(chat_id)
        .bind(prompt.client_request_id)
        .bind(&prompt.content)
        .fetch_one(&mut *tx)
        .await?;

        let result = if active_reply(&mut tx, chat_id).await?.is_some() {
            Submission::Queued(row.try_into()?)
        } else {
            Submission::Started(
                start_waiting(&mut tx, chat_id, candidate)
                    .await?
                    .context("missing prompt")?,
            )
        };

        tx.commit().await?;
        Ok(result)
    }

    async fn send_now(
        &self,
        chat_id: ChatId,
        queued_id: MessageId,
        expected: Option<MessageId>,
        candidate: MessageId,
    ) -> anyhow::Result<SendNow> {
        let mut tx = self.pool.begin().await?;
        lock_chat(&mut tx, chat_id).await?;

        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE chat_id = $1 AND id = $2 AND status = 'queued')"
        )
        .bind(chat_id)
        .bind(queued_id)
        .fetch_one(&mut *tx)
        .await?;

        let decision = if !waiting || active_reply(&mut tx, chat_id).await? != expected {
            SendNow::Stale
        } else if let Some(id) = expected {
            SendNow::Interrupt(id)
        } else {
            SendNow::Started(
                start_waiting(&mut tx, chat_id, candidate)
                    .await?
                    .context("missing queue")?,
            )
        };

        tx.commit().await?;
        Ok(decision)
    }

    async fn finish_and_advance(
        &self,
        chat_id: ChatId,
        id: MessageId,
        parts: &[MessagePart],
        outcome: ReplyOutcome,
        candidate: MessageId,
    ) -> anyhow::Result<Option<Message>> {
        let mut tx = self.pool.begin().await?;
        lock_chat(&mut tx, chat_id).await?;

        let status = match outcome {
            ReplyOutcome::Interrupted(_) => "interrupted",
            ReplyOutcome::Completed => "completed",
            ReplyOutcome::Failed => "failed",
        };

        let mut content = String::new();
        let mut reasoning = String::new();
        for part in parts {
            match part {
                MessagePart::Text { text } => {
                    content.push_str(text);
                }
                MessagePart::Reasoning { text } => {
                    reasoning.push_str(text);
                }
                MessagePart::Tool(_) => {}
            }
        }

        let result = sqlx::query(
            "UPDATE messages SET content = $2, reasoning = $3, parts = $4, status = $5
             WHERE id = $1 AND status = 'generating' AND chat_id = $6",
        )
        .bind(id)
        .bind(content)
        .bind(reasoning)
        .bind(Json(parts))
        .bind(status)
        .bind(chat_id)
        .execute(&mut *tx)
        .await
        .context("failed to finish message")?;

        ensure!(
            result.rows_affected() == 1,
            "message {id} is not generating"
        );

        let next = match outcome {
            ReplyOutcome::Completed | ReplyOutcome::Interrupted(QueueAction::Advance) => {
                start_waiting(&mut tx, chat_id, candidate).await?
            }
            ReplyOutcome::Interrupted(QueueAction::Pause) | ReplyOutcome::Failed => None,
        };

        tx.commit().await?;
        Ok(next)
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

async fn lock_chat(db: &mut PgConnection, chat_id: ChatId) -> anyhow::Result<()> {
    sqlx::query("SELECT id FROM chats WHERE id = $1 FOR UPDATE")
        .bind(chat_id)
        .fetch_one(db)
        .await?;
    Ok(())
}

async fn active_reply(db: &mut PgConnection, chat_id: ChatId) -> anyhow::Result<Option<MessageId>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM messages WHERE chat_id = $1 AND status = 'generating'")
            .bind(chat_id)
            .fetch_optional(db)
            .await?,
    )
}

async fn start_waiting(
    db: &mut PgConnection,
    chat_id: ChatId,
    candidate: MessageId,
) -> anyhow::Result<Option<Message>> {
    let claimed = sqlx::query(
        "UPDATE messages SET status = 'completed' WHERE chat_id = $1 AND status = 'queued'",
    )
    .bind(chat_id)
    .execute(&mut *db)
    .await?;

    if claimed.rows_affected() == 0 {
        return Ok(None);
    }

    let row = sqlx::query_as::<_, MessageRow>(
        "INSERT INTO messages (id, chat_id, role, content, status, position)
         SELECT $1, $2, 'assistant', '', 'generating', COALESCE(MAX(position), 0) + 1
         FROM messages WHERE chat_id = $2
         RETURNING client_request_id, id, chat_id, role, content, reasoning, parts, status",
    )
    .bind(candidate)
    .bind(chat_id)
    .fetch_one(db)
    .await?;

    Ok(Some(row.try_into()?))
}

fn decode_role(role: &str) -> anyhow::Result<Role> {
    match role {
        "user" => Ok(Role::User),
        "assistant" => Ok(Role::Assistant),
        other => Err(anyhow!("unknown message role: {other}")),
    }
}

fn decode_status(status: &str) -> anyhow::Result<MessageStatus> {
    match status {
        "queued" => Ok(MessageStatus::Queued),
        "interrupted" => Ok(MessageStatus::Interrupted),
        "generating" => Ok(MessageStatus::Generating),
        "completed" => Ok(MessageStatus::Completed),
        "failed" => Ok(MessageStatus::Failed),
        other => Err(anyhow!("unknown message status: {other}")),
    }
}
