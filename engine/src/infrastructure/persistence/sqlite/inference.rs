use anyhow::ensure;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqliteConnection, types::Json};
use uuid::Uuid;

use super::{SqliteStore, message_row::status_name};
use crate::domain::{
    chat::{ChatId, MessageStatus},
    inference::{
        ContextSize, InferenceStore, LibraryEntry, Profile, Provider, Selection, SelectionConflict,
        llm::Thinking,
    },
};

/// The stored form of a model selection.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredSelection {
    revision: Uuid,
    provider: StoredProvider,
    endpoint: String,
    model: String,
    has_key: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum StoredProvider {
    Custom,
    Local,
}

impl From<&Selection> for StoredSelection {
    fn from(selection: &Selection) -> Self {
        Self {
            revision: selection.revision,
            provider: match selection.provider {
                Provider::Custom => StoredProvider::Custom,
                Provider::Local => StoredProvider::Local,
            },
            endpoint: selection.endpoint.clone(),
            model: selection.model.clone(),
            has_key: selection.has_key,
        }
    }
}

impl From<StoredSelection> for Selection {
    fn from(stored: StoredSelection) -> Self {
        Self {
            revision: stored.revision,
            provider: match stored.provider {
                StoredProvider::Custom => Provider::Custom,
                StoredProvider::Local => Provider::Local,
            },
            endpoint: stored.endpoint,
            model: stored.model,
            has_key: stored.has_key,
        }
    }
}

#[derive(FromRow)]
struct ProfileRow {
    selection: Json<StoredSelection>,
    credential: Option<Uuid>,
}

impl From<ProfileRow> for Profile {
    fn from(row: ProfileRow) -> Self {
        Self {
            selection: row.selection.0.into(),
            credential: row.credential,
        }
    }
}

/// Saves a new profile.
async fn insert_profile(db: &mut SqliteConnection, profile: &Profile) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO profiles(id,selection,credential) VALUES(?,?,?)")
        .bind(profile.selection.revision)
        .bind(Json(StoredSelection::from(&profile.selection)))
        .bind(profile.credential)
        .execute(db)
        .await?;

    Ok(())
}

