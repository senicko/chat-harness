use std::{collections::HashMap, sync::Arc};

use anyhow::Context;
use parking_lot::Mutex;
use tokio::sync::watch;
use tracing::Instrument;

use super::{
    reply_writer::ReplyWriter,
    turn_runner::{Interrupted, TurnRunner},
};
use crate::domain::{
    chat::event_log::{MessageEvent, MessageEventLog},
    chat::{
        ChatId, Message, MessageId, MessagePart, MessageRepository, MessageStatus, QueueAction,
        ReplyOutcome, SendNow, StopRequest, Submission, ToolStatus,
    },
    inference::llm::ChatMessage,
};

struct Control {
    signal: watch::Sender<bool>,
    requested: Option<QueueAction>,
}

type Stops = Arc<Mutex<HashMap<(ChatId, MessageId), Control>>>;

struct Reservation {
    chat_id: ChatId,
    id: MessageId,
    stop: watch::Receiver<bool>,
    stops: Stops,
}

impl Reservation {
    fn unregister(&self) -> Option<QueueAction> {
        self.stops
            .lock()
            .remove(&(self.chat_id, self.id))
            .and_then(|control| control.requested)
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.unregister();
    }
}

/// Each active reply has a stop signal independent of its stream subscribers.
pub struct GenerationCoordinator {
    messages: Arc<dyn MessageRepository>,
    events: Arc<dyn MessageEventLog>,
    runner: Arc<TurnRunner>,
    stops: Stops,
}

impl GenerationCoordinator {
    pub fn new(
        messages: Arc<dyn MessageRepository>,
        events: Arc<dyn MessageEventLog>,
        runner: Arc<TurnRunner>,
    ) -> Self {
        Self {
            messages,
            events,
            runner,
            stops: Stops::default(),
        }
    }

    /// Reserves a signal before a generating row can become visible to other requests.
    fn reserve(&self, chat_id: ChatId) -> Reservation {
        let id = MessageId::now_v7();
        let (signal, stop) = watch::channel(false);
        let control = Control {
            signal,
            requested: None,
        };

        self.stops.lock().insert((chat_id, id), control);

        Reservation {
            chat_id,
            id,
            stop,
            stops: self.stops.clone(),
        }
    }

    pub(super) async fn submit(
        self: Arc<Self>,
        prompt: Message,
        revision: uuid::Uuid,
    ) -> anyhow::Result<Submission> {
        let candidate = self.reserve(prompt.chat_id);
        let result = self
            .messages
            .submit(&prompt, candidate.id, revision)
            .await?;

        if let Submission::Started(_) = result {
            self.launch(prompt.chat_id, candidate).await?;
        }

        Ok(result)
    }

    /// The first accepted command determines whether the waiting batch will run.
    fn interrupt(&self, chat_id: ChatId, id: MessageId, action: QueueAction) -> bool {
        let mut stops = self.stops.lock();
        let Some(control) = stops.get_mut(&(chat_id, id)) else {
            return false;
        };

        if control.requested.is_some() {
            return false;
        }

        control.requested = Some(action);
        control.signal.send_replace(true);

        true
    }

    pub(super) fn stop(&self, chat_id: ChatId, id: MessageId) -> StopRequest {
        if self.interrupt(chat_id, id, QueueAction::Pause) {
            StopRequest::Accepted
        } else {
            StopRequest::Stale
        }
    }

    pub(super) async fn send_now(
        self: Arc<Self>,
        chat_id: ChatId,
        queued_id: MessageId,
        expected: Option<MessageId>,
        revision: uuid::Uuid,
    ) -> anyhow::Result<SendNow> {
        let candidate = self.reserve(chat_id);
        let result = self
            .messages
            .send_now(chat_id, queued_id, expected, candidate.id, revision)
            .await?;

        match &result {
            SendNow::Interrupt(id) => {
                if !self.interrupt(chat_id, *id, QueueAction::Advance) {
                    return Ok(SendNow::Stale);
                }
            }
            SendNow::Started(_) => self.launch(chat_id, candidate).await?,
            SendNow::Stale => {}
        }

        Ok(result)
    }

    async fn launch(self: Arc<Self>, chat_id: ChatId, first: Reservation) -> anyhow::Result<()> {
        self.start_stream(chat_id, first.id).await?;

        tokio::spawn(async move {
            if let Err(error) = self.run_chain(chat_id, first).await {
                tracing::error!(%chat_id, error = format!("{error:#}"), "generation chain stopped");
            }
        });

        Ok(())
    }

