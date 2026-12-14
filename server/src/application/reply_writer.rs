use crate::domain::{
    chat::{MessageId, MessagePart, ToolStatus},
    message_event_log::{MessageEvent, MessageEventLog},
};

pub struct ReplyWriter<'a> {
    reply_id: MessageId,
    log: &'a dyn MessageEventLog,
    parts: Vec<MessagePart>,
}

impl<'a> ReplyWriter<'a> {
    /// Starts an empty timeline for a single pending reply.
    pub fn new(reply_id: MessageId, log: &'a dyn MessageEventLog) -> Self {
        Self {
            reply_id,
            log,
            parts: Vec::new(),
        }
    }

    /// Records a reply fragment and publishes it for live readers.
    /// A tool completion must match the most recent running operation.
    pub async fn emit(&mut self, event: MessageEvent) -> anyhow::Result<()> {
        match &event {
            MessageEvent::Reasoning(text) => {
                if let Some(MessagePart::Reasoning { text: previous }) = self.parts.last_mut() {
                    previous.push_str(text);
                } else {
                    self.parts
                        .push(MessagePart::Reasoning { text: text.clone() });
                }
            }
            MessageEvent::Delta(text) => {
                if let Some(MessagePart::Text { text: previous }) = self.parts.last_mut() {
                    previous.push_str(text);
                } else {
                    self.parts.push(MessagePart::Text { text: text.clone() });
                }
            }
            MessageEvent::Tool(activity) => {
                if activity.status == ToolStatus::Running {
                    self.parts.push(MessagePart::Tool(activity.clone()));
                } else {
                    let Some(MessagePart::Tool(active)) = self.parts.last_mut() else {
                        anyhow::bail!("missing active tool");
                    };

                    anyhow::ensure!(
                        active.id == activity.id
                            && active.name == activity.name
                            && active.status == ToolStatus::Running,
                        "unexpected tool completion"
                    );

                    *active = activity.clone();
                }
            }
            _ => {
                anyhow::bail!("unexpected lifecycle event during generation");
            }
        }

        self.log.append(self.reply_id, &event).await?;
        Ok(())
    }

    /// Returns the timeline with adjacent fragments coalesced and one row per tool call.
    pub fn parts(&self) -> &[MessagePart] {
        &self.parts
    }

    /// Marks unfinished operations as failed when generation is interrupted.
    pub(super) fn fail_pending_tools(&mut self) {
        for part in &mut self.parts {
            if let MessagePart::Tool(activity) = part
                && activity.status == ToolStatus::Running
            {
                activity.status = ToolStatus::Failed;
            }
        }
    }
}
