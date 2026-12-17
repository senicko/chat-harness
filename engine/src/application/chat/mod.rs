pub mod generation_coordinator;
mod history;
pub mod reply_writer;
pub mod tool_registry;
pub mod turn_runner;

use std::sync::Arc;

use anyhow::Context;

use self::generation_coordinator::GenerationCoordinator;
use super::ensure_chat;
use crate::domain::{
    chat::event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
    chat::{
        ArchivedChat, Chat, ChatDeletion, ChatId, ChatRepository, ChatSummary, Message, MessageId,
        MessageRepository, MessageStatus, Role, SendNow, StopRequest, Submission,
    },
    inference::SelectionConflict,
};

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("chat {0} not found")]
    ChatNotFound(ChatId),

    #[error("message {0} not found")]
    MessageNotFound(MessageId),

    #[error("chat {0} has a reply generating")]
    ChatBusy(ChatId),

    #[error("request id already used for a different message")]
    RequestConflict,

    #[error(transparent)]
    SelectionConflict(#[from] SelectionConflict),

    #[error(transparent)]
    Unexpected(anyhow::Error),
}

impl From<anyhow::Error> for ChatError {
    fn from(error: anyhow::Error) -> Self {
        match error.downcast::<SelectionConflict>() {
            Ok(conflict) => Self::SelectionConflict(conflict),
            Err(error) => Self::Unexpected(error),
        }
    }
}

/// Stores chats and generates replies in the background,
/// exposing their progress as event streams.
pub struct ChatService {
    chat_repository: Arc<dyn ChatRepository>,
    message_repository: Arc<dyn MessageRepository>,
    coordinator: Arc<GenerationCoordinator>,
    event_log: Arc<dyn MessageEventLog>,
}

impl ChatService {
    pub fn new(
        chat_repository: Arc<dyn ChatRepository>,
        message_repository: Arc<dyn MessageRepository>,
        coordinator: Arc<GenerationCoordinator>,
        event_log: Arc<dyn MessageEventLog>,
    ) -> Self {
        Self {
            chat_repository,
            message_repository,
            coordinator,
            event_log,
        }
    }

    /// Creates a chat that uses the saved model with the given revision.
    pub async fn create_chat(
        &self,
        title: String,
        revision: uuid::Uuid,
    ) -> Result<Chat, ChatError> {
        let chat = Chat {
            id: ChatId::now_v7(),
            title,
        };

        self.chat_repository.create(&chat, revision).await?;

        Ok(chat)
    }

    pub async fn list_chats(&self) -> Result<Vec<ChatSummary>, ChatError> {
        Ok(self.chat_repository.list_chats().await?)
    }

    pub async fn list_archived_chats(&self) -> Result<Vec<ArchivedChat>, ChatError> {
        Ok(self.chat_repository.list_archived().await?)
    }

    /// Hides a chat from the chat list. Replies already generating keep going.
    pub async fn archive_chat(&self, chat_id: ChatId) -> Result<(), ChatError> {
        self.set_archived(chat_id, true).await
    }

    /// Returns an archived chat to the chat list.
    pub async fn restore_chat(&self, chat_id: ChatId) -> Result<(), ChatError> {
        self.set_archived(chat_id, false).await
    }

    /// Deletes a chat for good. Fails while one of its replies is generating.
    pub async fn delete_chat(&self, chat_id: ChatId) -> Result<(), ChatError> {
        match self.chat_repository.delete(chat_id).await? {
            ChatDeletion::Deleted => Ok(()),
            ChatDeletion::NotFound => Err(ChatError::ChatNotFound(chat_id)),
            ChatDeletion::Busy => Err(ChatError::ChatBusy(chat_id)),
        }
    }

    pub async fn list_messages(&self, chat_id: ChatId) -> Result<Vec<Message>, ChatError> {
        self.ensure_chat_exists(chat_id).await?;

        Ok(self.message_repository.list(chat_id).await?)
    }

    /// Accepts a prompt even when the previous reply is still generating and reports whether it
    /// started a reply or was queued. A repeated request id returns the earlier prompt as a
    /// duplicate, or fails with RequestConflict when its content differs.
    pub async fn send(
        &self,
        chat_id: ChatId,
        content: String,
        client_request_id: uuid::Uuid,
        revision: uuid::Uuid,
    ) -> Result<Submission, ChatError> {
        self.ensure_chat_exists(chat_id).await?;

        let prompt = Message {
            id: MessageId::now_v7(),
            client_request_id: Some(client_request_id),
            chat_id,
            role: Role::User,
            content: content.clone(),
            reasoning: String::new(),
            parts: Vec::new(),
            status: MessageStatus::Queued,
        };

        let result = tokio::spawn(self.coordinator.clone().submit(prompt, revision))
            .await
            .context("submission task failed")??;

        if let Submission::Duplicate(previous) = &result
            && previous.content != content
        {
            return Err(ChatError::RequestConflict);
        }

        Ok(result)
    }

    /// Requests interruption of this reply without starting any queued work.
    pub fn stop(&self, chat_id: ChatId, reply_id: MessageId) -> StopRequest {
        self.coordinator.stop(chat_id, reply_id)
    }

    /// Interrupts only the observed reply or resumes an idle queue.
    pub async fn send_now(
        &self,
        chat_id: ChatId,
        queued_id: MessageId,
        expected: Option<MessageId>,
        revision: uuid::Uuid,
    ) -> Result<SendNow, ChatError> {
        self.ensure_chat_exists(chat_id).await?;

        Ok(tokio::spawn(
            self.coordinator
                .clone()
                .send_now(chat_id, queued_id, expected, revision),
        )
        .await
        .context("send now task failed")??)
    }

    /// Streams the events of a reply after the given entry, or from the start. Fails with
    /// MessageNotFound when the message is not in the chat or its stream has expired.
    pub async fn events(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
        after: Option<EntryId>,
    ) -> Result<MessageEventStream, ChatError> {
        let in_chat = self
            .message_repository
            .find(message_id)
            .await?
            .is_some_and(|message| message.chat_id == chat_id);

        if !in_chat || !self.event_log.exists(message_id).await? {
            return Err(ChatError::MessageNotFound(message_id));
        }

        Ok(self.event_log.read(message_id, after))
    }

    /// Fails replies left generating by a previous run and returns how many there were. Call
    /// before serving requests.
    pub async fn fail_interrupted_replies(&self) -> Result<u64, ChatError> {
        let reply_ids = self.message_repository.fail_all_generating().await?;

        for &reply_id in &reply_ids {
            self.event_log
                .append(reply_id, &MessageEvent::Failed)
                .await
                .with_context(|| format!("failed to close message stream {reply_id}"))?;
        }

        Ok(reply_ids.len() as u64)
    }

    async fn set_archived(&self, chat_id: ChatId, archived: bool) -> Result<(), ChatError> {
        if !self.chat_repository.set_archived(chat_id, archived).await? {
            return Err(ChatError::ChatNotFound(chat_id));
        }

        Ok(())
    }

    async fn ensure_chat_exists(&self, chat_id: ChatId) -> Result<(), ChatError> {
        ensure_chat(
            self.chat_repository.as_ref(),
            chat_id,
            ChatError::ChatNotFound,
        )
        .await
    }
}
