use std::{path::Path, sync::Arc};

use anyhow::Context;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use engine::{
    application::{
        chat_service::ChatService, generation_coordinator::GenerationCoordinator,
        inference::InferenceService, tool_registry::ToolRegistry, turn_runner::TurnRunner,
    },
    infrastructure::{
        events::MemoryEventLog,
        inference::{ChatCompletionsClient, Keychain, catalog},
        persistence::SqliteStore,
    },
    tools::GetTimeTool,
    transport::ipc,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [flag, mode, data] if flag == "--transport" && mode == "stdio" => {
            desktop(data.as_ref()).await
        }
        _ => anyhow::bail!("expected --transport stdio <data-directory>"),
    }
}

async fn desktop(data: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(data)?;
    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join("chat.lock"))?;
    lock.try_lock().context("another chat engine is running")?;
    let store = Arc::new(SqliteStore::open(&data.join("chats.sqlite")).await?);
    let events = Arc::new(MemoryEventLog::default());

    let zone = jiff::tz::TimeZone::system();
    let clock = GetTimeTool::new(zone.iana_name().unwrap_or("UTC"), jiff::Timestamp::now)?;
    let registry = ToolRegistry::new(vec![Arc::new(clock)])?;

    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let settings = Arc::new(
        InferenceService::initialize(
            store.clone(),
            Arc::new(Keychain),
            catalog(data),
            Arc::new(ChatCompletionsClient(client)),
        )
        .await?,
    );

    let runner = TurnRunner::with_resolver(settings.clone(), registry);
    let coordinator = Arc::new(GenerationCoordinator::new(
        store.clone(),
        events.clone(),
        Arc::new(runner),
    ));
    let chats = ChatService::new(store.clone(), store, coordinator, events);
    let interrupted = chats.fail_interrupted_replies().await?;
    if interrupted > 0 {
        tracing::warn!(
            interrupted,
            "failed replies interrupted by the previous run"
        );
    }

    ipc::serve(Arc::new(chats), settings).await
}

fn init_tracing() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| format!("{}=debug", env!("CARGO_CRATE_NAME")).into()),
        )
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .init();
}
