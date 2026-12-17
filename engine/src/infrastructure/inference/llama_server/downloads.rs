use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::watch;

use super::{
    COMMAND_TIMEOUT, LlamaServer, STARTUP, URL,
    catalog::{CATALOG, EMBEDDING, Entry},
};
use crate::{domain::inference::ModelStatus, infrastructure::inference::event_stream::Decoder};

const STATUS_TIMEOUT: Duration = Duration::from_secs(10);

/// Statuses of a model whose files are complete.
const DOWNLOADED: [&str; 5] = ["downloaded", "unloaded", "loading", "loaded", "sleeping"];

pub(super) type Progress = Arc<Mutex<HashMap<String, (u64, u64)>>>;

/// The download state the server reports for each model, with the bytes each partly downloaded
/// model kept on disk.
pub(super) struct Statuses {
    models: HashMap<String, String>,
    partial: HashMap<String, u64>,
}

impl LlamaServer {
    /// Continues the downloads of known models that an earlier run left unfinished, then marks
    /// the resume as done.
    pub(super) async fn resume_downloads(self: Arc<Self>, done: watch::Sender<bool>) {
        let statuses = self.statuses().await.unwrap_or_default();
        let paused = self.paused.lock().await.clone();

        for entry in unfinished(&statuses, &paused) {
            match self.download_entry(entry).await {
                Ok(()) => tracing::info!("resumed the download of {}", entry.reference),
                Err(error) => {
                    tracing::warn!(
                        "could not resume the download of {}: {error:#}",
                        entry.reference
                    );
                }
            }
        }

        done.send_replace(true);
    }

    /// Reads the download state of each model once unfinished downloads were resumed.
    pub(super) async fn current_statuses(&self) -> Option<Statuses> {
        drop(self.restarting.lock().await);

        let mut resumed = self.process.lock().resumed.clone();
        let wait = resumed.wait_for(|resumed| *resumed);

        if tokio::time::timeout(STARTUP, wait).await.is_err() {
            tracing::warn!("listing local models before unfinished downloads were resumed");
        }

        let models = self.statuses().await?;
        let partial = self.partial_bytes(&models).await;

        Some(Statuses { models, partial })
    }

    /// Reads the download state of each model, or None when the server is unavailable.
    async fn statuses(&self) -> Option<HashMap<String, String>> {
        #[derive(Deserialize)]
        struct Models {
            data: Vec<Model>,
        }

        #[derive(Deserialize)]
        struct Model {
            id: String,
            status: Status,
        }

        #[derive(Deserialize)]
        struct Status {
            value: String,
        }

        {
            let process = self.process.lock();

            if process.launched.is_none() || *process.exited.borrow() {
                return None;
            }
        }

        let request = self
            .client
            .get(format!("{URL}/models"))
            .timeout(STATUS_TIMEOUT);
        let models = async { anyhow::Ok(self.send(request).await?.json::<Models>().await?) };

        match models.await {
            Ok(models) => Some(
                models
                    .data
                    .into_iter()
                    .map(|model| (model.id, model.status.value))
                    .collect(),
            ),
            Err(error) => {
                tracing::warn!("could not list local models: {error:#}");
                None
            }
        }
    }

    pub(super) fn model_status(&self, entry: &Entry, statuses: Option<&Statuses>) -> ModelStatus {
        if let Some(&(received, total)) = self.progress.lock().get(entry.reference) {
            return ModelStatus::Downloading { received, total };
        }

        let status = statuses.and_then(|statuses| statuses.models.get(entry.reference));

        model_status(status.map(String::as_str), entry.size, || {
            statuses
                .and_then(|statuses| statuses.partial.get(entry.reference))
                .copied()
                .unwrap_or(0)
        })
    }

    /// Counts the bytes each partly downloaded model kept on disk. Models the server has no
    /// record of are left out.
    async fn partial_bytes(&self, statuses: &HashMap<String, String>) -> HashMap<String, u64> {
        #[derive(Deserialize)]
        struct Unfinished {
            downloads: Vec<Download>,
        }

        #[derive(Deserialize)]
        struct Download {
            model: String,
            partials: Vec<Partial>,
        }

        #[derive(Deserialize)]
        struct Partial {
            path: PathBuf,
        }

        let mut bytes = HashMap::new();

        if !statuses.values().any(|status| status == "incomplete") {
            return bytes;
        }

        let Ok(text) = tokio::fs::read_to_string(&self.unfinished_file).await else {
            return bytes;
        };

        let Ok(unfinished) = serde_json::from_str::<Unfinished>(&text) else {
            tracing::debug!("could not read the unfinished downloads record");
            return bytes;
        };

        for download in unfinished.downloads {
            if statuses.get(&download.model).map(String::as_str) != Some("incomplete") {
                continue;
            }

            for partial in download.partials {
                if let Ok(metadata) = tokio::fs::metadata(&partial.path).await {
                    *bytes.entry(download.model.clone()).or_default() += metadata.len();
                }
            }
        }

        bytes
    }

