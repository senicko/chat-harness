mod cli;

use crate::domain::{
    inference::{ModelRuntime, ModelStatus},
    llm::LlmProvider,
};
use anyhow::ensure;
use cli::Template;
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, sync::oneshot};

struct Artifact {
    name: &'static str,
    source: &'static str,
    size: u64,
    hash: &'static str,
    file: &'static str,
    template: Template,
}

const CATALOG: [Artifact; 22] = [
    Artifact {
        name: "Qwen2.5 0.5B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
        size: 491400032,
        hash: "74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db",
        file: "qwen.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 1.5B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        size: 1117320736,
        hash: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
        file: "qwen-1.5.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 3B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf",
        size: 2104932768,
        hash: "626b4a6678b86442240e33df819e00132d3ba7dddfe1cdc4fbb18e0a9615c62d",
        file: "qwen-3.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 7B Instruct",
        source: "https://huggingface.co/bartowski/Qwen2.5-7B-Instruct-GGUF/resolve/main/Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        size: 4683074240,
        hash: "65b8fcd92af6b4fefa935c625d1ac27ea29dcb6ee14589c55a8f115ceaaa1423",
        file: "qwen-7.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 Coder 0.5B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-0.5b-instruct-q4_k_m.gguf",
        size: 491400064,
        hash: "1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32",
        file: "qwen-coder-0.5.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 Coder 1.5B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-1.5b-instruct-q4_k_m.gguf",
        size: 1117320768,
        hash: "cc324af070c2ecbfd324a30884d2f951a7ff756aba85cb811a6ec436933bb046",
        file: "qwen-coder-1.5.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 Coder 3B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct-GGUF/resolve/main/qwen2.5-coder-3b-instruct-q4_k_m.gguf",
        size: 2104932800,
        hash: "724fb256bec1ff062b2f65e4569e871ad2e95ab2a3989723d1769c54294730b7",
        file: "qwen-coder-3.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen2.5 Coder 7B Instruct",
        source: "https://huggingface.co/Qwen/Qwen2.5-Coder-7B-Instruct-GGUF/resolve/main/qwen2.5-coder-7b-instruct-q4_k_m.gguf",
        size: 4683073536,
        hash: "509287f78cb4d4cf6b3843734733b914b2c158e43e22a7f4bf5e963800894d3c",
        file: "qwen-coder-7.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "SmolLM2 1.7B Instruct",
        source: "https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF/resolve/main/smollm2-1.7b-instruct-q4_k_m.gguf",
        size: 1055609536,
        hash: "decd2598bc2c8ed08c19adc3c8fdd461ee19ed5708679d1c54ef54a5a30d4f33",
        file: "smollm2-1.7.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Qwen3.5 4B",
        source: "https://huggingface.co/lmstudio-community/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf",
        size: 2707513696,
        hash: "25082a7dd3776cc3c741c6347d3bd04523f05796607b3fbc32fa3a25dfa1418c",
        file: "qwen3.5-4.gguf",
        template: Template::Qwen { history: false },
    },
    Artifact {
        name: "Qwen3.5 9B",
        source: "https://huggingface.co/lmstudio-community/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf",
        size: 5627044256,
        hash: "cd76ec205963b3b33350093e6904d9de16c4e666fd104e1f632d25c7f15f2a13",
        file: "qwen3.5-9.gguf",
        template: Template::Qwen { history: false },
    },
    Artifact {
        name: "Qwen3.8 27B",
        source: "https://huggingface.co/lmstudio-community/Qwen3.8-27B-GGUF/resolve/main/Qwen3.8-27B-Q4_K_M.gguf",
        size: 16810714336,
        hash: "e00082f779fa385cee8c68a3ec8833a75778cc87272240b942f74e0b8243e520",
        file: "qwen3.8-27.gguf",
        template: Template::Qwen { history: true },
    },
    Artifact {
        name: "Qwen3.6 35B A3B",
        source: "https://huggingface.co/lmstudio-community/Qwen3.6-35B-A3B-GGUF/resolve/main/Qwen3.6-35B-A3B-Q4_K_M.gguf",
        size: 21166757728,
        hash: "4ac6a06bce551257267f49ad2226f8671a22519ccc1a4dde9d5b433d1f2a410d",
        file: "qwen3.6-35-a3.gguf",
        template: Template::Qwen { history: false },
    },
    Artifact {
        name: "Gemma 4 E2B",
        source: "https://huggingface.co/google/gemma-4-E2B-it-qat-q4_0-gguf/resolve/main/gemma-4-E2B_q4_0-it.gguf",
        size: 3349516256,
        hash: "fa401b55b07ee70a54c6dae3903c783a6e65064312529ea57175cb5f8dec6634",
        file: "gemma-4-e2.gguf",
        template: Template::Gemma { thought: false },
    },
    Artifact {
        name: "Gemma 4 E4B",
        source: "https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf/resolve/main/gemma-4-E4B_q4_0-it.gguf",
        size: 5154941280,
        hash: "676c35070db6dbe52f93e9c864ee0fba4eddea94b9c875d9cb10daff453fbaee",
        file: "gemma-4-e4.gguf",
        template: Template::Gemma { thought: false },
    },
    Artifact {
        name: "Gemma 4 12B",
        source: "https://huggingface.co/google/gemma-4-12B-it-qat-q4_0-gguf/resolve/main/gemma-4-12b-it-qat-q4_0.gguf",
        size: 6975879296,
        hash: "93567e57a8fe10b23569b9d9ec38cd005deedf71e29477c421a4b83f418a538b",
        file: "gemma-4-12.gguf",
        template: Template::Gemma { thought: true },
    },
    Artifact {
        name: "Gemma 4 26B A4B",
        source: "https://huggingface.co/google/gemma-4-26B-A4B-it-qat-q4_0-gguf/resolve/main/gemma-4-26B_q4_0-it.gguf",
        size: 14439363584,
        hash: "3eca3b8f6d7baf218a7dd6bba5fb59a56ee25fe2d567b6f5f589b4f697eca51d",
        file: "gemma-4-26-a4.gguf",
        template: Template::Gemma { thought: true },
    },
    Artifact {
        name: "Gemma 4 31B",
        source: "https://huggingface.co/google/gemma-4-31B-it-qat-q4_0-gguf/resolve/main/gemma-4-31B_q4_0-it.gguf",
        size: 17651001568,
        hash: "179cfb99212709597eae5929112cfca677e1bbf566178b479ae1da0c4772874b",
        file: "gemma-4-31.gguf",
        template: Template::Gemma { thought: true },
    },
    Artifact {
        name: "Bielik 1.5B v3.0 Instruct",
        source: "https://huggingface.co/speakleash/Bielik-1.5B-v3.0-Instruct-GGUF/resolve/main/Bielik-1.5B-v3.0-Instruct.Q8_0.gguf",
        size: 1699568288,
        hash: "014fc8a22eb85c557e395476071bacd14dd8c8a69dedb96e5dd17e8bb7cee9c3",
        file: "bielik-1.5.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Bielik 4.5B v3.0 Instruct",
        source: "https://huggingface.co/speakleash/Bielik-4.5B-v3.0-Instruct-GGUF/resolve/main/Bielik-4.5B-v3.0-Instruct.Q8_0.gguf",
        size: 5061215424,
        hash: "77eafc61197b394566939c7963c66861bb284eec6b183c56f5e531116b724aa6",
        file: "bielik-4.5.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Bielik Minitron 7B v3.0 Instruct",
        source: "https://huggingface.co/speakleash/Bielik-Minitron-7B-v3.0-Instruct-GGUF/resolve/main/minitron-Bielik-7B-v3.0-Instruct-GGUF.Q4_K_M.gguf",
        size: 4501556256,
        hash: "0c1475426645924970b9ed1383df1ce89c47b991e7b78ce9a12d3fde94455b16",
        file: "bielik-minitron-7.gguf",
        template: Template::ChatMl,
    },
    Artifact {
        name: "Bielik 11B v3.0 Instruct",
        source: "https://huggingface.co/speakleash/Bielik-11B-v3.0-Instruct-GGUF/resolve/main/Bielik-11B-v3.0-Instruct.Q4_K_M.gguf",
        size: 6724051584,
        hash: "c16841621efe93c7c8ebf1b374709a96276f3741e649f83ed90131a7b5ad23a8",
        file: "bielik-11.gguf",
        template: Template::ChatMl,
    },
];

