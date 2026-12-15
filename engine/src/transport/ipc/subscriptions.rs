use futures_util::StreamExt;
use serde_json::json;
use tokio::sync::oneshot;

use super::{Server, protocol::result};
use crate::{domain::message_event_log::MessageEventStream, transport::wire::event_data};

impl Server {
    pub(super) async fn subscribe(
        &self,
        request_id: &str,
        subscription_id: String,
        mut stream: MessageEventStream,
    ) -> anyhow::Result<()> {
        let (cancel, mut cancelled) = oneshot::channel();
        {
            let mut subscriptions = self.subscriptions.lock().unwrap();
            anyhow::ensure!(
                subscriptions.len() < 128 && !subscriptions.contains_key(&subscription_id),
                "invalid subscription"
            );
            subscriptions.insert(subscription_id.clone(), cancel);
        }
        self.output.send(result(request_id, json!({}))).await?;
        let out = self.output.clone();
        let subs = self.subscriptions.clone();
        tokio::spawn(async move {
            loop {
                let next = tokio::select! {
                    _ = &mut cancelled => return,
                    event = stream.next() => event,
                };
                let Some(Ok((entry, event))) = next else {
                    break;
                };
                let terminal = event.is_terminal();
                let (name, data) = event_data(event);
                let frame = json!({
                    "type":"event", "subscriptionId":subscription_id,
                    "event":name, "entryId":entry, "data":data
                });
                if tokio::time::timeout(std::time::Duration::from_secs(2), out.send(frame))
                    .await
                    .is_err()
                {
                    break;
                }
                if terminal {
                    subs.lock().unwrap().remove(&subscription_id);
                    return;
                }
            }
            subs.lock().unwrap().remove(&subscription_id);
            let disconnected = json!({
                "type":"event", "subscriptionId":subscription_id, "event":"disconnected"
            });
            let _ = out.send(disconnected).await;
        });
        Ok(())
    }
}
