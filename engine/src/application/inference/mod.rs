mod endpoint;

use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::{
    chat::ChatId,
    inference::{
        ChatModel, ChatModels, Connection, ContextSize, Credentials, ExtractionModels,
        InferenceStore, LocalModels, ModelStatus, Profile, Provider, RemoteModels, Selection,
        SelectionConflict, llm::Thinking,
    },
};
pub use endpoint::validate_endpoint;
use endpoint::{default_models, endpoint_url};

/// A saved model with its download state.
pub struct LibraryItem {
    pub selection: Selection,
    pub status: ModelStatus,
    /// The download size of a local model.
    pub size: Option<u64>,
    /// Whether the picker shows the model before its full list.
    pub pinned: bool,
    /// The connection an external model belongs to.
    pub connection: Option<Uuid>,
}

/// Manages provider connections, the model library and local model downloads, and resolves the
/// model each chat and fact reading uses.
pub struct InferenceService {
    store: Arc<dyn InferenceStore>,
    keys: Arc<dyn Credentials>,
    local: Arc<dyn LocalModels>,
    remote: Arc<dyn RemoteModels>,
}

/// The settings of a new or edited connection. Hosted providers ignore the endpoint.
pub struct ConnectionEdit {
    pub provider: Provider,
    pub endpoint: String,
    /// A new key, or none to keep the saved key while the destination stays the same.
    pub key: Option<String>,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidSetting(pub &'static str);

#[derive(Debug, thiserror::Error)]
pub enum InferenceError {
    #[error(transparent)]
    Invalid(#[from] InvalidSetting),

    #[error(transparent)]
    Conflict(#[from] SelectionConflict),

    #[error(transparent)]
    Unexpected(anyhow::Error),
}

impl From<anyhow::Error> for InferenceError {
    fn from(error: anyhow::Error) -> Self {
        match error.downcast::<SelectionConflict>() {
            Ok(conflict) => Self::Conflict(conflict),
            Err(error) => Self::Unexpected(error),
        }
    }
}

impl InferenceService {
    /// Builds the service and adds every local model the library does not list yet. With an empty
    /// library the first local model becomes the default for new chats.
    pub async fn initialize(
        store: Arc<dyn InferenceStore>,
        keys: Arc<dyn Credentials>,
        local: Arc<dyn LocalModels>,
        remote: Arc<dyn RemoteModels>,
    ) -> anyhow::Result<Self> {
        let service = Self {
            store,
            keys,
            local,
            remote,
        };

        service.seed_models().await?;

        Ok(service)
    }

    async fn seed_models(&self) -> anyhow::Result<()> {
        let saved = self.store.library().await?;

        for (index, id) in self.local.ids().into_iter().enumerate() {
            if saved.iter().any(|entry| {
                entry.selection.provider == Provider::Local && entry.selection.model == id
            }) {
                continue;
            }

            let selection = Selection {
                revision: Uuid::now_v7(),
                provider: Provider::Local,
                endpoint: String::new(),
                model: id.into(),
                has_key: false,
            };
            let profile = Profile {
                selection,
                credential: None,
                connection: None,
            };

            self.store
                .add(&profile, saved.is_empty() && index == 0)
                .await?;
        }

        Ok(())
    }

    /// Starts downloading a local model or resumes its paused download. Fails for a model that is
    /// not in the catalog.
    pub async fn install(&self, id: &str) -> Result<(), InferenceError> {
        self.ensure_local_model(id)?;

        Ok(self.local.download(id).await?)
    }

    /// Pauses a running download. Installing again resumes it.
    pub async fn pause(&self, id: &str) -> Result<(), InferenceError> {
        self.ensure_local_model(id)?;

        Ok(self.local.pause(id).await?)
    }

    /// Stops a download or deletes a downloaded model.
    pub async fn uninstall(&self, id: &str) -> Result<(), InferenceError> {
        self.ensure_local_model(id)?;

        Ok(self.local.delete(id).await?)
    }

    /// Returns the model the chat uses, or the default for new chats when no chat is given.
    pub async fn current(&self, chat: Option<ChatId>) -> Result<Selection, InferenceError> {
        Ok(self.store.current(chat).await?.selection)
    }

    fn ensure_local_model(&self, id: &str) -> Result<(), InvalidSetting> {
        if self.local.ids().contains(&id) {
            Ok(())
        } else {
            Err(InvalidSetting("Unknown local model."))
        }
    }

    /// Lists the models that can be selected with the download state of each local model.
    pub async fn library(&self) -> Result<Vec<LibraryItem>, InferenceError> {
        let models = self.local.list().await?;
        let mut items = Vec::new();

        for entry in self.store.library().await? {
            let selection = entry.selection;
            let (status, size) = if selection.provider == Provider::Local {
                let Some(model) = models.iter().find(|model| model.id == selection.model) else {
                    continue;
                };

                (model.status.clone(), Some(model.size))
            } else {
                (ModelStatus::Ready, None)
            };

            items.push(LibraryItem {
                selection,
                status,
                size,
                pinned: entry.pinned,
                connection: entry.connection,
            });
        }

        Ok(items)
    }

    /// Assigns a saved model to the chat, or to new chats when no chat is given, and returns it.
    /// Fails when the model is a local model that is not downloaded, and with a conflict when the
    /// current selection is not the expected one, the model is no longer listed or the chat is
    /// generating.
    pub async fn choose(
        &self,
        chat: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    ) -> Result<Selection, InferenceError> {
        let target = self.installed(revision).await?;

        self.store.choose(chat, expected, revision).await?;

        Ok(target)
    }

    /// Returns how much models think in chat replies.
    pub async fn thinking(&self) -> Result<Thinking, InferenceError> {
        Ok(self.store.thinking().await?)
    }

    /// Sets how much models think in chat replies, from the next reply on.
    pub async fn set_thinking(&self, thinking: Thinking) -> Result<Thinking, InferenceError> {
        self.store.set_thinking(thinking).await?;

        Ok(thinking)
    }

    /// Returns how many tokens local models hold at once, or Auto for each model's full context
    /// that fits in memory.
    pub async fn context_size(&self) -> Result<ContextSize, InferenceError> {
        Ok(self.store.context_size().await?)
    }

    /// Sets how many tokens local models hold at once. A new size restarts the local models.
    pub async fn set_context_size(&self, size: ContextSize) -> Result<ContextSize, InferenceError> {
        self.store.set_context_size(size).await?;
        self.local.set_context_size(size).await?;

        Ok(size)
    }

    /// Returns the model that reads facts from documents.
    pub async fn extraction(&self) -> Result<Selection, InferenceError> {
        Ok(self.extraction_profile().await?.selection)
    }

    /// Chooses the model that reads facts from documents. Indexing that is reading facts switches
    /// to the new model from the next passage.
    pub async fn choose_extraction(&self, revision: Uuid) -> Result<Selection, InferenceError> {
        let target = self.installed(revision).await?;

        self.store.choose_extraction(revision).await?;

        Ok(target)
    }

    /// Reads a saved model and fails when it is a local model that is not downloaded.
    async fn installed(&self, revision: Uuid) -> Result<Selection, InferenceError> {
        let target = self.store.profile(revision).await?.selection;

        if target.provider == Provider::Local {
            let models = self.local.list().await?;

            if !models
                .iter()
                .any(|model| model.id == target.model && model.status == ModelStatus::Ready)
            {
                return Err(InvalidSetting("Download this model in Settings first.").into());
            }
        }

        Ok(target)
    }

    async fn extraction_profile(&self) -> anyhow::Result<Profile> {
        match self.store.extraction().await? {
            Some(profile) => Ok(profile),
            None => self.store.current(None).await,
        }
    }

    async fn model(&self, profile: Profile) -> anyhow::Result<ChatModel> {
        let selection = profile.selection;

        let (provider, context_window) = if selection.provider == Provider::Local {
            let window = self
                .local
                .context_window(&selection.model)
                .await
                .inspect_err(|error| tracing::warn!("could not read the context size: {error:#}"))
                .ok();

            (self.local.provider(&selection.model)?, window)
        } else {
            let key = match profile.credential {
                Some(id) => Some(self.keys.load(id, &selection.endpoint).await?),
                None => None,
            };

            (self.remote.provider(&selection, key)?, None)
        };

        Ok(ChatModel {
            revision: selection.revision,
            name: selection.model,
            provider,
            thinking: self.store.thinking().await?,
            context_window,
        })
    }

    /// Removes an external model from the library without changing its existing chats.
    pub async fn unlist_model(&self, revision: Uuid) -> Result<(), InferenceError> {
        if self.store.profile(revision).await?.selection.provider == Provider::Local {
            return Err(InvalidSetting("Only models of providers can be removed.").into());
        }

        Ok(self.store.unlist(revision).await?)
    }

    /// Shows or hides a model before the full list of the picker.
    pub async fn set_pinned(&self, revision: Uuid, pinned: bool) -> Result<(), InferenceError> {
        Ok(self.store.set_pinned(revision, pinned).await?)
    }

    pub async fn connections(&self) -> Result<Vec<Connection>, InferenceError> {
        Ok(self.store.connections().await?)
    }

    /// Connects a hosted provider or a custom server. Hosted providers start with their default
    /// models and accept one connection each.
    pub async fn add_connection(&self, edit: ConnectionEdit) -> Result<Connection, InferenceError> {
        if edit.provider == Provider::Local {
            return Err(InvalidSetting("Choose a provider.").into());
        }

        if edit.key.is_none() && needs_key(edit.provider) {
            return Err(InvalidSetting("Enter an API key.").into());
        }

        if edit.provider != Provider::Custom {
            let saved = self.store.connections().await?;

            if saved.iter().any(|saved| saved.provider == edit.provider) {
                return Err(InvalidSetting("This provider is already connected.").into());
            }
        }

        let endpoint = endpoint_url(edit.provider, &edit.endpoint)?.to_string();
        let key = edit.key.map(validate_key).transpose()?;

        let mut connection = Connection {
            id: Uuid::now_v7(),
            provider: edit.provider,
            endpoint,
            credential: None,
        };

        if let Some(key) = key {
            connection.credential = Some(self.store_key(&connection.endpoint, key).await?);
        }

        let listed = self.library_selections().await?;
        let models: Vec<_> = default_models(edit.provider)
            .iter()
            .filter(|model| {
                !listed
                    .iter()
                    .any(|entry| entry.endpoint == connection.endpoint && entry.model == **model)
            })
            .map(|model| self.model_profile(&connection, (*model).to_owned()))
            .collect();

        if let Err(error) = self.store.add_connection(&connection, &models).await {
            self.discard_key(&connection.endpoint, connection.credential)
                .await;

            return Err(error.into());
        }

        Ok(connection)
    }

    /// Saves a new key or server URL for a connection. Its models are listed again under new
    /// revisions. Chats follow them only when the destination stays the same, and without a new
    /// key the saved key is kept only then.
    pub async fn update_connection(
        &self,
        id: Uuid,
        edit: ConnectionEdit,
    ) -> Result<Connection, InferenceError> {
        let previous = self.store.connection(id).await?;

        if edit.provider != previous.provider {
            return Err(InvalidSetting("The provider of a connection cannot change.").into());
        }

        let endpoint = endpoint_url(previous.provider, &edit.endpoint)?.to_string();
        let same_destination = endpoint == previous.endpoint;
        let key = edit.key.map(validate_key).transpose()?;

        let stored = match key {
            Some(key) => Some(self.store_key(&endpoint, key).await?),
            None => None,
        };

        let connection = Connection {
            id,
            provider: previous.provider,
            endpoint,
            credential: stored.or(previous.credential.filter(|_| same_destination)),
        };

        if connection.credential.is_none() && needs_key(connection.provider) {
            return Err(InvalidSetting("Enter an API key.").into());
        }

        let replacements: Vec<_> = self
            .store
            .library()
            .await?
            .into_iter()
            .filter(|entry| entry.connection == Some(id))
            .map(|entry| {
                (
                    entry.selection.revision,
                    self.model_profile(&connection, entry.selection.model),
                )
            })
            .collect();

        if let Err(error) = self
            .store
            .update_connection(&connection, &replacements, same_destination)
            .await
        {
            self.discard_key(&connection.endpoint, stored).await;

            return Err(error.into());
        }

        Ok(connection)
    }

    /// Disconnects a provider and removes its models from the library without changing their
    /// existing chats.
    pub async fn remove_connection(&self, id: Uuid) -> Result<(), InferenceError> {
        Ok(self.store.remove_connection(id).await?)
    }

    /// Adds a model ID to a connection, pinned in the picker.
    pub async fn add_model(&self, id: Uuid, model: &str) -> Result<Selection, InferenceError> {
        let connection = self.store.connection(id).await?;
        let model = model.trim().to_owned();

        if model.is_empty() || model.len() > 512 {
            return Err(InvalidSetting("Enter a model ID.").into());
        }

        if self
            .library_selections()
            .await?
            .iter()
            .any(|entry| entry.endpoint == connection.endpoint && entry.model == model)
        {
            return Err(InvalidSetting("This model is already in your library.").into());
        }

        let profile = self.model_profile(&connection, model);

        self.store.add(&profile, false).await?;

        Ok(profile.selection)
    }

    /// Builds a new profile for a model of a connection.
    fn model_profile(&self, connection: &Connection, model: String) -> Profile {
        Profile {
            selection: Selection {
                revision: Uuid::now_v7(),
                provider: connection.provider,
                endpoint: connection.endpoint.clone(),
                model,
                has_key: connection.credential.is_some(),
            },
            credential: connection.credential,
            connection: Some(connection.id),
        }
    }

    async fn library_selections(&self) -> Result<Vec<Selection>, InferenceError> {
        Ok(self
            .store
            .library()
            .await?
            .into_iter()
            .map(|entry| entry.selection)
            .collect())
    }

    async fn store_key(&self, endpoint: &str, key: String) -> Result<Uuid, InferenceError> {
        let id = Uuid::now_v7();

        self.keys.store(id, endpoint, key).await.map_err(|error| {
            tracing::warn!("could not save a key to Keychain: {error:#}");

            InvalidSetting("Could not save this key to Keychain.")
        })?;

        Ok(id)
    }

    /// Removes a key saved for a connection that could not be stored.
    async fn discard_key(&self, endpoint: &str, credential: Option<Uuid>) {
        let Some(id) = credential else {
            return;
        };

        if let Err(error) = self.keys.delete(id, endpoint).await {
            tracing::warn!("could not remove an unused key from Keychain: {error:#}");
        }
    }
}

/// Checks that a key can be sent in a header.
fn validate_key(key: String) -> Result<String, InvalidSetting> {
    let key = key.trim().to_owned();

    if !key.is_empty() && key.bytes().all(|c| c.is_ascii_graphic()) {
        Ok(key)
    } else {
        Err(InvalidSetting("Enter a valid API key."))
    }
}

/// Whether the provider is a hosted API that refuses requests without a key.
fn needs_key(provider: Provider) -> bool {
    matches!(provider, Provider::OpenAi | Provider::Anthropic)
}

#[async_trait]
impl ChatModels for InferenceService {
    async fn resolve(&self, chat: ChatId) -> anyhow::Result<ChatModel> {
        self.model(self.store.current(Some(chat)).await?).await
    }
}

#[async_trait]
impl ExtractionModels for InferenceService {
    async fn resolve(&self) -> anyhow::Result<ChatModel> {
        self.model(self.extraction_profile().await?).await
    }

    async fn revision(&self) -> anyhow::Result<Uuid> {
        Ok(self.extraction_profile().await?.selection.revision)
    }
}
