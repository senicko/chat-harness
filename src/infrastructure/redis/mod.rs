mod message_event_log;

use anyhow::Context;
use redis::{Client, aio::ConnectionManager};

pub use self::message_event_log::RedisMessageEventLog;

#[derive(Clone)]
pub struct RedisConnection {
    client: Client,
    connection: ConnectionManager,
}

pub async fn connect_to_redis(url: &str) -> anyhow::Result<RedisConnection> {
    let client = Client::open(url).context("invalid redis url")?;

    let connection = client
        .get_connection_manager()
        .await
        .context("failed to connect to redis")?;

    Ok(RedisConnection { client, connection })
}
