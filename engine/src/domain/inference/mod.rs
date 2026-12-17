pub mod llm;

use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use self::llm::{LlmProvider, Thinking};
use crate::domain::chat::ChatId;

/// How many tokens a local model holds at once, counting the conversation, tool results and the
/// reply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContextSize {
    /// The full context the model was trained for, reduced to what fits in memory.
    #[default]
    Auto,
    /// A fixed number of tokens.
    Fixed(u32),
}

impl ContextSize {
    /// The fixed sizes that can be chosen, in tokens.
    pub const CHOICES: [u32; 5] = [8_192, 16_384, 32_768, 65_536, 131_072];

    /// The fixed number of tokens, or None for Auto.
    pub fn tokens(self) -> Option<u32> {
        match self {
            Self::Auto => None,
            Self::Fixed(tokens) => Some(tokens),
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("unsupported context size {0}")]
pub struct UnsupportedContextSize(pub u32);

impl TryFrom<Option<u32>> for ContextSize {
    type Error = UnsupportedContextSize;

    fn try_from(tokens: Option<u32>) -> Result<Self, Self::Error> {
        match tokens {
            None => Ok(Self::Auto),
            Some(tokens) if Self::CHOICES.contains(&tokens) => Ok(Self::Fixed(tokens)),
            Some(tokens) => Err(UnsupportedContextSize(tokens)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    /// A server that speaks Chat Completions, or the Responses API at a URL ending in responses.
    Custom,
    Local,
    OpenAi,
    Anthropic,
}

#[derive(Clone)]
pub struct Selection {
    pub revision: Uuid,
    pub provider: Provider,
    pub endpoint: String,
    pub model: String,
    pub has_key: bool,
}

pub struct LibraryEntry {
    pub selection: Selection,
    /// Whether the picker shows the model before its full list.
    pub pinned: bool,
    /// The connection an external model belongs to.
    pub connection: Option<Uuid>,
}

#[derive(Clone)]
pub struct Profile {
    pub selection: Selection,
    pub credential: Option<Uuid>,
    /// The connection an external model belongs to.
    pub connection: Option<Uuid>,
}

/// An account with a hosted provider or a custom server, holding the key its models share.
#[derive(Clone)]
pub struct Connection {
    pub id: Uuid,
    pub provider: Provider,
    pub endpoint: String,
    pub credential: Option<Uuid>,
}

#[derive(Debug, thiserror::Error)]
#[error("The chat changed in another window or is generating. Refresh and try again.")]
pub struct SelectionConflict;

/// The model a chat uses, ready to stream replies.
#[derive(Clone)]
pub struct ChatModel {
    /// The saved profile the model comes from.
    pub revision: Uuid,
    /// The model name saved with the chat selection.
    pub name: String,
    pub provider: Arc<dyn LlmProvider>,
    /// How much the model thinks in chat replies.
    pub thinking: Thinking,
    /// How many tokens the model holds at once, when known.
    pub context_window: Option<u32>,
}

#[async_trait]
pub trait ChatModels: Send + Sync {
    /// Selects the model of the chat and one provider for every round of this reply.
    async fn resolve(&self, chat_id: ChatId) -> anyhow::Result<ChatModel>;
}

#[async_trait]
pub trait ExtractionModels: Send + Sync {
    /// Selects the model that reads facts from documents, which is the chosen fact reading model
    /// or the default for new chats once that model is no longer listed.
    async fn resolve(&self) -> anyhow::Result<ChatModel>;

    /// Returns the profile that resolve selects now.
    async fn revision(&self) -> anyhow::Result<Uuid>;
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
    /// Lists the saved models that can be selected, local models included.
    async fn library(&self) -> anyhow::Result<Vec<LibraryEntry>>;

    /// Assigns a saved model to an idle chat or new chats.
    async fn choose(
        &self,
        chat: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    ) -> anyhow::Result<()>;

    /// Removes a saved model from the library without changing its existing conversations.
    async fn unlist(&self, revision: Uuid) -> anyhow::Result<()>;

    /// Shows or hides a listed model before the full list of the picker.
    async fn set_pinned(&self, revision: Uuid, pinned: bool) -> anyhow::Result<()>;

    /// Lists saved connections in the order they were added.
    async fn connections(&self) -> anyhow::Result<Vec<Connection>>;

    /// Reads a saved connection.
    async fn connection(&self, id: Uuid) -> anyhow::Result<Connection>;

    /// Saves a new connection with its first models.
    async fn add_connection(
        &self,
        connection: &Connection,
        models: &[Profile],
    ) -> anyhow::Result<()>;

    /// Saves changes to a connection and lists each replacement in place of the model it
    /// replaces, pinned as that model was. The default for new chats and the fact reading model
    /// follow each replacement. Chats follow only when move_chats is set. Fails with a conflict
    /// when a replaced model is no longer listed.
    async fn update_connection(
        &self,
        connection: &Connection,
        replacements: &[(Uuid, Profile)],
        move_chats: bool,
    ) -> anyhow::Result<()>;

    /// Deletes a connection and removes its models from the library without changing their
    /// existing conversations.
    async fn remove_connection(&self, id: Uuid) -> anyhow::Result<()>;

    /// Reads a saved immutable profile.
    async fn profile(&self, id: Uuid) -> anyhow::Result<Profile>;

    /// Reads the chat selection or the default for new chats.
    async fn current(&self, chat: Option<ChatId>) -> anyhow::Result<Profile>;

    /// Reads how much models think in chat replies.
    async fn thinking(&self) -> anyhow::Result<Thinking>;

    /// Sets how much models think in chat replies.
    async fn set_thinking(&self, thinking: Thinking) -> anyhow::Result<()>;

    /// Reads how many tokens local models hold at once.
    async fn context_size(&self) -> anyhow::Result<ContextSize>;

    /// Sets how many tokens local models hold at once.
    async fn set_context_size(&self, size: ContextSize) -> anyhow::Result<()>;

    /// Reads the listed model chosen to read facts from documents, if any.
    async fn extraction(&self) -> anyhow::Result<Option<Profile>>;

    /// Chooses a listed model to read facts from documents. Fails with a conflict when the model
    /// is no longer listed.
    async fn choose_extraction(&self, revision: Uuid) -> anyhow::Result<()>;

    /// Adds a pinned library entry and optionally makes it the default for new chats. The first
    /// default also becomes the fact reading model.
    async fn add(&self, profile: &Profile, make_default: bool) -> anyhow::Result<()>;
}

#[async_trait]
pub trait Credentials: Send + Sync {
    /// Stores a new key bound to its destination.
    async fn store(&self, id: Uuid, endpoint: &str, key: String) -> anyhow::Result<()>;

    /// Retrieves the key only for its original destination.
    async fn load(&self, id: Uuid, endpoint: &str) -> anyhow::Result<String>;

    /// Removes a stored key. Removing a missing key succeeds.
    async fn delete(&self, id: Uuid, endpoint: &str) -> anyhow::Result<()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelStatus {
    Missing,
    Downloading {
        received: u64,
        total: u64,
    },
    /// A download that stopped before it finished and keeps what it received.
    Paused {
        received: u64,
        total: u64,
    },
    Ready,
}

/// A model that runs on this computer.
#[derive(Clone, Debug)]
pub struct LocalModel {
    /// The model ID used in saved chats.
    pub id: &'static str,
    /// The download size in bytes.
    pub size: u64,
    pub status: ModelStatus,
}

#[async_trait]
pub trait LocalModels: Send + Sync {
    /// Returns the IDs of the models that can run on this computer, in catalog order.
    fn ids(&self) -> Vec<&'static str>;

    /// Lists the models that can run on this computer with their download state.
    async fn list(&self) -> anyhow::Result<Vec<LocalModel>>;

    /// Starts downloading the model, or resumes a paused download, unless it is downloaded or
    /// downloading.
    async fn download(&self, id: &str) -> anyhow::Result<()>;

    /// Pauses a running download and keeps what it received. Downloading again resumes it.
    async fn pause(&self, id: &str) -> anyhow::Result<()>;

    /// Stops a download or deletes the downloaded model.
    async fn delete(&self, id: &str) -> anyhow::Result<()>;

    /// Returns a provider for a downloaded model. The model loads on the first request.
    fn provider(&self, id: &str) -> anyhow::Result<Arc<dyn LlmProvider>>;

    /// Loads a downloaded model unless it is loaded and returns how many tokens it holds at once.
    async fn context_window(&self, id: &str) -> anyhow::Result<u32>;

    /// Sets how many tokens each local model holds at once. A new size restarts the local
    /// models, which ends the replies they are writing and resumes their downloads.
    async fn set_context_size(&self, size: ContextSize) -> anyhow::Result<()>;
}
