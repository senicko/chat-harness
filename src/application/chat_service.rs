use std::sync::Arc;

use anyhow::Context;
use futures_util::StreamExt;
use tracing::Instrument;

use crate::domain::{
    llm::{ChatMessage, LlmProvider, Role},
    message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream, MessageId},
};

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("message {0} not found")]
    MessageNotFound(MessageId),

    #[error("{0}")]
    InvalidConversation(&'static str),

    #[error(transparent)]
    Unexpected(#[from] anyhow::Error),
}

/// Generates responses in the background and exposes their progress as event streams.
pub struct ChatService {
    llm_provider: Arc<dyn LlmProvider>,
    event_log: Arc<dyn MessageEventLog>,
}

impl ChatService {
    pub fn new(llm_provider: Arc<dyn LlmProvider>, event_log: Arc<dyn MessageEventLog>) -> Self {
        Self {
            llm_provider,
            event_log,
        }
    }

    /// Starts generating the next assistant message and returns its id.
    pub async fn submit(&self, messages: Vec<ChatMessage>) -> Result<MessageId, ChatError> {
        validate_conversation(&messages)?;

        let message_id = MessageId::now_v7();

        // Appended before returning so that the stream exists once the caller knows the id.
        self.event_log
            .append(message_id, &MessageEvent::Started)
            .await
            .context("failed to start generation")?;

        tokio::spawn(
            generate(
                Arc::clone(&self.llm_provider),
                Arc::clone(&self.event_log),
                message_id,
                messages,
            )
            .instrument(tracing::info_span!("generation", %message_id)),
        );

        Ok(message_id)
    }

    pub async fn events(
        &self,
        message_id: MessageId,
        after: Option<EntryId>,
    ) -> Result<MessageEventStream, ChatError> {
        if !self.event_log.exists(message_id).await? {
            return Err(ChatError::MessageNotFound(message_id));
        }

        Ok(self.event_log.read(message_id, after))
    }
}

fn validate_conversation(messages: &[ChatMessage]) -> Result<(), ChatError> {
    if messages.is_empty() {
        return Err(ChatError::InvalidConversation(
            "conversation must contain at least one message",
        ));
    }

    let alternates = messages.iter().enumerate().all(|(index, message)| {
        let expected = if index.is_multiple_of(2) {
            Role::User
        } else {
            Role::Assistant
        };

        message.role == expected
    });

    if !alternates || messages.len().is_multiple_of(2) {
        return Err(ChatError::InvalidConversation(
            "messages must alternate between user and assistant, starting and ending with user",
        ));
    }

    Ok(())
}

async fn generate(
    llm_provider: Arc<dyn LlmProvider>,
    event_log: Arc<dyn MessageEventLog>,
    message_id: MessageId,
    messages: Vec<ChatMessage>,
) {
    let result = stream_response(
        llm_provider.as_ref(),
        event_log.as_ref(),
        message_id,
        &messages,
    )
    .await;

    let event = match &result {
        Ok(()) => MessageEvent::Finished,
        Err(_) => MessageEvent::Failed,
    };

    if let Err(e) = event_log.append(message_id, &event).await {
        tracing::error!(error = format!("{e:#}"), "failed to close message stream");
    }

    match result {
        Ok(()) => tracing::info!("generation finished"),
        Err(e) => tracing::error!(error = format!("{e:#}"), "generation failed"),
    }
}

async fn stream_response(
    llm_provider: &dyn LlmProvider,
    event_log: &dyn MessageEventLog,
    message_id: MessageId,
    messages: &[ChatMessage],
) -> anyhow::Result<()> {
    let mut tokens = llm_provider.stream_chat(messages).await?;

    while let Some(token) = tokens.next().await {
        event_log
            .append(message_id, &MessageEvent::Delta(token?))
            .await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(roles: &[Role]) -> Vec<ChatMessage> {
        roles
            .iter()
            .map(|&role| ChatMessage {
                role,
                content: "hi".to_owned(),
            })
            .collect()
    }

    #[test]
    fn accepts_alternating_conversation_ending_with_user() {
        let messages = conversation(&[Role::User, Role::Assistant, Role::User]);
        assert!(validate_conversation(&messages).is_ok());
    }

    #[test]
    fn rejects_invalid_conversations() {
        let invalid = [
            vec![],
            vec![Role::Assistant],
            vec![Role::User, Role::Assistant],
            vec![Role::User, Role::User],
        ];

        for roles in invalid {
            let result = validate_conversation(&conversation(&roles));
            assert!(
                matches!(result, Err(ChatError::InvalidConversation(_))),
                "{roles:?}"
            );
        }
    }
}
