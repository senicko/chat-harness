use std::path::Path;

use engine::{
    domain::inference::{InferenceStore, Profile, Provider, Selection},
    infrastructure::persistence::SqliteStore,
};
use uuid::Uuid;

pub const REVISION: Uuid = Uuid::from_u128(1);

pub async fn store() -> SqliteStore {
    let store = SqliteStore::open(Path::new(":memory:")).await.unwrap();
    let profile = Profile {
        selection: Selection {
            revision: REVISION,
            provider: Provider::Local,
            endpoint: String::new(),
            model: "test".into(),
            has_key: false,
        },
        credential: None,
    };
    store.add(&profile, true).await.unwrap();
    store
}