#[async_trait]
impl InferenceStore for SqliteStore {
    async fn library(&self) -> anyhow::Result<Vec<LibraryEntry>> {
        let rows = sqlx::query_as::<_, (Json<StoredSelection>, bool)>(
            "SELECT selection, listed FROM profiles
             WHERE listed=1 OR json_extract(selection, '$.provider')='local'
             ORDER BY listed DESC, rowid",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|(Json(selection), listed)| LibraryEntry {
                selection: selection.into(),
                listed,
            })
            .collect())
    }

    async fn choose(
        &self,
        chat: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    ) -> anyhow::Result<()> {
        let changed = if let Some(chat) = chat {
            sqlx::query(
                "UPDATE chats SET profile=? WHERE id=? AND profile=?
                 AND EXISTS(SELECT 1 FROM profiles WHERE id=? AND listed=1)
                 AND NOT EXISTS(SELECT 1 FROM messages WHERE chat_id=? AND status=?)",
            )
            .bind(revision)
            .bind(chat)
            .bind(expected)
            .bind(revision)
            .bind(chat)
            .bind(status_name(MessageStatus::Generating))
            .execute(&self.pool)
            .await?
        } else {
            sqlx::query(
                "UPDATE defaults SET profile=? WHERE profile=?
                 AND EXISTS(SELECT 1 FROM profiles WHERE id=? AND listed=1)",
            )
            .bind(revision)
            .bind(expected)
            .bind(revision)
            .execute(&self.pool)
            .await?
        };

        ensure!(changed.rows_affected() == 1, SelectionConflict);

        Ok(())
    }

    async fn set_listed(&self, revision: Uuid, listed: bool) -> anyhow::Result<()> {
        sqlx::query("UPDATE profiles SET listed=? WHERE id=?")
            .bind(listed)
            .bind(revision)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    async fn profile(&self, id: Uuid) -> anyhow::Result<Profile> {
        let row =
            sqlx::query_as::<_, ProfileRow>("SELECT selection,credential FROM profiles WHERE id=?")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;

        Ok(row.into())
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

    async fn thinking(&self) -> anyhow::Result<Thinking> {
        let name: Option<String> = sqlx::query_scalar("SELECT thinking FROM defaults")
            .fetch_optional(&self.pool)
            .await?;

        Ok(name
            .and_then(|name| {
                THINKING
                    .into_iter()
                    .find(|&level| thinking_name(level) == name)
            })
            .unwrap_or_default())
    }

    async fn set_thinking(&self, thinking: Thinking) -> anyhow::Result<()> {
        let changed = sqlx::query("UPDATE defaults SET thinking=?")
            .bind(thinking_name(thinking))
            .execute(&self.pool)
            .await?;

        ensure!(changed.rows_affected() == 1, "no default model is saved");

        Ok(())
    }

    async fn context_size(&self) -> anyhow::Result<ContextSize> {
        let tokens: Option<u32> = sqlx::query_scalar("SELECT context_size FROM defaults")
            .fetch_optional(&self.pool)
            .await?;

        Ok(tokens
            .and_then(|tokens| ContextSize::try_from(tokens).ok())
            .unwrap_or_default())
    }

    async fn set_context_size(&self, size: ContextSize) -> anyhow::Result<()> {
        let changed = sqlx::query("UPDATE defaults SET context_size=?")
            .bind(size.tokens())
            .execute(&self.pool)
            .await?;

        ensure!(changed.rows_affected() == 1, "no default model is saved");

        Ok(())
    }

    async fn extraction(&self) -> anyhow::Result<Option<Profile>> {
        let row = sqlx::query_as::<_, ProfileRow>(
            "SELECT p.selection, p.credential FROM defaults d
             JOIN profiles p ON p.id = d.extraction WHERE p.listed = 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(Profile::from))
    }

    async fn choose_extraction(&self, revision: Uuid) -> anyhow::Result<()> {
        let changed = sqlx::query(
            "UPDATE defaults SET extraction=?
             WHERE EXISTS(SELECT 1 FROM profiles WHERE id=? AND listed=1)",
        )
        .bind(revision)
        .bind(revision)
        .execute(&self.pool)
        .await?;

        ensure!(changed.rows_affected() == 1, SelectionConflict);

        Ok(())
    }

    async fn add(&self, profile: &Profile, make_default: bool) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        let id = profile.selection.revision;

        insert_profile(&mut tx, profile).await?;

        if make_default {
            sqlx::query(
                "INSERT INTO defaults (singleton, profile, extraction) VALUES (1, ?, ?)
                 ON CONFLICT(singleton) DO UPDATE SET profile=excluded.profile,
                 extraction=coalesce(defaults.extraction, excluded.extraction)",
            )
            .bind(id)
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

        ensure!(hidden.rows_affected() == 1, SelectionConflict);

        insert_profile(&mut tx, profile).await?;

        sqlx::query("UPDATE defaults SET profile=? WHERE profile=?")
            .bind(id)
            .bind(previous)
            .execute(&mut *tx)
            .await?;

        sqlx::query("UPDATE defaults SET extraction=? WHERE extraction=?")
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

const THINKING: [Thinking; 5] = [
    Thinking::Auto,
    Thinking::Off,
    Thinking::Low,
    Thinking::Medium,
    Thinking::High,
];

fn thinking_name(thinking: Thinking) -> &'static str {
    match thinking {
        Thinking::Auto => "auto",
        Thinking::Off => "off",
        Thinking::Low => "low",
        Thinking::Medium => "medium",
        Thinking::High => "high",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selections_keep_their_stored_json() {
        for (provider, name) in [(Provider::Custom, "custom"), (Provider::Local, "local")] {
            let selection = Selection {
                revision: Uuid::nil(),
                provider,
                endpoint: "https://example.invalid/v1".into(),
                model: "m".into(),
                has_key: true,
            };
            let encoded = serde_json::to_string(&StoredSelection::from(&selection)).unwrap();

            assert_eq!(
                encoded,
                format!(
                    r#"{{"revision":"00000000-0000-0000-0000-000000000000","provider":"{name}","endpoint":"https://example.invalid/v1","model":"m","hasKey":true}}"#
                )
            );

            let decoded =
                Selection::from(serde_json::from_str::<StoredSelection>(&encoded).unwrap());

            assert_eq!(decoded.provider, provider);
        }
    }
}
