use std::time::Duration;

use anyhow::{Context, anyhow, ensure};
use futures_util::{StreamExt, stream};
use serde::Deserialize;
use tokio::time::timeout;

use super::indexing::IndexFailure;
use crate::domain::{
    chat::{ChatId, Role},
    inference::{
        ExtractionModels,
        llm::{ChatMessage, LlmProvider, ModelRequest, ReplyChunk, RoundEnd, Thinking, ToolChoice},
    },
    knowledge::{
        Document,
        lexical::LexicalGraph,
        subject::{ChunkExtraction, ExtractedEntity, Statement, SubjectGraph},
    },
};

/// The version of the extraction prompt and schema, recorded with each run.
const PROMPT_VERSION: u32 = 1;

const EXTRACTION_TIMEOUT: Duration = Duration::from_secs(180);

/// How many passages the fact reading model reads at the same time.
const EXTRACTION_CONCURRENCY: usize = 4;

/// Extraction stops after this many model failures in a row and resumes on the next request.
const MAX_MODEL_FAILURES: usize = 3;

const MAX_ITEMS: usize = 20;
const MAX_NAME_CHARS: usize = 120;
const MAX_PREDICATE_CHARS: usize = 60;
const MAX_OUTPUT_BYTES: usize = 16 * 1024;

#[derive(Debug, thiserror::Error)]
enum ExtractionError {
    /// The model could not be reached or stopped before answering.
    #[error("the model failed: {0:#}")]
    Model(anyhow::Error),
    /// The reply does not match the schema.
    #[error("the reply is invalid: {0:#}")]
    Invalid(anyhow::Error),
}

/// How reading the facts of a document with one model ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ExtractionEnd {
    Done,
    /// Another fact reading model was chosen before every passage was read.
    ModelChanged,
}

#[derive(Deserialize)]
struct Output {
    entities: Vec<Entity>,
    facts: Vec<OutputFact>,
}

