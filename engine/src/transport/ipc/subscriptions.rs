use std::time::Duration;

use futures_util::StreamExt;
use serde_json::json;
use tokio::sync::oneshot;

use super::{Server, Subscriptions, fits, protocol::result};
use crate::{
    domain::chat::event_log::MessageEventStream,
    transport::wire::{Frame, event_data},
};

const MAX_SUBSCRIPTIONS: usize = 128;
const SEND_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum SubscriptionError {
    #[error("Too many open subscriptions.")]
    Limit,

    #[error("The subscription id is already in use.")]
    Duplicate,
}

impl Server {
    /// Forwards the events of a reply stream as frames until a terminal event or cancellation.
    /// Any other end of the stream is reported as a disconnect.
    pub(super) async fn subscribe(
        &self,
        request_id: &str,
        subscription_id: String,
        mut stream: MessageEventStream,
    ) -> anyhow::Result<()> {
        let (cancel, mut cancelled) = oneshot::channel();

        register(&self.subscriptions, subscription_id.clone(), cancel)?;
        self.output.send(result(request_id, json!({}))).await?;

        let out = self.output.clone();
        let subs = self.subscriptions.clone();

        tokio::spawn(async move {
            loop {
                let next = tokio::select! {
                    _ = &mut cancelled => return,
                    event = stream.next() => event,
                };

                let (entry, event) = match next {
                    Some(Ok(item)) => item,
                    Some(Err(error)) => {
                        tracing::warn!(subscription = %subscription_id, "reply stream failed: {error:#}");
                        break;
                    }
                    None => break,
                };

                let terminal = event.is_terminal();
                let (name, data) = event_data(event);
                let frame = Frame::Event {
                    subscription_id: subscription_id.clone(),
                    event: name,
                    entry_id: Some(entry.clone()),
                    data: Some(data),
                };

                if !fits(&frame) {
                    tracing::warn!(subscription = %subscription_id, entry, "event exceeds the frame limit");
                    break;
                }

                if tokio::time::timeout(SEND_TIMEOUT, out.send(frame))
                    .await
                    .is_err()
                {
                    break;
                }

                if terminal {
                    subs.lock().remove(&subscription_id);
                    return;
                }
            }

            subs.lock().remove(&subscription_id);

            let _ = out.send(Frame::disconnected(subscription_id)).await;
        });

        Ok(())
    }
}

/// Records an open subscription under a new id while fewer than the maximum are open.
fn register(
    subscriptions: &Subscriptions,
    id: String,
    cancel: oneshot::Sender<()>,
) -> Result<(), SubscriptionError> {
    let mut subscriptions = subscriptions.lock();

    if subscriptions.contains_key(&id) {
        return Err(SubscriptionError::Duplicate);
    }

    if subscriptions.len() >= MAX_SUBSCRIPTIONS {
        return Err(SubscriptionError::Limit);
    }

    subscriptions.insert(id, cancel);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_open_subscriptions_are_limited() {
        let subscriptions = Subscriptions::default();
        let open = |id: &str| register(&subscriptions, id.into(), oneshot::channel().0);

        assert_eq!(open("a"), Ok(()));
        assert_eq!(open("a"), Err(SubscriptionError::Duplicate));

        for index in 1..MAX_SUBSCRIPTIONS {
            assert_eq!(open(&index.to_string()), Ok(()));
        }

        assert_eq!(open("last"), Err(SubscriptionError::Limit));
    }
}
