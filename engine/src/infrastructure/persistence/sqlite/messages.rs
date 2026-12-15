use anyhow::{Context, ensure};
use async_trait::async_trait;
use sqlx::{SqliteConnection, types::Json};
use uuid::Uuid;

use super::{
    SqliteStore,
    message_row::{MessageRow, final_fields},
};
use crate::domain::{
    chat::{
        ChatId, Message, MessageId, MessagePart, MessageRepository, QueueAction, ReplyOutcome,
        SendNow, Submission,
    },
    inference::SelectionConflict,
};

#[async_trait]
impl MessageRepository for SqliteStore {
    async fn find(&self, id: MessageId) -> anyhow::Result<Option<Message>> {
        let row = sqlx::query_as::<_, MessageRow>("SELECT * FROM messages WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .context("failed to find message")?;

        row.map(Message::try_from).transpose()
    }

    /// Lists messages in acceptance order.
    async fn list(&self, chat_id: ChatId) -> anyhow::Result<Vec<Message>> {
        let rows = sqlx::query_as::<_, MessageRow>(
            "SELECT * FROM messages
             WHERE chat_id = ?
             ORDER BY position",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
        .context("failed to list messages")?;

        rows.into_iter().map(Message::try_from).collect()
    }

    async fn submit(
        &self,
        prompt: &Message,
        candidate: MessageId,
        revision: Uuid,
    ) -> anyhow::Result<Submission> {
        let chat_id = prompt.chat_id;
        let mut tx = self.pool.begin().await?;

        if let Some(request_id) = prompt.client_request_id {
            let existing = sqlx::query_as::<_, MessageRow>(
                "SELECT *
                 FROM messages WHERE chat_id = ? AND client_request_id = ?",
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

        check_revision(&mut tx, chat_id, revision).await?;
        let row = sqlx::query_as::<_, MessageRow>(
            "INSERT INTO messages (id, chat_id, client_request_id, role, content, status)
             VALUES (?, ?, ?, 'user', ?, 'queued') RETURNING *",
        )
        .bind(prompt.id)
        .bind(chat_id)
        .bind(prompt.client_request_id)
        .bind(prompt.content.as_str())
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
        revision: Uuid,
    ) -> anyhow::Result<SendNow> {
        let mut tx = self.pool.begin().await?;

        check_revision(&mut tx, chat_id, revision).await?;
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE chat_id = ? AND id = ? AND status = 'queued')"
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

        let (status, content, reasoning) = final_fields(parts, outcome);
        let result = sqlx::query(
            "UPDATE messages SET content = ?, reasoning = ?, parts = ?, status = ?
             WHERE id = ? AND status = 'generating' AND chat_id = ?",
        )
        .bind(content)
        .bind(reasoning)
        .bind(Json(parts))
        .bind(status)
        .bind(id)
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

async fn check_revision(
    db: &mut SqliteConnection,
    chat_id: ChatId,
    revision: Uuid,
) -> anyhow::Result<()> {
    let current: Uuid = sqlx::query_scalar("SELECT profile FROM chats WHERE id = ?")
        .bind(chat_id)
        .fetch_one(db)
        .await?;

    ensure!(revision == current, SelectionConflict);
    Ok(())
}

async fn active_reply(
    db: &mut SqliteConnection,
    chat_id: ChatId,
) -> anyhow::Result<Option<MessageId>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM messages WHERE chat_id = ? AND status = 'generating'")
            .bind(chat_id)
            .fetch_optional(db)
            .await?,
    )
}

async fn start_waiting(
    db: &mut SqliteConnection,
    chat_id: ChatId,
    candidate: MessageId,
) -> anyhow::Result<Option<Message>> {
    let claimed = sqlx::query(
        "UPDATE messages SET status = 'completed' WHERE chat_id = ? AND status = 'queued'",
    )
    .bind(chat_id)
    .execute(&mut *db)
    .await?;

    if claimed.rows_affected() == 0 {
        return Ok(None);
    }

    let row = sqlx::query_as::<_, MessageRow>(
        "INSERT INTO messages (id, chat_id, role, content, status)
         VALUES (?, ?, 'assistant', '', 'generating') RETURNING *",
    )
    .bind(candidate)
    .bind(chat_id)
    .fetch_one(db)
    .await?;

    Ok(Some(row.try_into()?))
}
