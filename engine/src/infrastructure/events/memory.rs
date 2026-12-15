use crate::domain::{
    chat::MessageId,
    message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
};
use async_stream::try_stream;
use async_trait::async_trait;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::watch;

const RETENTION: Duration = Duration::from_secs(300);
const MAX_EVENTS: usize = 131072;

struct Log {
    entries: Mutex<Vec<MessageEvent>>,
    changed: watch::Sender<()>,
    expires: std::sync::OnceLock<Instant>,
}

#[derive(Default)]
pub struct MemoryEventLog {
    logs: Mutex<HashMap<MessageId, Arc<Log>>>,
}

impl MemoryEventLog {
    fn get(&self, id: MessageId) -> Option<Arc<Log>> {
        let mut logs = self.logs.lock().unwrap();
        logs.retain(|_, log| log.expires.get().is_none_or(|t| *t > Instant::now()));
        logs.get(&id).cloned()
    }
}

#[async_trait]
impl MessageEventLog for MemoryEventLog {
    async fn append(&self, id: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId> {
        let mut logs = self.logs.lock().unwrap();
        logs.retain(|_, log| log.expires.get().is_none_or(|t| *t > Instant::now()));
        let log = logs.entry(id).or_insert_with(|| {
            Arc::new(Log {
                entries: Mutex::default(),
                changed: watch::channel(()).0,
                expires: Default::default(),
            })
        });
        let mut entries = log.entries.lock().unwrap();
        anyhow::ensure!(
            entries.len() < MAX_EVENTS || event.is_terminal(),
            "reply event limit reached"
        );
        entries.push(event.clone());
        let entry = entries.len().to_string();
        drop(entries);
        log.changed.send_replace(());
        if event.is_terminal() {
            log.expires.get_or_init(|| Instant::now() + RETENTION);
        }
        Ok(entry)
    }

    async fn exists(&self, id: MessageId) -> anyhow::Result<bool> {
        Ok(self.get(id).is_some())
    }

    fn read(&self, id: MessageId, after: Option<EntryId>) -> MessageEventStream {
        let log = self.get(id);
        Box::pin(try_stream! {
            let Some(log) = log else {
                return;
            };
            let mut cursor = after.as_deref().unwrap_or("0").parse::<usize>()?;
            let mut changed = log.changed.subscribe();

            loop {
                let (next, done) = {
                    let entries = log.entries.lock().unwrap();
                    (entries.get(cursor).cloned(), entries.last().is_some_and(MessageEvent::is_terminal))
                };

                if let Some(event) = next {
                    cursor += 1;
                    let terminal = event.is_terminal();
                    yield (cursor.to_string(), event);
                    if terminal {
                        break;
                    }
                } else if done || changed.changed().await.is_err() {
                    break;
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;

    #[tokio::test]
    async fn subscribers_move_from_replay_to_live_delivery_and_terminal_logs_expire() {
        let events = MemoryEventLog::default();
        let id = MessageId::now_v7();
        let start = events.append(id, &MessageEvent::Started).await.unwrap();
        let mut first = events.read(id, None);
        let mut second = events.read(id, Some(start));
        assert_eq!(
            first.next().await.unwrap().unwrap().1,
            MessageEvent::Started
        );
        let delta = MessageEvent::Delta("text".into());
        let (a, b, _) = tokio::join!(first.next(), second.next(), events.append(id, &delta));
        assert_eq!(a.unwrap().unwrap().1, delta);
        assert_eq!(b.unwrap().unwrap().1, delta);
        events.append(id, &MessageEvent::Finished).await.unwrap();
        assert_eq!(
            first.next().await.unwrap().unwrap().1,
            MessageEvent::Finished
        );
        assert!(first.next().await.is_none());
        assert!(events.exists(id).await.unwrap());

        drop(first);
        drop(second);
        let mut logs = events.logs.lock().unwrap();
        let log = Arc::get_mut(logs.get_mut(&id).unwrap()).unwrap();
        *log.expires.get_mut().unwrap() = Instant::now() - Duration::from_secs(1);
        drop(logs);
        assert!(events.get(id).is_none());
    }
}
