pub mod chat;
pub mod inference;
pub mod knowledge;

use crate::domain::chat::{ChatId, ChatRepository};

/// Fails with the error made from the id unless the chat exists.
async fn ensure_chat<E: From<anyhow::Error>>(
    chats: &dyn ChatRepository,
    id: ChatId,
    missing: fn(ChatId) -> E,
) -> Result<(), E> {
    if chats.find_chat(id).await?.is_none() {
        return Err(missing(id));
    }

    Ok(())
}
