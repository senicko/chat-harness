use std::sync::Arc;

use anyhow::Context;
use futures_util::StreamExt;
use tracing::Instrument;

use crate::domain::{
    chat::{
        Chat, ChatId, ChatRepository, ChatSummary, InsertExchangeError, Message, MessageId,
        MessageRepository, MessageStatus,
    },
    llm::{ChatMessage, LlmProvider, ReplyChunk, Role},
    message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
};

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("chat {0} not found")]
    ChatNotFound(ChatId),

    #[error("message {0} not found")]
    MessageNotFound(MessageId),

    #[error("chat already has a reply in progress")]
    ReplyInProgress,

    #[error(transparent)]
    Unexpected(#[from] anyhow::Error),
}

impl From<InsertExchangeError> for ChatError {
    fn from(error: InsertExchangeError) -> Self {
        match error {
            InsertExchangeError::ReplyInProgress => Self::ReplyInProgress,
            InsertExchangeError::Unexpected(e) => Self::Unexpected(e),
        }
    }
}

/// Stores chats and generates replies in the background,
/// exposing their progress as event streams.
pub struct ChatService {
    chat_repository: Arc<dyn ChatRepository>,
    message_repository: Arc<dyn MessageRepository>,
    llm_provider: Arc<dyn LlmProvider>,
    event_log: Arc<dyn MessageEventLog>,
}

impl ChatService {
    pub fn new(
        chat_repository: Arc<dyn ChatRepository>,
        message_repository: Arc<dyn MessageRepository>,
        llm_provider: Arc<dyn LlmProvider>,
        event_log: Arc<dyn MessageEventLog>,
    ) -> Self {
        Self {
            chat_repository,
            message_repository,
            llm_provider,
            event_log,
        }
    }

    pub async fn create_chat(&self, title: String) -> Result<Chat, ChatError> {
        let chat = Chat {
            id: ChatId::now_v7(),
            title,
        };

        self.chat_repository.create(&chat).await?;

        Ok(chat)
    }

    pub async fn list_chats(&self) -> Result<Vec<ChatSummary>, ChatError> {
        Ok(self.chat_repository.list().await?)
    }

    pub async fn list_messages(&self, chat_id: ChatId) -> Result<Vec<Message>, ChatError> {
        self.ensure_chat_exists(chat_id).await?;

        Ok(self.message_repository.list(chat_id).await?)
    }

    /// Stores the user message and starts generating the reply to it. Returns the reply, whose
    /// events can be read while it is generating.
    pub async fn send(&self, chat_id: ChatId, content: String) -> Result<Message, ChatError> {
        self.ensure_chat_exists(chat_id).await?;

        let history = self.message_repository.list(chat_id).await?;

        let prompt = Message {
            id: MessageId::now_v7(),
            chat_id,
            role: Role::User,
            content,
            reasoning: String::new(),
            status: MessageStatus::Completed,
        };

        let reply = Message {
            id: MessageId::now_v7(),
            chat_id,
            role: Role::Assistant,
            content: String::new(), // As the message is not generated yet, keep the reply content empty
            reasoning: String::new(),
            status: MessageStatus::Generating,
        };

        self.message_repository
            .insert_exchange(&prompt, &reply)
            .await?;

        // Appended before returning so that the stream exists once the caller knows the id.
        if let Err(e) = self
            .event_log
            .append(reply.id, &MessageEvent::Started)
            .await
        {
            if let Err(e) = self.message_repository.fail(reply.id).await {
                tracing::error!(error = format!("{e:#}"), "failed to fail reply");
            }

            return Err(e.context("failed to start generation").into());
        }

        let context = history
            .into_iter()
            .chain([prompt])
            .filter(|message| message.status == MessageStatus::Completed)
            .map(|message| ChatMessage {
                role: message.role,
                content: message.content,
            })
            .collect();

        tokio::spawn(
            generate(
                Arc::clone(&self.llm_provider),
                Arc::clone(&self.event_log),
                Arc::clone(&self.message_repository),
                reply.id,
                context,
            )
            .instrument(tracing::info_span!("generation", message_id = %reply.id)),
        );

        Ok(reply)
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
        match self.chat_repository.find(chat_id).await? {
            Some(_) => Ok(()),
            None => Err(ChatError::ChatNotFound(chat_id)),
        }
    }
}

async fn generate(
    llm_provider: Arc<dyn LlmProvider>,
    event_log: Arc<dyn MessageEventLog>,
    message_repository: Arc<dyn MessageRepository>,
    reply_id: MessageId,
    context: Vec<ChatMessage>,
) {
    let result = stream_reply(
        llm_provider.as_ref(),
        event_log.as_ref(),
        reply_id,
        &context,
    )
    .await;

    // Stored before the terminal event so that the reply is complete once readers see it end.
    let stored = match &result {
        Ok(reply) => {
            message_repository
                .complete(reply_id, &reply.content, &reply.reasoning)
                .await
        }
        Err(_) => message_repository.fail(reply_id).await,
    };

    let event = match (&result, &stored) {
        (Ok(_), Ok(())) => MessageEvent::Finished,
        _ => MessageEvent::Failed,
    };

    if let Err(e) = stored {
        tracing::error!(error = format!("{e:#}"), "failed to store reply");
    }

    if let Err(e) = event_log.append(reply_id, &event).await {
        tracing::error!(error = format!("{e:#}"), "failed to close message stream");
    }

    match result {
        Ok(_) => tracing::info!("generation finished"),
        Err(e) => tracing::error!(error = format!("{e:#}"), "generation failed"),
    }
}

#[derive(Default)]
struct GeneratedReply {
    content: String,
    reasoning: String,
}

async fn stream_reply(
    llm_provider: &dyn LlmProvider,
    event_log: &dyn MessageEventLog,
    reply_id: MessageId,
    context: &[ChatMessage],
) -> anyhow::Result<GeneratedReply> {
    let mut chunks = llm_provider.stream_chat(context).await?;
    let mut reply = GeneratedReply::default();

    while let Some(chunk) = chunks.next().await {
        let event = match chunk? {
            ReplyChunk::Reasoning(text) => {
                reply.reasoning.push_str(&text);
                MessageEvent::Reasoning(text)
            }
            ReplyChunk::Content(text) => {
                reply.content.push_str(&text);
                MessageEvent::Delta(text)
            }
        };

        event_log.append(reply_id, &event).await?;
    }

    Ok(reply)
}
