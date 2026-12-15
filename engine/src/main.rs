use std::{path::Path, sync::Arc, time::Duration};

use anyhow::Context;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use engine::{
    application::{
        chat::ChatService,
        chat::generation_coordinator::GenerationCoordinator,
        chat::tool_registry::ToolRegistry,
        chat::turn_runner::TurnRunner,
        inference::InferenceService,
        knowledge::AttachmentService,
        knowledge::{
            indexing::{IndexingPorts, IndexingService},
            search::DocumentSearch,
        },
    },
    domain::inference::InferenceStore,
    infrastructure::{
        events::MemoryEventLog,
        files::{LocalFiles, PdfReader},
        inference::{ChatCompletionsClient, Keychain, LlamaServer},
        persistence::SqliteStore,
    },
    tools::{GetTimeTool, LookUpEntityTool, SearchDocumentsTool},
    transport::ipc::{self, Services},
};

const VECTOR_EXTENSION: &str = "sqlite-vector";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// How long background work may run once the engine stops.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(1);

fn main() -> anyhow::Result<()> {
    init_tracing();

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [flag, mode, data] = args.as_slice() else {
        anyhow::bail!("expected --transport stdio <data-directory>");
    };
    anyhow::ensure!(
        flag == "--transport" && mode == "stdio",
        "expected --transport stdio <data-directory>"
    );

    let runtime = tokio::runtime::Runtime::new()?;
    let result = runtime.block_on(desktop(data.as_ref()));

    runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);

    result
}

async fn desktop(data: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(data)?;

    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join("chat.lock"))?;
    lock.try_lock().context("another chat engine is running")?;

    let store = Arc::new(open_store(&data.join("chats.sqlite")).await?);
    let (local, _server) = LlamaServer::start(data, store.context_size().await?).await?;
    let services = wire(store, local).await?;

    recover(&services).await?;

    tokio::select! {
        result = ipc::serve(services) => result,
        signal = termination() => {
            tracing::info!("stopping on {}", signal?);
            Ok(())
        }
    }
}

/// Waits until the process is asked to stop and names the signal.
#[cfg(unix)]
async fn termination() -> anyhow::Result<&'static str> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut hangup = signal(SignalKind::hangup())?;

    Ok(tokio::select! {
        _ = terminate.recv() => "SIGTERM",
        _ = interrupt.recv() => "SIGINT",
        _ = hangup.recv() => "SIGHUP",
    })
}

/// Waits until the process is asked to stop and names the signal.
#[cfg(not(unix))]
async fn termination() -> anyhow::Result<&'static str> {
    tokio::signal::ctrl_c().await?;

    Ok("Ctrl+C")
}

/// Connects the services to the database, the model servers and each other.
async fn wire(store: Arc<SqliteStore>, local: Arc<LlamaServer>) -> anyhow::Result<Services> {
    let events = Arc::new(MemoryEventLog::default());
    let files = Arc::new(LocalFiles);
    let reader = Arc::new(PdfReader);

    let search = Arc::new(DocumentSearch::new(
        store.clone(),
        store.clone(),
        store.clone(),
        local.clone(),
    ));
    let zone = jiff::tz::TimeZone::system();
    let clock = GetTimeTool::new(zone.iana_name().unwrap_or("UTC"), jiff::Timestamp::now)?;
    let registry = ToolRegistry::new(vec![
        Arc::new(clock),
        Arc::new(SearchDocumentsTool::new(search.clone())),
        Arc::new(LookUpEntityTool::new(search)),
    ])?;

    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .build()?;
    let inference = Arc::new(
        InferenceService::initialize(
            store.clone(),
            Arc::new(Keychain),
            local.clone(),
            Arc::new(ChatCompletionsClient(client)),
        )
        .await?,
    );

    let runner = TurnRunner::new(inference.clone(), registry);
    let coordinator = Arc::new(GenerationCoordinator::new(
        store.clone(),
        events.clone(),
        Arc::new(runner),
    ));
    let attachments = AttachmentService::new(
        store.clone(),
        store.clone(),
        files.clone(),
        reader.clone(),
        store.clone(),
    );
    let indexing = IndexingService::start(IndexingPorts {
        chats: store.clone(),
        documents: store.clone(),
        files,
        indexes: store.clone(),
        reader,
        embedder: local,
        lexical: store.clone(),
        subjects: store.clone(),
        models: inference.clone(),
    });
    let chats = ChatService::new(store.clone(), store, coordinator, events);

    Ok(Services {
        chats: Arc::new(chats),
        inference,
        attachments: Arc::new(attachments),
        indexing: Arc::new(indexing),
    })
}

/// Fails the replies and indexes that a previous run left unfinished.
async fn recover(services: &Services) -> anyhow::Result<()> {
    let replies = services.chats.fail_interrupted_replies().await?;

    if replies > 0 {
        tracing::warn!(replies, "failed replies interrupted by the previous run");
    }

    let indexes = services.indexing.fail_interrupted().await?;

    if indexes > 0 {
        tracing::warn!(indexes, "failed indexes interrupted by the previous run");
    }

    Ok(())
}

/// Opens the database with vector search when the sqlite-vector library ships next to the engine.
async fn open_store(path: &Path) -> anyhow::Result<SqliteStore> {
    let extension = std::env::current_exe()?.with_file_name(VECTOR_EXTENSION);

    if extension.is_file() {
        return SqliteStore::open_with_vectors(path, &extension).await;
    }

    tracing::warn!("sqlite-vector is missing, so document search uses keywords only");

    SqliteStore::open(path).await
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
