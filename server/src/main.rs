use std::sync::Arc;

use anyhow::Context;
use tokio::signal;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use sse::{
    application::{
        chat_service::ChatService, generation_coordinator::GenerationCoordinator,
        tool_registry::ToolRegistry, turn_runner::TurnRunner,
    },
    config::Config,
    http::{self, AppState},
    infrastructure::{
        clock::GetTimeTool,
        llama::LlamaLlmProvider,
        postgres::{PostgresChatRepository, PostgresMessageRepository, connect_to_postgres},
        redis::{RedisMessageEventLog, connect_to_redis},
    },
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();

    let config = Config::from_env()?;

    let llm_provider = Arc::new(LlamaLlmProvider::new(
        reqwest::Client::new(),
        config.llm_url,
        config.llm_model,
    ));

    let redis = connect_to_redis(&config.redis_url).await?;
    let postgres = connect_to_postgres(&config.database_url).await?;

    let event_log = Arc::new(RedisMessageEventLog::new(redis));
    let chat_repository = Arc::new(PostgresChatRepository::new(postgres.clone()));
    let message_repository = Arc::new(PostgresMessageRepository::new(postgres));

    let clock = GetTimeTool::new(&config.default_time_zone, jiff::Timestamp::now)
        .context("invalid DEFAULT_TIME_ZONE")?;
    let registry = ToolRegistry::new(vec![Arc::new(clock)])?;
    let runner = Arc::new(TurnRunner::new(llm_provider, registry));

    let coordinator = Arc::new(GenerationCoordinator::new(
        message_repository.clone(),
        event_log.clone(),
        runner,
    ));
    let chat_service =
        ChatService::new(chat_repository, message_repository, coordinator, event_log);

    let interrupted = chat_service.fail_interrupted_replies().await?;
    if interrupted > 0 {
        tracing::warn!(
            interrupted,
            "failed replies interrupted by the previous run"
        );
    }

    let state = AppState {
        chat_service: Arc::new(chat_service),
    };

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind {addr}"))?;

    tracing::debug!("listening on {addr}");

    axum::serve(listener, http::router(state, config.cors_allowed_origins))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("failed to serve")?;

    Ok(())
}

fn init_tracing() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                format!("{}=debug,tower_http=debug", env!("CARGO_CRATE_NAME")).into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to register ctrl+c handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("shutdown signal received");
}
