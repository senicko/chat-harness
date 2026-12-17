mod catalog;
mod downloads;
mod embedding;
mod process;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

use anyhow::{Context, bail, ensure};
use async_trait::async_trait;
use parking_lot::Mutex;
use reqwest::{Client, RequestBuilder, Response};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::{oneshot, watch};

use super::chat_completions::ChatCompletions;
use crate::domain::{
    inference::llm::LlmProvider,
    inference::{ContextSize, LocalModel, LocalModels},
};
use catalog::{CATALOG, Entry};
use downloads::{Progress, read_paused};
use process::stop_leftover;

const URL: &str = "http://llama-server";
const STARTUP: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);
const LOAD_TIMEOUT: Duration = Duration::from_secs(150);
/// States of a downloaded model that is not in memory.
const IDLE: [&str; 3] = ["downloaded", "unloaded", "sleeping"];

/// Downloads, loads and serves local models through the bundled llama-server in router mode.
/// The server listens on a Unix socket in the data directory and keeps downloaded models there.
pub struct LlamaServer {
    client: Client,
    this: Weak<Self>,
    launch: Launch,
    process: Mutex<Process>,
    /// Held while the server restarts.
    restarting: tokio::sync::Mutex<()>,
    /// Bytes received and expected for each model that is downloading.
    progress: Progress,
    /// Models whose downloads were paused on request, so a restart does not resume them.
    paused: tokio::sync::Mutex<HashSet<String>>,
    paused_file: PathBuf,
    /// The record of partly downloaded files that the server keeps in its cache.
    unfinished_file: PathBuf,
}

/// Where the server and its files live.
struct Launch {
    executable: PathBuf,
    cache: PathBuf,
    preset: PathBuf,
    socket: PathBuf,
    pid_file: PathBuf,
}

/// The latest server process.
struct Process {
    /// When the process was launched, or None when it could not be.
    launched: Option<Instant>,
    /// Becomes true once the process exits.
    exited: watch::Receiver<bool>,
    /// Becomes true once unfinished downloads were requested again.
    resumed: watch::Receiver<bool>,
    /// Stops the process once taken and dropped.
    stop: Option<oneshot::Sender<()>>,
    context: ContextSize,
}

/// Stops the server process when dropped.
pub struct ServerProcess {
    server: Arc<LlamaServer>,
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        self.server.process.lock().stop.take();
    }
}

impl LlamaServer {
    /// Launches the server next to the engine executable, after stopping a server that an earlier
    /// run left behind. The returned process stops the server when dropped. Without the
    /// executable every model reports missing.
    pub async fn start(
        data: &Path,
        context: ContextSize,
    ) -> anyhow::Result<(Arc<Self>, ServerProcess)> {
        let launch = Launch {
            executable: std::env::current_exe()?.with_file_name("llama-server"),
            cache: data.join("models"),
            preset: data.join("llama-server.ini"),
            socket: data.join("llama-server.sock"),
            pid_file: data.join("llama-server.pid"),
        };

        stop_leftover(&launch.pid_file, &launch.executable, &launch.socket).await;

        let client = Client::builder()
            .unix_socket(launch.socket.clone())
            .connect_timeout(CONNECT_TIMEOUT)
            .build()?;
        let paused_file = data.join("paused-downloads.json");
        let (_, exited) = watch::channel(true);
        let server = Arc::new_cyclic(|this| Self {
            client,
            this: this.clone(),
            process: Mutex::new(Process {
                launched: None,
                resumed: exited.clone(),
                exited,
                stop: None,
                context,
            }),
            restarting: tokio::sync::Mutex::default(),
            progress: Arc::default(),
            paused: tokio::sync::Mutex::new(read_paused(&paused_file)),
            paused_file,
            unfinished_file: launch.cache.join("unfinished-downloads.json"),
            launch,
        });

        server.spawn(context).await?;

        Ok((server.clone(), ServerProcess { server }))
    }

