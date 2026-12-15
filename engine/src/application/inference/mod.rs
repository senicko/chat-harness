mod endpoint;

use std::sync::Arc;

use anyhow::ensure;
use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::{
    chat::ChatId,
    inference::{
        ChatModel, ChatModels, ContextSize, Credentials, ExtractionModels, InferenceStore,
        LocalModels, ModelStatus, Profile, Provider, RemoteModels, Selection, llm::Thinking,
    },
};
pub use endpoint::validate_endpoint;

/// A saved model with its download state.
pub struct LibraryItem {
    pub selection: Selection,
    pub status: ModelStatus,
    /// The download size of a local model.
    pub size: Option<u64>,
    /// Whether the picker offers the model.
    pub listed: bool,
}

pub struct InferenceService {
    store: Arc<dyn InferenceStore>,
    keys: Arc<dyn Credentials>,
    local: Arc<dyn LocalModels>,
    remote: Arc<dyn RemoteModels>,
}

pub struct Endpoint {
    pub provider: Provider,
    pub model: String,
    pub endpoint: String,
    pub key: Option<String>,
    pub make_default: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InvalidSetting(pub &'static str);

impl InferenceService {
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

        for (index, name) in self.local.names().into_iter().enumerate() {
            if saved.iter().any(|entry| {
                entry.selection.provider == Provider::Local && entry.selection.model == name
            }) {
                continue;
            }

            let selection = Selection {
                revision: Uuid::now_v7(),
                provider: Provider::Local,
                endpoint: String::new(),
                model: name.into(),
                has_key: false,
            };
            let profile = Profile {
                selection,
                credential: None,
            };

            self.store
                .add(&profile, saved.is_empty() && index == 0)
                .await?;
        }

        Ok(())
    }

    pub async fn install(&self, name: &str) -> anyhow::Result<()> {
        self.known(name)?;

        self.local.download(name).await
    }

    /// Pauses a running download. Installing again resumes it.
    pub async fn pause(&self, name: &str) -> anyhow::Result<()> {
        self.known(name)?;

        self.local.pause(name).await
    }

    /// Stops a download or deletes a downloaded model.
    pub async fn uninstall(&self, name: &str) -> anyhow::Result<()> {
        self.known(name)?;

        self.local.delete(name).await
    }

    pub async fn current(&self, chat: Option<ChatId>) -> anyhow::Result<Selection> {
        Ok(self.store.current(chat).await?.selection)
    }

    fn known(&self, name: &str) -> Result<(), InvalidSetting> {
        if self.local.names().contains(&name) {
            Ok(())
        } else {
            Err(InvalidSetting("Unknown local model."))
        }
    }

    /// Lists the models offered in the picker and the local models that are not, with the
    /// download state of each local model.
    pub async fn library(&self) -> anyhow::Result<Vec<LibraryItem>> {
        let models = self.local.list().await?;
        let mut items = Vec::new();

        for entry in self.store.library().await? {
            let selection = entry.selection;
            let (status, size) = if selection.provider == Provider::Local {
                let Some(model) = models.iter().find(|model| model.name == selection.model) else {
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
                listed: entry.listed,
            });
        }

        Ok(items)
    }

    pub async fn choose(
        &self,
        chat: Option<ChatId>,
        expected: Uuid,
        revision: Uuid,
    ) -> anyhow::Result<Selection> {
        let target = self.installed(revision).await?;

        self.store.choose(chat, expected, revision).await?;

        Ok(target)
    }

    /// Returns how much models think in chat replies.
    pub async fn thinking(&self) -> anyhow::Result<Thinking> {
        self.store.thinking().await
    }

    /// Sets how much models think in chat replies, from the next reply on.
    pub async fn set_thinking(&self, thinking: Thinking) -> anyhow::Result<Thinking> {
        self.store.set_thinking(thinking).await?;

        Ok(thinking)
    }

    /// Returns how many tokens local models hold at once.
    pub async fn context_size(&self) -> anyhow::Result<ContextSize> {
        self.store.context_size().await
    }

    /// Sets how many tokens local models hold at once. A new size restarts the local models.
    pub async fn set_context_size(&self, size: ContextSize) -> anyhow::Result<ContextSize> {
        self.store.set_context_size(size).await?;
        self.local.set_context_size(size).await?;

        Ok(size)
    }

    /// Returns the model that reads facts from documents.
    pub async fn extraction(&self) -> anyhow::Result<Selection> {
        Ok(self.extraction_profile().await?.selection)
    }

    /// Chooses the model that reads facts from documents. Indexing that is reading facts switches
    /// to the new model from the next passage.
    pub async fn choose_extraction(&self, revision: Uuid) -> anyhow::Result<Selection> {
        let target = self.installed(revision).await?;

        self.store.choose_extraction(revision).await?;

        Ok(target)
    }

    /// Reads a saved model and fails when it is a local model that is not downloaded.
    async fn installed(&self, revision: Uuid) -> anyhow::Result<Selection> {
        let target = self.store.profile(revision).await?.selection;

        if target.provider == Provider::Local {
            let models = self.local.list().await?;
            ensure!(
                models
                    .iter()
                    .any(|model| model.name == target.model && model.status == ModelStatus::Ready),
                InvalidSetting("Download this model in Settings first.")
            );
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
        let settings = profile.selection;

        let provider = if settings.provider == Provider::Local {
            self.local.provider(&settings.model)?
        } else {
            let key = match profile.credential {
                Some(id) => Some(self.keys.load(id, &settings.endpoint).await?),
                None => None,
            };

            self.remote.provider(&settings, key)?
        };

        Ok(ChatModel {
            revision: settings.revision,
            name: settings.model,
            provider,
            thinking: self.store.thinking().await?,
        })
    }

    /// Removes an external endpoint from the library without changing its existing chats.
    pub async fn unlist_endpoint(&self, revision: Uuid) -> anyhow::Result<()> {
        ensure!(
            self.store.profile(revision).await?.selection.provider != Provider::Local,
            InvalidSetting("Only external endpoints can be removed.")
        );

        self.store.set_listed(revision, false).await
    }

    /// Offers or withdraws a local model in the picker.
    pub async fn set_local_listed(&self, revision: Uuid, listed: bool) -> anyhow::Result<()> {
        ensure!(
            self.store.profile(revision).await?.selection.provider == Provider::Local,
            InvalidSetting("Only local models can be switched on or off.")
        );

        self.store.set_listed(revision, listed).await
    }

    pub async fn add(&self, edit: Endpoint) -> anyhow::Result<Selection> {
        let mut selection = self.validate(&edit, None).await?;

        selection.has_key = edit.key.is_some();

        let credential = match edit.key {
            Some(key) => Some(self.store_key(&selection, key).await?),
            None => None,
        };
        let profile = Profile {
            credential,
            selection: selection.clone(),
        };

        if let Err(error) = self.store.add(&profile, edit.make_default).await {
            self.discard_key(&selection, credential).await;
            return Err(error);
        }

        Ok(selection)
    }

    /// Saves a replacement for an external endpoint. Without a new key the saved key is kept
    /// while the endpoint URL stays the same. Chats follow the replacement only when the URL
    /// is unchanged.
    pub async fn update(&self, revision: Uuid, edit: Endpoint) -> anyhow::Result<Selection> {
        let previous = self.store.profile(revision).await?;
        ensure!(
            previous.selection.provider != Provider::Local,
            InvalidSetting("Only external endpoints can be edited.")
        );

        let mut selection = self.validate(&edit, Some(revision)).await?;
        let same_destination = selection.endpoint == previous.selection.endpoint;

        let stored = match edit.key {
            Some(key) => Some(self.store_key(&selection, key).await?),
            None => None,
        };
        let credential = stored.or(previous.credential.filter(|_| same_destination));
        selection.has_key = credential.is_some();

        let profile = Profile {
            credential,
            selection: selection.clone(),
        };

        if let Err(error) = self
            .store
            .replace(revision, &profile, same_destination)
            .await
        {
            self.discard_key(&selection, stored).await;
            return Err(error);
        }

        Ok(selection)
    }

    async fn validate(
        &self,
        edit: &Endpoint,
        replacing: Option<Uuid>,
    ) -> anyhow::Result<Selection> {
        ensure!(
            edit.provider != Provider::Local,
            InvalidSetting("Choose an installed model.")
        );

        let endpoint = validate_endpoint(&edit.endpoint)?.to_string();
        let model = edit.model.trim().to_owned();
        ensure!(
            !model.is_empty() && model.len() <= 512,
            InvalidSetting("Enter a model ID.")
        );

        if let Some(key) = &edit.key {
            ensure!(
                !key.is_empty() && key.bytes().all(|c| c.is_ascii_graphic()),
                InvalidSetting("Enter a valid API key.")
            );
        }

        let library: Vec<_> = self
            .store
            .library()
            .await?
            .into_iter()
            .filter(|entry| entry.listed)
            .map(|entry| entry.selection)
            .collect();

        if let Some(revision) = replacing {
            ensure!(
                library.iter().any(|entry| entry.revision == revision),
                InvalidSetting("This endpoint was removed in another window.")
            );
        }

        ensure!(
            !library.iter().any(|entry| Some(entry.revision) != replacing
                && entry.endpoint == endpoint
                && entry.model == model),
            InvalidSetting("This model is already in your library.")
        );

        Ok(Selection {
            revision: Uuid::now_v7(),
            provider: edit.provider,
            model,
            endpoint,
            has_key: false,
        })
    }

    async fn store_key(&self, selection: &Selection, key: String) -> anyhow::Result<Uuid> {
        self.keys
            .store(selection.revision, &selection.endpoint, key)
            .await
            .map_err(|error| {
                tracing::warn!("could not save a key to Keychain: {error:#}");
                InvalidSetting("Could not save this key to Keychain.")
            })?;

        Ok(selection.revision)
    }

    /// Removes a key saved for a profile that could not be stored.
    async fn discard_key(&self, selection: &Selection, credential: Option<Uuid>) {
        let Some(id) = credential else {
            return;
        };

        if let Err(error) = self.keys.delete(id, &selection.endpoint).await {
            tracing::warn!("could not remove an unused key from Keychain: {error:#}");
        }
    }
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
