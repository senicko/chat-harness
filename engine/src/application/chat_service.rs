use std::sync::Arc;

use anyhow::Context;

use super::generation_coordinator::GenerationCoordinator;
use crate::domain::{
    chat::{
        Chat, ChatId, ChatRepository, ChatSummary, Message, MessageId, MessageRepository,
        MessageStatus, SendNow, Submission,
    },
    llm::Role,
    message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
};

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("chat {0} not found")]
    ChatNotFound(ChatId),

    #[error("message {0} not found")]
    MessageNotFound(MessageId),

    #[error("request id already used for a different message")]
    RequestConflict,

    #[error(transparent)]
    Unexpected(#[from] anyhow::Error),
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

    pub async fn list_messages(&self, chat_id: ChatId) -> Result<Vec<Message>, ChatError> {
        self.ensure_chat_exists(chat_id).await?;

        Ok(self.message_repository.list(chat_id).await?)
    }

    /// Accepts a prompt even when the previous reply is still generating.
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
    pub fn stop(&self, chat_id: ChatId, reply_id: MessageId) -> bool {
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
    pub async fn fail_interrupted_replies(&self) -> Result<usize, ChatError> {
        let reply_ids = self.message_repository.fail_all_generating().await?;

        for &reply_id in &reply_ids {
            self.event_log
                .append(reply_id, &MessageEvent::Failed)
                .await
                .with_context(|| format!("failed to close message stream {reply_id}"))?;
        }

        Ok(reply_ids.len())
    }

    async fn ensure_chat_exists(&self, chat_id: ChatId) -> Result<(), ChatError> {
        match self.chat_repository.find_chat(chat_id).await? {
            Some(_) => Ok(()),
            None => Err(ChatError::ChatNotFound(chat_id)),
        }
    }
}
