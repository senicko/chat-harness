use super::{chat::ChatId, llm::LlmProvider};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Dmr,
    Custom,
    Local,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub revision: Uuid,
    pub provider: Provider,
    pub endpoint: String,
    pub model: String,
    pub has_key: bool,
}

pub struct Profile {
    pub selection: Selection,
    pub credential: Option<Uuid>,
}

#[derive(Debug, thiserror::Error)]
#[error("The chat changed in another window or is generating. Refresh and try again.")]
pub struct SelectionConflict;

#[async_trait]
pub trait LlmProviderResolver: Send + Sync {
    /// Selects one provider for every round of this reply.
    async fn resolve(&self, chat_id: ChatId) -> anyhow::Result<Arc<dyn LlmProvider>>;
}

pub trait RemoteModels: Send + Sync {
    /// Configures a streaming provider for a single endpoint and credential.
    fn provider(
        &self,
        selection: &Selection,
        key: Option<String>,
    ) -> anyhow::Result<Arc<dyn LlmProvider>>;
}

#[async_trait]
pub trait InferenceStore: Send + Sync {
    /// Lists the saved models available for selection.
    async fn library(&self) -> anyhow::Result<Vec<Selection>>;

    /// Assigns a saved model to an idle chat or new chats.
    async fn choose(
        &self,
        chat: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    ) -> anyhow::Result<()>;

    /// Hides an endpoint from the picker without changing its existing conversations.
    async fn hide(&self, revision: Uuid) -> anyhow::Result<()>;

    /// Reads a saved immutable profile.
    async fn profile(&self, id: Uuid) -> anyhow::Result<Profile>;

    /// Reads the chat selection or the default for new chats.
    async fn current(&self, chat: Option<ChatId>) -> anyhow::Result<Profile>;

    /// Adds a library entry and optionally makes it the default for new chats.
    async fn add(&self, profile: &Profile, make_default: bool) -> anyhow::Result<()>;

    /// Lists a new profile in place of a listed entry and keeps the default for new chats on it.
    /// Chats on the previous entry follow only when move_chats is set. Fails with a conflict
    /// when the previous entry is no longer listed.
    async fn replace(
        &self,
        previous: Uuid,
        profile: &Profile,
        move_chats: bool,
    ) -> anyhow::Result<()>;
}

#[async_trait]
pub trait Credentials: Send + Sync {
    /// Stores a new key bound to its destination.
    async fn store(&self, id: Uuid, endpoint: &str, key: String) -> anyhow::Result<()>;

    /// Retrieves the key only for its original destination.
    async fn load(&self, id: Uuid, endpoint: &str) -> anyhow::Result<String>;
}

#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ModelStatus {
    Missing,
    Downloading { received: u64, total: u64 },
    Ready,
    Failed,
}

#[async_trait]
pub trait ModelRuntime: Send + Sync {
    /// Returns the model name used in saved chats.
    fn name(&self) -> &'static str;

    /// Returns the download size in bytes.
    fn size(&self) -> u64;

    /// Reports installation progress for the bundled model.
    fn status(&self) -> ModelStatus;

    /// Starts the verified model download unless one is already running.
    fn install(&self);

    /// Requests cancellation of a pending download.
    fn cancel(&self);

    /// Deletes the installed model file so the model reports missing. Fails while it downloads.
    fn uninstall(&self) -> anyhow::Result<()>;

    /// Returns the private local provider for an installed model.
    fn provider(&self) -> anyhow::Result<Arc<dyn LlmProvider>>;
}