#[derive(Deserialize)]
struct Entity {
    name: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct OutputFact {
    subject: String,
    predicate: String,
    object: String,
    confidence: f32,
}

fn prompt(document: &str, passage: &str) -> String {
    format!(
        r#"Extract a knowledge graph from one passage of the document "{document}".

Reply with one JSON object and nothing else. It must match this schema exactly:
{{"entities":[{{"name":"...","type":"..."}}],"facts":[{{"subject":"...","predicate":"...","object":"...","confidence":0.9}}]}}

Rules:
1. entities lists the people, organizations, places, products, concepts, methods, events and terms that the passage names. type is one lowercase word such as person, organization, concept or method.
2. facts lists statements that the passage makes. subject is the name of an entity from entities. predicate is a short lowercase verb phrase in snake_case. object is the name of an entity from entities or a short value.
3. confidence is a number from 0 to 1 that says how directly the passage states the fact.
4. Use only the passage. Do not add outside knowledge. Keep names as they are written in the passage.
5. List at most {MAX_ITEMS} entities and {MAX_ITEMS} facts. Use empty lists when the passage names nothing.

Passage:
<<<
{passage}
>>>"#
    )
}

/// Asks a model for the entities and facts of one passage. Fails with Model when the model cannot
/// be reached or stops early, and with Invalid when the reply does not match the schema.
async fn extract(
    provider: &dyn LlmProvider,
    document: &str,
    passage: &str,
) -> Result<ChunkExtraction, ExtractionError> {
    let history = [ChatMessage {
        role: Role::User,
        content: prompt(document, passage),
    }];
    let request = ModelRequest {
        system_prompt: None,
        history: &history,
        exchanges: &[],
        tools: &[],
        choice: ToolChoice::None,
        thinking: Thinking::Off,
    };

    let mut stream = provider
        .stream_chat(request)
        .await
        .map_err(ExtractionError::Model)?;
    let mut reply = String::new();

    while let Some(chunk) = stream.next().await {
        match chunk.map_err(ExtractionError::Model)? {
            ReplyChunk::Reasoning(_) | ReplyChunk::Replay(_) => {}
            ReplyChunk::Content(text) => {
                reply.push_str(&text);

                if reply.len() > MAX_OUTPUT_BYTES {
                    return Err(ExtractionError::Invalid(anyhow!("the reply is too long")));
                }
            }
            ReplyChunk::End(RoundEnd::Answer) => break,
            ReplyChunk::End(RoundEnd::Call(_)) => {
                return Err(ExtractionError::Invalid(anyhow!("unexpected tool call")));
            }
        }
    }

    parse(&reply).map_err(ExtractionError::Invalid)
}

/// Reads facts from the passages of a document that the current fact reading model has not read
/// yet, several at a time, and reports how many passages are read of the total. Stops early when
/// another model is chosen.
pub(super) async fn extract_with_current_model<F>(
    models: &dyn ExtractionModels,
    subjects: &dyn SubjectGraph,
    lexical: &dyn LexicalGraph,
    chat_id: ChatId,
    document: &Document,
    progress: impl Fn(u64, u64) -> F,
) -> anyhow::Result<ExtractionEnd>
where
    F: Future<Output = anyhow::Result<()>>,
{
    let model = models.resolve().await.map_err(|error| {
        tracing::warn!(chat = %chat_id, "could not resolve the fact reading model: {error:#}");

        IndexFailure::ExtractionModel
    })?;

    let run = subjects
        .open_run(document.id, &model.name, PROMPT_VERSION)
        .await?;
    let unread = subjects.unread_chunks(run).await?;
    let total = u64::from(lexical.chunk_count(document.id).await?);
    let mut done = total - unread.len() as u64;
    let mut failures = 0;

    progress(done, total).await?;

    let provider = model.provider.as_ref();
    let name = document.display_name();
    let mut extractions = stream::iter(unread)
        .map(|chunk| async move {
            let result = timeout(EXTRACTION_TIMEOUT, extract(provider, name, &chunk.text))
                .await
                .unwrap_or_else(|_| Err(ExtractionError::Model(anyhow!("timed out"))));

            (chunk.id, result)
        })
        .buffer_unordered(EXTRACTION_CONCURRENCY);

    while let Some((chunk, result)) = extractions.next().await {
        let extraction = match result {
            Ok(extraction) => extraction,
            Err(ExtractionError::Invalid(error)) => {
                tracing::debug!(chunk, "unusable extraction: {error:#}");

                Default::default()
            }
            Err(ExtractionError::Model(error)) => {
                tracing::warn!(chunk, "extraction failed: {error:#}");

                failures += 1;

                if failures == MAX_MODEL_FAILURES {
                    return Err(IndexFailure::ExtractionModel.into());
                }

                continue;
            }
        };

        subjects.record(run, chunk, &extraction).await?;

        failures = 0;
        done += 1;

        progress(done, total).await?;

        if models.revision().await? != model.revision {
            return Ok(ExtractionEnd::ModelChanged);
        }
    }

    if done < total {
        return Err(IndexFailure::ExtractionModel.into());
    }

    subjects.complete_run(run).await?;

    Ok(ExtractionEnd::Done)
}

/// Reads the JSON object of a reply, ignoring code fences or text around it.
fn parse(reply: &str) -> anyhow::Result<ChunkExtraction> {
    let start = reply.find('{').context("no JSON object in the reply")?;
    let end = reply.rfind('}').context("no JSON object in the reply")?;
    ensure!(start < end, "no JSON object in the reply");

    let output: Output = serde_json::from_str(&reply[start..=end])?;
    ensure!(
        output.entities.len() <= MAX_ITEMS && output.facts.len() <= MAX_ITEMS,
        "too many items"
    );

    let entities = output
        .entities
        .into_iter()
        .map(|entity| {
            Ok(ExtractedEntity {
                name: bounded_text(entity.name, MAX_NAME_CHARS)?,
                kind: bounded_text(entity.kind.to_lowercase(), MAX_PREDICATE_CHARS)?,
            })
        })
        .collect::<anyhow::Result<_>>()?;

    let facts = output
        .facts
        .into_iter()
        .map(|fact| {
            ensure!(
                (0.0..=1.0).contains(&fact.confidence),
                "confidence out of range"
            );

            Ok(Statement {
                subject: bounded_text(fact.subject, MAX_NAME_CHARS)?,
                predicate: bounded_text(fact.predicate, MAX_PREDICATE_CHARS)?,
                object: bounded_text(fact.object, MAX_NAME_CHARS)?,
                confidence: fact.confidence,
            })
        })
        .collect::<anyhow::Result<_>>()?;

    Ok(ChunkExtraction { entities, facts })
}

fn bounded_text(value: String, max_chars: usize) -> anyhow::Result<String> {
    let value = value.trim();
    ensure!(
        !value.is_empty() && value.chars().count() <= max_chars,
        "invalid text field"
    );

    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_object_inside_a_code_fence() {
        let reply = r#"```json
{"entities":[{"name":"Canon_A","type":"Product"}],
 "facts":[{"subject":"Canon_A","predicate":"has_issue","object":"lens","confidence":0.8}]}
```"#;

        assert_eq!(
            parse(reply).unwrap(),
            ChunkExtraction {
                entities: vec![ExtractedEntity {
                    name: "Canon_A".into(),
                    kind: "product".into(),
                }],
                facts: vec![Statement {
                    subject: "Canon_A".into(),
                    predicate: "has_issue".into(),
                    object: "lens".into(),
                    confidence: 0.8,
                }],
            }
        );
    }

    #[test]
    fn empty_lists_are_a_valid_reading() {
        assert_eq!(
            parse(r#"{"entities":[],"facts":[]}"#).unwrap(),
            ChunkExtraction::default()
        );
    }

    #[test]
    fn rejects_replies_that_break_the_schema() {
        for reply in [
            "No entities here.",
            r#"{"entities":[]}"#,
            r#"{"entities":[{"name":"","type":"x"}],"facts":[]}"#,
            r#"{"entities":[],"facts":[{"subject":"a","predicate":"b","object":"c","confidence":1.5}]}"#,
            r#"{"entities":[],"facts":[{"subject":"a","predicate":"b","object":"c"}]}"#,
        ] {
            assert!(parse(reply).is_err(), "{reply}");
        }
    }

    #[test]
    fn the_prompt_carries_the_document_and_passage() {
        let prompt = prompt("Book.pdf", "Canon_A has a lens issue.");

        assert!(prompt.contains("document \"Book.pdf\""));
        assert!(prompt.contains("<<<\nCanon_A has a lens issue.\n>>>"));
    }
}
