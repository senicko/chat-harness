#![allow(dead_code)]

use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use engine::{
    domain::{
        chat::ChatId,
        inference::llm::LlmProvider,
        inference::{ChatModel, ChatModels, InferenceStore, Profile, Provider, Selection},
    },
    infrastructure::persistence::SqliteStore,
};
use uuid::Uuid;

pub const REVISION: Uuid = Uuid::from_u128(1);

pub async fn store() -> SqliteStore {
    with_profile(SqliteStore::open(Path::new(":memory:")).await.unwrap()).await
}

/// Adds the default model profile that new chats are created with.
pub async fn with_profile(store: SqliteStore) -> SqliteStore {
    let profile = Profile {
        selection: Selection {
            revision: REVISION,
            provider: Provider::Local,
            endpoint: String::new(),
            model: "test".into(),
            has_key: false,
        },
        credential: None,
        connection: None,
    };
    store.add(&profile, true).await.unwrap();
    store
}

struct FixedModel(Arc<dyn LlmProvider>);

#[async_trait]
impl ChatModels for FixedModel {
    async fn resolve(&self, _: ChatId) -> anyhow::Result<ChatModel> {
        Ok(ChatModel {
            revision: Uuid::nil(),
            name: "test".into(),
            provider: self.0.clone(),
            thinking: Default::default(),
            context_window: None,
        })
    }
}

/// Resolves every chat to the same provider.
pub fn fixed(provider: Arc<dyn LlmProvider>) -> Arc<dyn ChatModels> {
    Arc::new(FixedModel(provider))
}