    /// Records whether a download was paused on request.
    pub(super) async fn set_paused(&self, reference: &str, paused: bool) {
        let mut set = self.paused.lock().await;

        let changed = if paused {
            set.insert(reference.to_owned())
        } else {
            set.remove(reference)
        };

        if !changed {
            return;
        }

        let mut references: Vec<_> = set.iter().collect();
        references.sort();

        let written = async {
            let json = serde_json::to_string(&references)?;
            tokio::fs::write(&self.paused_file, json).await?;

            anyhow::Ok(())
        };

        if let Err(error) = written.await {
            tracing::warn!("could not record paused downloads: {error:#}");
        }
    }

    pub(super) async fn download_entry(&self, entry: &Entry) -> anyhow::Result<()> {
        let request = self
            .client
            .post(format!("{URL}/models"))
            .timeout(COMMAND_TIMEOUT)
            .json(&json!({ "model": entry.reference, "sidecars": [] }));

        self.send(request).await?;

        Ok(())
    }
}

/// Reads the models whose downloads were paused on request.
pub(super) fn read_paused(path: &Path) -> HashSet<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashSet::new();
    };

    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!("could not read paused downloads: {error}");
        HashSet::new()
    })
}

/// Maps a status the server reports for a model to its download state. A partly downloaded
/// model reads the bytes it kept on disk.
fn model_status(status: Option<&str>, size: u64, partial: impl FnOnce() -> u64) -> ModelStatus {
    match status {
        Some("downloading") => ModelStatus::Downloading {
            received: 0,
            total: size,
        },
        Some("incomplete") => ModelStatus::Paused {
            received: partial(),
            total: size,
        },
        Some(status) if DOWNLOADED.contains(&status) => ModelStatus::Ready,
        _ => ModelStatus::Missing,
    }
}

/// Lists the known models the server reports as partly downloaded.
fn unfinished(statuses: &HashMap<String, String>, paused: &HashSet<String>) -> Vec<&'static Entry> {
    CATALOG
        .iter()
        .chain([&EMBEDDING.download])
        .filter(|entry| !paused.contains(entry.reference))
        .filter(|entry| {
            statuses
                .get(entry.reference)
                .is_some_and(|status| status == "incomplete")
        })
        .collect()
}

/// Follows the server events and keeps the progress of each running download until the server
/// exits.
pub(super) async fn watch_downloads(
    client: Client,
    progress: Progress,
    mut exited: watch::Receiver<bool>,
) {
    let follow = async {
        loop {
            if let Err(error) = follow_downloads(&client, &progress).await {
                tracing::debug!("llama-server events stopped: {error:#}");
            }

            progress.lock().clear();
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    };

    tokio::select! {
        () = follow => {}
        _ = exited.wait_for(|exited| *exited) => {}
    }

    progress.lock().clear();
}

/// Reads server events until the stream ends.
async fn follow_downloads(client: &Client, progress: &Progress) -> anyhow::Result<()> {
    #[derive(Deserialize)]
    struct Event {
        model: String,
        event: String,
        #[serde(default)]
        data: Files,
    }

    #[derive(Default, Deserialize)]
    struct Files {
        #[serde(default)]
        progress: HashMap<String, File>,
    }

    #[derive(Deserialize)]
    struct File {
        done: u64,
        total: u64,
    }

    let response = client
        .get(format!("{URL}/models/sse"))
        .send()
        .await?
        .error_for_status()?;
    let mut chunks = response.bytes_stream();
    let mut decoder = Decoder::default();

    while let Some(chunk) = chunks.next().await {
        for data in decoder.feed(&chunk?)? {
            let event = match serde_json::from_str::<Event>(&data) {
                Ok(event) => event,
                Err(error) => {
                    tracing::debug!("skipped a llama-server event: {error}");
                    continue;
                }
            };

            let mut progress = progress.lock();

            if event.event == "download_progress" {
                let files = event.data.progress.values();
                let received = files.clone().map(|file| file.done).sum();
                let total = files.map(|file| file.total).sum();
                progress.insert(event.model, (received, total));
            } else {
                progress.remove(&event.model);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_download_states() {
        for status in DOWNLOADED {
            assert_eq!(model_status(Some(status), 10, || 0), ModelStatus::Ready);
        }

        assert_eq!(
            model_status(Some("downloading"), 10, || 0),
            ModelStatus::Downloading {
                received: 0,
                total: 10
            }
        );
        assert_eq!(
            model_status(Some("incomplete"), 10, || 4),
            ModelStatus::Paused {
                received: 4,
                total: 10
            }
        );
        assert_eq!(
            model_status(Some("unknown"), 10, || 0),
            ModelStatus::Missing
        );
        assert_eq!(model_status(None, 10, || 0), ModelStatus::Missing);
    }

    #[test]
    fn only_known_unpaused_incomplete_models_are_resumed() {
        let statuses = HashMap::from([
            (CATALOG[0].reference.to_owned(), "incomplete".to_owned()),
            (CATALOG[1].reference.to_owned(), "downloaded".to_owned()),
            (
                EMBEDDING.download.reference.to_owned(),
                "incomplete".to_owned(),
            ),
            ("someone/else-GGUF:Q4_0".to_owned(), "incomplete".to_owned()),
        ]);

        let paused = HashSet::from([EMBEDDING.download.reference.to_owned()]);

        let references: Vec<_> = unfinished(&statuses, &paused)
            .into_iter()
            .map(|entry| entry.reference)
            .collect();

        assert_eq!(references, [CATALOG[0].reference]);
    }
}
