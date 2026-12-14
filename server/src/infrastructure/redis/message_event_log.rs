use std::time::Duration;

use anyhow::{Context, anyhow};
use async_stream::try_stream;
use async_trait::async_trait;
use redis::{
    AsyncCommands, AsyncConnectionConfig,
    streams::{StreamId, StreamReadOptions, StreamReadReply},
};

use crate::domain::{
    chat::{MessageId, ToolActivity, ToolStatus},
    message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
};

use super::RedisConnection;

/// How long a read waits for new events before checking that the stream still exists.
const BLOCK_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a read waits for the reply from redis. Doubled so the reply to a read that blocked
/// for the full timeout still arrives in time, despite network latency and scheduling delays.
const RESPONSE_TIMEOUT: Duration = BLOCK_TIMEOUT.saturating_mul(2);

/// Maximum number of events returned by a single read.
const READ_BATCH_SIZE: usize = 100;

/// Stream lifetime after the last event of a generation in progress.
const ACTIVE_TTL_SECONDS: i64 = 60 * 60;

/// Stream lifetime after a terminal event.
const FINISHED_TTL_SECONDS: i64 = 5 * 60;

pub struct RedisMessageEventLog {
    redis: RedisConnection,
}

impl RedisMessageEventLog {
    pub fn new(redis: RedisConnection) -> Self {
        Self { redis }
    }
}

#[async_trait]
impl MessageEventLog for RedisMessageEventLog {
    async fn append(&self, message_id: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId> {
        let key = format_stream_key(message_id);

        let ttl = if event.is_terminal() {
            FINISHED_TTL_SECONDS
        } else {
            ACTIVE_TTL_SECONDS
        };

        let mut connection = self.redis.connection.clone();

        let (entry_id,): (EntryId,) = redis::pipe()
            .atomic()
            .xadd(&key, "*", &encode_stream_event(event))
            .expire(&key, ttl)
            .ignore()
            .query_async(&mut connection)
            .await
            .context("failed to append to redis stream")?;

        Ok(entry_id)
    }

    async fn exists(&self, message_id: MessageId) -> anyhow::Result<bool> {
        let mut connection = self.redis.connection.clone();

        connection
            .exists(format_stream_key(message_id))
            .await
            .context("failed to check redis stream")
    }

    /// Reads after the supplied cursor on a dedicated blocking connection until expiry or closure.
    fn read(&self, message_id: MessageId, after: Option<EntryId>) -> MessageEventStream {
        let client = self.redis.client.clone();
        let key = format_stream_key(message_id);
        let mut cursor = after.unwrap_or_else(|| "0".to_owned());

        let stream = try_stream! {
            let config = AsyncConnectionConfig::new().set_response_timeout(Some(RESPONSE_TIMEOUT));

            let mut connection = client
                .get_multiplexed_async_connection_with_config(&config)
                .await
                .context("failed to connect to redis")?;

            let options = StreamReadOptions::default()
                .count(READ_BATCH_SIZE)
                .block(BLOCK_TIMEOUT.as_millis() as usize);

            'read: loop {
                let exists: bool = connection
                    .exists(&key)
                    .await
                    .context("failed to check redis stream")?;

                if !exists {
                    break;
                }

                let reply: Option<StreamReadReply> = connection
                    .xread_options(&[&key], &[&cursor], &options)
                    .await
                    .context("failed to read redis stream")?;

                let Some(reply) = reply else {
                    continue;
                };

                for entry in reply.keys.into_iter().flat_map(|key| key.ids) {
                    let event = decode_stream_event(&entry)?;
                    let is_terminal = event.is_terminal();
                    cursor = entry.id.clone();

                    yield (entry.id, event);

                    if is_terminal {
                        break 'read;
                    }
                }
            }
        };

        Box::pin(stream)
    }
}

fn format_stream_key(message_id: MessageId) -> String {
    format!("message:{message_id}:events")
}

/// Encodes the public event fields for a single Redis stream entry.
fn encode_stream_event(event: &MessageEvent) -> Vec<(&'static str, &str)> {
    match event {
        MessageEvent::Started => vec![("type", "started")],
        MessageEvent::Reasoning(text) => vec![("type", "reasoning"), ("text", text)],
        MessageEvent::Delta(text) => vec![("type", "delta"), ("text", text)],
        MessageEvent::Tool(activity) => {
            let status = match activity.status {
                ToolStatus::Running => "running",
                ToolStatus::Completed => "completed",
                ToolStatus::Interrupted => "interrupted",
                ToolStatus::Failed => "failed",
            };

            let mut fields = vec![
                ("type", "tool"),
                ("id", activity.id.as_str()),
                ("name", activity.name.as_str()),
                ("status", status),
            ];

            if let Some(result) = &activity.result {
                fields.push(("result", result.as_str()));
            }

            fields
        }
        MessageEvent::Interrupted => vec![("type", "interrupted")],
        MessageEvent::Finished => vec![("type", "finished")],
        MessageEvent::Failed => vec![("type", "failed")],
    }
}

/// Decodes a stored event, including older tool entries without a display result.
fn decode_stream_event(entry: &StreamId) -> anyhow::Result<MessageEvent> {
    let kind: String = entry.get("type").context("stream entry has no type")?;

    match kind.as_str() {
        "started" => Ok(MessageEvent::Started),
        "reasoning" => Ok(MessageEvent::Reasoning(
            entry.get("text").context("reasoning entry has no text")?,
        )),
        "delta" => Ok(MessageEvent::Delta(
            entry.get("text").context("delta entry has no text")?,
        )),
        "tool" => {
            let status: String = entry.get("status").context("tool entry has no status")?;

            Ok(MessageEvent::Tool(ToolActivity {
                result: entry.get("result"),
                id: entry.get("id").context("tool entry has no id")?,
                name: entry.get("name").context("tool entry has no name")?,
                status: match status.as_str() {
                    "running" => ToolStatus::Running,
                    "completed" => ToolStatus::Completed,
                    "interrupted" => ToolStatus::Interrupted,
                    "failed" => ToolStatus::Failed,
                    _ => return Err(anyhow!("invalid tool status")),
                },
            }))
        }
        "finished" => Ok(MessageEvent::Finished),
        "interrupted" => Ok(MessageEvent::Interrupted),
        "failed" => Ok(MessageEvent::Failed),
        other => Err(anyhow!("unknown stream entry type: {other}")),
    }
}