    /// Sends a request and retries while the server is still starting.
    async fn send(&self, request: RequestBuilder) -> anyhow::Result<Response> {
        loop {
            let attempt = request
                .try_clone()
                .context("request cannot be retried")?
                .send()
                .await;

            match attempt {
                Err(error) if error.is_connect() && self.starting() => {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
                attempt => {
                    let response = attempt.context("local model server unavailable")?;

                    return Ok(response.error_for_status()?);
                }
            }
        }
    }

    /// Reads the load state of the model and, once it is loaded, how many tokens it holds.
    async fn load_state(&self, reference: &str) -> anyhow::Result<(String, Option<u32>)> {
        #[derive(Deserialize)]
        struct Models {
            data: Vec<Model>,
        }

        #[derive(Deserialize)]
        struct Model {
            id: String,
            status: Status,
            meta: Option<Meta>,
        }

        #[derive(Deserialize)]
        struct Status {
            value: String,
        }

        #[derive(Deserialize)]
        struct Meta {
            n_ctx: Option<u32>,
        }

        let request = self
            .client
            .get(format!("{URL}/models"))
            .timeout(COMMAND_TIMEOUT);
        let models: Models = self.send(request).await?.json().await?;
        let model = models
            .data
            .into_iter()
            .find(|model| model.id == reference)
            .context("unknown local model")?;

        Ok((model.status.value, model.meta.and_then(|meta| meta.n_ctx)))
    }

    /// Asks the server to unload the model.
    async fn unload(&self, reference: &str) -> anyhow::Result<()> {
        let request = self
            .client
            .post(format!("{URL}/models/unload"))
            .timeout(COMMAND_TIMEOUT)
            .json(&json!({ "model": reference }));

        self.send(request).await?;

        Ok(())
    }
}

fn entry(id: &str) -> anyhow::Result<&'static Entry> {
    CATALOG
        .iter()
        .find(|entry| entry.reference == id)
        .context("unknown local model")
}

#[async_trait]
impl LocalModels for LlamaServer {
    fn ids(&self) -> Vec<&'static str> {
        CATALOG.iter().map(|entry| entry.reference).collect()
    }

    async fn list(&self) -> anyhow::Result<Vec<LocalModel>> {
        let statuses = self.current_statuses().await;

        Ok(CATALOG
            .iter()
            .map(|entry| LocalModel {
                id: entry.reference,
                size: entry.size,
                status: self.model_status(entry, statuses.as_ref()),
            })
            .collect())
    }

    async fn download(&self, id: &str) -> anyhow::Result<()> {
        let entry = entry(id)?;

        self.download_entry(entry).await?;
        self.set_paused(entry.reference, false).await;

        Ok(())
    }

    async fn pause(&self, id: &str) -> anyhow::Result<()> {
        let reference = entry(id)?.reference;

        self.unload(reference).await?;
        self.set_paused(reference, true).await;
        self.progress.lock().remove(reference);

        Ok(())
    }

    async fn delete(&self, id: &str) -> anyhow::Result<()> {
        let reference = entry(id)?.reference;

        if let Err(error) = self.unload(reference).await {
            tracing::debug!("could not unload {reference}: {error:#}");
        }

        let mut url = reqwest::Url::parse(&format!("{URL}/models"))?;
        url.query_pairs_mut().append_pair("model", reference);

        self.send(self.client.delete(url).timeout(COMMAND_TIMEOUT))
            .await?;
        self.progress.lock().remove(reference);
        self.set_paused(reference, false).await;

        Ok(())
    }

    fn provider(&self, id: &str) -> anyhow::Result<Arc<dyn LlmProvider>> {
        Ok(Arc::new(
            ChatCompletions::new(
                self.client.clone(),
                format!("{URL}/v1/chat/completions").parse()?,
                entry(id)?.reference.into(),
                None,
            )
            .with_thinking_budget(),
        ))
    }

    async fn context_window(&self, id: &str) -> anyhow::Result<u32> {
        let reference = entry(id)?.reference;
        let deadline = Instant::now() + LOAD_TIMEOUT;
        let mut requested = false;

        loop {
            match self.load_state(reference).await? {
                (state, Some(tokens)) if state == "loaded" => return Ok(tokens),
                (state, _) if IDLE.contains(&state.as_str()) && !requested => {
                    let request = self
                        .client
                        .post(format!("{URL}/models/load"))
                        .timeout(COMMAND_TIMEOUT)
                        .json(&json!({ "model": reference }));

                    self.send(request).await?;

                    requested = true;
                }
                (state, _)
                    if state == "loaded"
                        || state == "loading"
                        || IDLE.contains(&state.as_str()) => {}
                (state, _) => bail!("the local model could not load: {state}"),
            }

            ensure!(
                Instant::now() < deadline,
                "the local model did not load in time"
            );

            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    async fn set_context_size(&self, size: ContextSize) -> anyhow::Result<()> {
        let _restarting = self.restarting.lock().await;

        let (stop, mut exited) = {
            let mut process = self.process.lock();

            if process.context == size {
                return Ok(());
            }

            anyhow::ensure!(
                process.stop.is_some() || process.launched.is_none(),
                "the local model server is stopping"
            );

            (process.stop.take(), process.exited.clone())
        };

        drop(stop);

        let _ = exited.wait_for(|exited| *exited).await;

        self.spawn(size).await
    }
}