    async fn start_stream(&self, chat_id: ChatId, id: MessageId) -> anyhow::Result<()> {
        if let Err(error) = self.events.append(id, &MessageEvent::Started).await {
            self.finish(chat_id, id, &[], ReplyOutcome::Failed, MessageId::now_v7())
                .await?;
            return Err(error.context("failed to start reply stream"));
        }

        Ok(())
    }

    async fn run_chain(&self, chat_id: ChatId, mut active: Reservation) -> anyhow::Result<()> {
        loop {
            let id = active.id;
            let mut writer = ReplyWriter::new(id, self.events.as_ref());
            let result = self
                .run_turn(chat_id, &mut active, &mut writer)
                .instrument(tracing::info_span!("generation", message_id = %id))
                .await;

            let requested = active.unregister();
            let (outcome, event) = match (result, requested) {
                (Ok(()), None) => (ReplyOutcome::Completed, MessageEvent::Finished),
                (Err(error), Some(action)) if error.is::<Interrupted>() => {
                    writer.close_pending_tools(ToolStatus::Interrupted);
                    (ReplyOutcome::Interrupted(action), MessageEvent::Interrupted)
                }
                (Ok(()), Some(action)) => {
                    (ReplyOutcome::Interrupted(action), MessageEvent::Interrupted)
                }
                (Err(error), _) => {
                    tracing::error!(%id, error = format!("{error:#}"), "generation failed");
                    writer.close_pending_tools(ToolStatus::Failed);
                    (ReplyOutcome::Failed, MessageEvent::Failed)
                }
            };

            let next = self.reserve(chat_id);
            let finished = self
                .finish(chat_id, id, writer.parts(), outcome, next.id)
                .await;

            drop(active);

            let successor = match finished {
                Ok(successor) => successor,
                Err(error) => {
                    writer.close_pending_tools(ToolStatus::Failed);
                    self.abandon(chat_id, id, writer.parts()).await;

                    return Err(error.context("failed to save reply"));
                }
            };

            let started = if successor.is_some() {
                self.start_stream(chat_id, next.id).await
            } else {
                Ok(())
            };

            if let Err(error) = self.events.append(id, &event).await {
                tracing::error!(%id, error = format!("{error:#}"), "failed to close reply stream");
            }

            started?;

            if successor.is_none() {
                return Ok(());
            }

            active = next;
        }
    }

    /// Marks a reply that could not be saved as failed when it is still generating, and closes
    /// its stream with a failure.
    async fn abandon(&self, chat_id: ChatId, id: MessageId, parts: &[MessagePart]) {
        let failed = self
            .messages
            .finish_and_advance(
                chat_id,
                id,
                parts,
                ReplyOutcome::Failed,
                MessageId::now_v7(),
            )
            .await;

        if let Err(error) = failed {
            tracing::warn!(%id, error = format!("{error:#}"), "could not mark the reply failed");
        }

        if let Err(error) = self.events.append(id, &MessageEvent::Failed).await {
            tracing::error!(%id, error = format!("{error:#}"), "failed to close reply stream");
        }
    }

    /// Reconciles an uncertain commit using the reserved ID before retrying a transition.
    async fn finish(
        &self,
        chat_id: ChatId,
        id: MessageId,
        parts: &[MessagePart],
        outcome: ReplyOutcome,
        candidate: MessageId,
    ) -> anyhow::Result<Option<Message>> {
        let store = || {
            self.messages
                .finish_and_advance(chat_id, id, parts, outcome, candidate)
        };

        let error = match store().await {
            Ok(next) => return Ok(next),
            Err(error) => error,
        };

        tracing::warn!(%id, %error, "checking reply after unsuccessful finalization");

        let reply = self.messages.find(id).await?.context("missing reply")?;
        if reply.status == MessageStatus::Generating {
            return store().await;
        }

        if reply.status != outcome.status() {
            return Err(error);
        }

        self.messages.find(candidate).await
    }

    async fn run_turn(
        &self,
        chat_id: ChatId,
        active: &mut Reservation,
        writer: &mut ReplyWriter<'_>,
    ) -> anyhow::Result<()> {
        let mut history = self.messages.list(chat_id).await?;
        let boundary = history
            .iter()
            .position(|message| message.id == active.id)
            .context("missing active reply")?;
        history.truncate(boundary);

        let context = history
            .into_iter()
            .filter(|message| message.status == MessageStatus::Completed)
            .map(|message| ChatMessage {
                role: message.role,
                content: message.content,
            })
            .collect();

        self.runner
            .run(chat_id, context, writer, &mut active.stop)
            .await
    }
}
