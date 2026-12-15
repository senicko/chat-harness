mod endpoint;

use crate::domain::{
    chat::ChatId,
    inference::{
        Credentials, InferenceStore, LlmProviderResolver, ModelRuntime, ModelStatus, Profile,
        Provider, RemoteModels, Selection,
    },
    llm::LlmProvider,
};
use anyhow::ensure;
use async_trait::async_trait;
pub use endpoint::validate_endpoint;
use std::sync::Arc;
use uuid::Uuid;

#[derive(serde::Serialize)]
pub struct LibraryItem {
    #[serde(flatten)]
    selection: Selection,
    status: ModelStatus,
    size: Option<u64>,
}

pub struct InferenceService {
    store: Arc<dyn InferenceStore>,
    keys: Arc<dyn Credentials>,
    runtime: Vec<Arc<dyn ModelRuntime>>,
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
        runtime: Vec<Arc<dyn ModelRuntime>>,
        remote: Arc<dyn RemoteModels>,
    ) -> anyhow::Result<Self> {
        let service = Self {
            store,
            keys,
            runtime,
            remote,
        };
        service.seed_models().await?;
        Ok(service)
    }

    async fn seed_models(&self) -> anyhow::Result<()> {
        let saved = self.store.library().await?;
        for (index, runtime) in self.runtime.iter().enumerate() {
            let model = runtime.name();
            if saved
                .iter()
                .any(|entry| entry.provider == Provider::Local && entry.model == model)
            {
                continue;
            }
            let revision = Uuid::now_v7();
            let selection = Selection {
                revision,
                provider: Provider::Local,
                endpoint: String::new(),
                model: model.into(),
                has_key: false,
            };
            self.store
                .add(
                    &Profile {
                        selection,
                        credential: None,
                    },
                    saved.is_empty() && index == 0,
                )
                .await?;
        }
        Ok(())
    }

    pub fn install(&self, name: &str) -> Result<(), InvalidSetting> {
        self.local(name)?.install();
        Ok(())
    }

    pub fn cancel_install(&self, name: &str) -> Result<(), InvalidSetting> {
        self.local(name)?.cancel();
        Ok(())
    }

    pub fn uninstall(&self, name: &str) -> anyhow::Result<()> {
        let runtime = self.local(name)?;
        if matches!(runtime.status(), ModelStatus::Downloading { .. }) {
            Err(InvalidSetting("Cancel the download first."))?;
        }

        runtime.uninstall()
    }

    pub async fn current(&self, chat: Option<ChatId>) -> anyhow::Result<Selection> {
        Ok(self.store.current(chat).await?.selection)
    }

    fn local(&self, name: &str) -> Result<&dyn ModelRuntime, InvalidSetting> {
        self.runtime
            .iter()
            .find(|r| r.name() == name)
            .map(Arc::as_ref)
            .ok_or(InvalidSetting("Unknown local model."))
    }

    pub async fn library(&self) -> anyhow::Result<Vec<LibraryItem>> {
        let mut items = Vec::new();
        for selection in self.store.library().await? {
            let (status, size) = if selection.provider == Provider::Local {
                let runtime = self.local(&selection.model)?;
                (runtime.status(), Some(runtime.size()))
            } else {
                (ModelStatus::Ready, None)
            };
            items.push(LibraryItem {
                selection,
                status,
                size,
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
        let target = self.store.profile(revision).await?.selection;
        if target.provider == Provider::Local {
            ensure!(
                matches!(self.local(&target.model)?.status(), ModelStatus::Ready),
                InvalidSetting("Install this model in Settings first.")
            );
        }
        self.store.choose(chat, expected, revision).await?;
        Ok(target)
    }

    pub async fn hide(&self, revision: Uuid) -> anyhow::Result<()> {
        ensure!(
            self.store.profile(revision).await?.selection.provider != Provider::Local,
            InvalidSetting("Only external endpoints can be hidden.")
        );
        self.store.hide(revision).await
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
        self.store.add(&profile, edit.make_default).await?;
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

        let credential = match edit.key {
            Some(key) => Some(self.store_key(&selection, key).await?),
            None if same_destination => previous.credential,
            None => None,
        };
        selection.has_key = credential.is_some();

        let profile = Profile {
            credential,
            selection: selection.clone(),
        };
        self.store
            .replace(revision, &profile, same_destination)
            .await?;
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

        let library = self.store.library().await?;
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
            .map_err(|_| InvalidSetting("Could not save this key to Keychain."))?;
        Ok(selection.revision)
    }
}

#[async_trait]
impl LlmProviderResolver for InferenceService {
    async fn resolve(&self, chat: ChatId) -> anyhow::Result<Arc<dyn LlmProvider>> {
        let profile = self.store.current(Some(chat)).await?;
        let settings = profile.selection;
        if settings.provider == Provider::Local {
            return self.local(&settings.model)?.provider();
        }

        let key = match profile.credential {
            Some(id) => Some(self.keys.load(id, &settings.endpoint).await?),
            None => None,
        };
        self.remote.provider(&settings, key)
    }
}