pub fn catalog(data: &std::path::Path) -> Vec<Arc<dyn ModelRuntime>> {
    CATALOG
        .iter()
        .map(|artifact| {
            Arc::new(LocalRuntime::new(data.join(artifact.file), artifact)) as Arc<dyn ModelRuntime>
        })
        .collect()
}

struct Download {
    status: ModelStatus,
    cancel: Option<oneshot::Sender<()>>,
}

#[derive(Clone)]
struct LocalRuntime {
    artifact: &'static Artifact,
    path: PathBuf,
    download: Arc<Mutex<Download>>,
}

impl LocalRuntime {
    fn new(path: PathBuf, artifact: &'static Artifact) -> Self {
        let status = if path.metadata().is_ok_and(|f| f.len() == artifact.size) {
            ModelStatus::Ready
        } else {
            ModelStatus::Missing
        };
        Self {
            path,
            artifact,
            download: Arc::new(Mutex::new(Download {
                status,
                cancel: None,
            })),
        }
    }

    async fn fetch(&self) -> anyhow::Result<()> {
        let mut response = reqwest::Client::builder()
            .https_only(true)
            .read_timeout(Duration::from_secs(60))
            .build()?
            .get(self.artifact.source)
            .send()
            .await?
            .error_for_status()?;
        let tmp = self.path.with_extension("part");
        let mut file = tokio::fs::File::create(&tmp).await?;
        let mut digest = Sha256::new();
        let mut received = 0;

        while let Some(bytes) = response.chunk().await? {
            received += bytes.len() as u64;
            ensure!(received <= self.artifact.size, "invalid model size");
            file.write_all(&bytes).await?;
            digest.update(bytes);
            self.download.lock().unwrap().status = ModelStatus::Downloading {
                received,
                total: self.artifact.size,
            };
        }

        file.flush().await?;
        ensure!(
            received == self.artifact.size
                && digest
                    .finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
                    == self.artifact.hash,
            "invalid model checksum"
        );
        tokio::fs::rename(tmp, &self.path).await?;
        Ok(())
    }
}

