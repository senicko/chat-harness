use std::time::Duration;

use anyhow::ensure;
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;

use super::{LlamaServer, URL, catalog::EMBEDDING};
use crate::domain::{
    inference::ModelStatus,
    knowledge::lexical::{Embedder, EmbeddingInput},
};

const EMBEDDING_TIMEOUT: Duration = Duration::from_secs(120);

/// The longest embedding input. Longer inputs are cut at a character boundary.
const MAX_INPUT_BYTES: usize = 4000;

/// The preset that runs the embedding model in embedding mode.
pub(super) const EMBEDDING_PRESET: &str = "embedding";

/// Formats an input with the task prompt the embedding model was trained with.
fn prompt(input: &EmbeddingInput<'_>) -> String {
    let text = match input {
        EmbeddingInput::Query(query) => format!("task: search result | query: {query}"),
        EmbeddingInput::Passage { title, text } => {
            let title = if title.trim().is_empty() {
                "none"
            } else {
                title
            };
            format!("title: {title} | text: {text}")
        }
    };

    let mut end = text.len().min(MAX_INPUT_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }

    text[..end].to_owned()
}

#[async_trait]
impl Embedder for LlamaServer {
    fn model(&self) -> &'static str {
        EMBEDDING.vectors
    }

    async fn status(&self) -> anyhow::Result<ModelStatus> {
        let statuses = self.current_statuses().await;

        Ok(self.model_status(&EMBEDDING.download, statuses.as_ref()))
    }

    async fn install(&self) -> anyhow::Result<()> {
        self.download_entry(&EMBEDDING.download).await
    }

    async fn embed(&self, inputs: &[EmbeddingInput<'_>]) -> anyhow::Result<Vec<Vec<f32>>> {
        #[derive(Deserialize)]
        struct Embeddings {
            data: Vec<Embedding>,
        }

        #[derive(Deserialize)]
        struct Embedding {
            index: usize,
            embedding: Vec<f32>,
        }

        if inputs.is_empty() {
            return Ok(Vec::new());
        }

        let input: Vec<_> = inputs.iter().map(prompt).collect();
        let request = self
            .client
            .post(format!("{URL}/v1/embeddings"))
            .timeout(EMBEDDING_TIMEOUT)
            .json(&json!({ "model": EMBEDDING_PRESET, "input": input }));

        let mut embeddings = self.send(request).await?.json::<Embeddings>().await?.data;
        embeddings.sort_by_key(|embedding| embedding.index);

        let vectors: Vec<_> = embeddings
            .into_iter()
            .map(|embedding| embedding.embedding)
            .collect();
        let dimension = vectors.first().map_or(0, Vec::len);
        ensure!(
            vectors.len() == inputs.len()
                && dimension > 0
                && vectors.iter().all(|vector| vector.len() == dimension),
            "unexpected embedding shape"
        );

        Ok(vectors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_follow_the_model_task_format() {
        assert_eq!(
            prompt(&EmbeddingInput::Query("lens issues")),
            "task: search result | query: lens issues"
        );
        assert_eq!(
            prompt(&EmbeddingInput::Passage {
                title: "",
                text: "a b"
            }),
            "title: none | text: a b"
        );
    }

    #[test]
    fn long_inputs_are_cut_at_a_character_boundary() {
        let text = "ż".repeat(MAX_INPUT_BYTES);
        let cut = prompt(&EmbeddingInput::Passage {
            title: "Book",
            text: &text,
        });

        assert!(cut.len() <= MAX_INPUT_BYTES);
        assert!(cut.ends_with('ż'));
    }
}
