use async_trait::async_trait;
use sqlx::types::Json;
use uuid::Uuid;

use super::SqliteStore;
use crate::domain::{
    chat::ChatId,
    inference::{InferenceStore, Profile, Selection, SelectionConflict},
};

#[async_trait]
impl InferenceStore for SqliteStore {
    async fn library(&self) -> anyhow::Result<Vec<Selection>> {
        let rows = sqlx::query_scalar::<_, Json<Selection>>(
            "SELECT selection FROM profiles WHERE listed=1 ORDER BY rowid",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|v| v.0).collect())
    }

    async fn choose(
        &self,
        chat: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    ) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        let changed = if let Some(chat) = chat {
            sqlx::query(
                "UPDATE chats SET profile=? WHERE id=? AND profile=?
                 AND EXISTS(SELECT 1 FROM profiles WHERE id=? AND listed=1)
                 AND NOT EXISTS(SELECT 1 FROM messages WHERE chat_id=? AND status='generating')",
            )
            .bind(revision)
            .bind(chat)
            .bind(expected)
            .bind(revision)
            .bind(chat)
            .execute(&mut *tx)
            .await?
        } else {
            sqlx::query(
                "UPDATE defaults SET profile=? WHERE profile=?
                 AND EXISTS(SELECT 1 FROM profiles WHERE id=? AND listed=1)",
            )
            .bind(revision)
            .bind(expected)
            .bind(revision)
            .execute(&mut *tx)
            .await?
        };
        if changed.rows_affected() != 1 {
            return Err(SelectionConflict.into());
        }
        tx.commit().await?;
        Ok(())
    }

    async fn hide(&self, revision: Uuid) -> anyhow::Result<()> {
        sqlx::query("UPDATE profiles SET listed=0 WHERE id=?")
            .bind(revision)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn profile(&self, id: Uuid) -> anyhow::Result<Profile> {
        let (Json(selection), credential) = sqlx::query_as::<_, (Json<Selection>, Option<Uuid>)>(
            "SELECT selection,credential FROM profiles WHERE id=?",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(Profile {
            selection,
            credential,
        })
    }

    async fn current(&self, chat: Option<ChatId>) -> anyhow::Result<Profile> {
        let id = match chat {
            Some(chat) => {
                sqlx::query_scalar("SELECT profile FROM chats WHERE id=?")
                    .bind(chat)
                    .fetch_one(&self.pool)
                    .await?
            }
            None => {
                sqlx::query_scalar("SELECT profile FROM defaults")
                    .fetch_one(&self.pool)
                    .await?
            }
        };
        self.profile(id).await
    }

    async fn add(&self, profile: &Profile, make_default: bool) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        let id = profile.selection.revision;

        sqlx::query("INSERT INTO profiles(id,selection,credential) VALUES(?,?,?)")
            .bind(id)
            .bind(Json(&profile.selection))
            .bind(profile.credential)
            .execute(&mut *tx)
            .await?;

        if make_default {
            sqlx::query(
                "INSERT INTO defaults VALUES(1,?)
                 ON CONFLICT(singleton) DO UPDATE SET profile=excluded.profile",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn replace(
        &self,
        previous: Uuid,
        profile: &Profile,
        move_chats: bool,
    ) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        let id = profile.selection.revision;

        let hidden = sqlx::query("UPDATE profiles SET listed=0 WHERE id=? AND listed=1")
            .bind(previous)
            .execute(&mut *tx)
            .await?;
        if hidden.rows_affected() != 1 {
            return Err(SelectionConflict.into());
        }

        sqlx::query("INSERT INTO profiles(id,selection,credential) VALUES(?,?,?)")
            .bind(id)
            .bind(Json(&profile.selection))
            .bind(profile.credential)
            .execute(&mut *tx)
            .await?;

        sqlx::query("UPDATE defaults SET profile=? WHERE profile=?")
            .bind(id)
            .bind(previous)
            .execute(&mut *tx)
            .await?;

        if move_chats {
            sqlx::query("UPDATE chats SET profile=? WHERE profile=?")
                .bind(id)
                .bind(previous)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(())
    }
}
