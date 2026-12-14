use crate::domain::inference::Credentials;
use async_trait::async_trait;
use uuid::Uuid;

pub struct Keychain;

#[cfg(target_os = "macos")]
const SERVICE: &str = "dev.engine.chat.inference";

#[async_trait]
impl Credentials for Keychain {
    async fn store(&self, id: Uuid, endpoint: &str, key: String) -> anyhow::Result<()> {
        #[cfg(target_os = "macos")]
        {
            let account = format!("{id}:{endpoint}");
            tokio::task::spawn_blocking(move || {
                security_framework::passwords::set_generic_password(
                    SERVICE,
                    &account,
                    key.as_bytes(),
                )
            })
            .await??;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (id, endpoint, key);
            anyhow::bail!("Keychain unavailable")
        }
    }

    async fn load(&self, id: Uuid, endpoint: &str) -> anyhow::Result<String> {
        #[cfg(target_os = "macos")]
        {
            let account = format!("{id}:{endpoint}");
            let bytes = tokio::task::spawn_blocking(move || {
                security_framework::passwords::get_generic_password(SERVICE, &account)
            })
            .await??;
            Ok(String::from_utf8(bytes)?)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (id, endpoint);
            anyhow::bail!("Keychain unavailable")
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "uses a temporary entry in the login Keychain"]
    async fn keychain_credentials_are_bound_to_the_exact_endpoint() {
        let id = Uuid::now_v7();
        let endpoint = "https://example.invalid/chat";
        let key = "synthetic-key-for-desktop-test";
        Keychain.store(id, endpoint, key.into()).await.unwrap();

        let retrieved = Keychain.load(id, endpoint).await;
        let wrong = Keychain.load(id, "https://another.invalid/chat").await;
        security_framework::passwords::delete_generic_password(
            SERVICE,
            &format!("{id}:{endpoint}"),
        )
        .unwrap();

        assert_eq!(retrieved.unwrap(), key);
        assert!(wrong.is_err());
    }
}