impl ModelRuntime for LocalRuntime {
    fn name(&self) -> &'static str {
        self.artifact.name
    }
    fn size(&self) -> u64 {
        self.artifact.size
    }

    fn status(&self) -> ModelStatus {
        self.download.lock().unwrap().status.clone()
    }

    fn install(&self) {
        let mut download = self.download.lock().unwrap();
        if matches!(
            download.status,
            ModelStatus::Ready | ModelStatus::Downloading { .. }
        ) {
            return;
        }
        let (tx, rx) = oneshot::channel();
        download.status = ModelStatus::Downloading {
            received: 0,
            total: self.artifact.size,
        };
        download.cancel = Some(tx);
        let runtime = self.clone();
        tokio::spawn(async move {
            let status = tokio::select! {
                _ = rx => ModelStatus::Missing,
                result = runtime.fetch() => match result {
                    Ok(()) => ModelStatus::Ready,
                    Err(_) => ModelStatus::Failed,
                },
            };
            if !matches!(status, ModelStatus::Ready) {
                let _ = tokio::fs::remove_file(runtime.path.with_extension("part")).await;
            }
            let mut download = runtime.download.lock().unwrap();
            download.status = status;
            download.cancel = None;
        });
    }

    fn cancel(&self) {
        if let Some(tx) = self.download.lock().unwrap().cancel.take() {
            let _ = tx.send(());
        }
    }

    fn uninstall(&self) -> anyhow::Result<()> {
        let mut download = self.download.lock().unwrap();
        ensure!(
            !matches!(download.status, ModelStatus::Downloading { .. }),
            "model is downloading"
        );

        match std::fs::remove_file(&self.path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }

        download.status = ModelStatus::Missing;
        Ok(())
    }

    fn provider(&self) -> anyhow::Result<Arc<dyn LlmProvider>> {
        ensure!(
            matches!(self.status(), ModelStatus::Ready),
            "model unavailable"
        );
        Ok(Arc::new(cli::LlamaCli::new(
            self.path.clone(),
            self.artifact.template,
        )))
    }
}
