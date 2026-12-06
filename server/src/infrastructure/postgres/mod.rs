mod chat_repository;
mod message_repository;

use anyhow::Context;
use sqlx::PgPool;

pub use self::{
    chat_repository::PostgresChatRepository, message_repository::PostgresMessageRepository,
};

pub async fn connect_to_postgres(url: &str) -> anyhow::Result<PgPool> {
    PgPool::connect(url)
        .await
        .context("failed to connect to postgres")
}
