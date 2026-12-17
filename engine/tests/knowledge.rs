mod common;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use common::{REVISION, store, with_profile};
use engine::{
    application::{
        knowledge::AttachmentService,
        knowledge::{
            indexing::{IndexingPorts, IndexingService},
            search::DocumentSearch,
        },
    },
    domain::{
        chat::tool::{Availability, Tool, ToolContext},
        chat::{Chat, ChatId, ChatRepository},
        inference::llm::{LlmProvider, ModelRequest, ReplyChunk, ReplyStream, RoundEnd},
        inference::{ChatModel, ExtractionModels, ModelStatus},
        knowledge::{DocumentId, DocumentReader, DocumentRepository},
        knowledge::{
            indexing::{DocumentIndexes, IndexState},
            lexical::{Chunk, Embedder, EmbeddingInput, LexicalGraph, Page, Pages},
            subject::{ChunkExtraction, ExtractedEntity, Statement, SubjectGraph},
        },
    },
    infrastructure::{files::LocalFiles, persistence::SqliteStore},
    tools::{LookUpEntityTool, SearchDocumentsTool},
};
use futures_util::stream;
use serde_json::{Map, json};
use uuid::Uuid;

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("knowledge-test-{}", Uuid::now_v7()));

        std::fs::create_dir_all(&path).unwrap();

        Self(path)
    }

    fn pdf(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);

        std::fs::write(&path, format!("%PDF-1.7\n{name}")).unwrap();

        path
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct FixedText(Vec<Page>);

#[async_trait]
impl DocumentReader for FixedText {
    async fn pages(&self, _: &Path) -> anyhow::Result<Vec<Page>> {
        Ok(self.0.clone())
    }

    async fn title(&self, _: &Path) -> anyhow::Result<Option<String>> {
        Ok(None)
    }
}

/// Embeds every text as a one-hot vector chosen by whether it mentions lenses.
#[derive(Default)]
struct KeywordEmbedder {
    inputs: Mutex<Vec<String>>,
}

#[async_trait]
impl Embedder for KeywordEmbedder {
    fn model(&self) -> &'static str {
        "test-embedder"
    }

    async fn status(&self) -> anyhow::Result<ModelStatus> {
        Ok(ModelStatus::Ready)
    }

    async fn install(&self) -> anyhow::Result<()> {
        Ok(())
    }

    async fn embed(&self, inputs: &[EmbeddingInput<'_>]) -> anyhow::Result<Vec<Vec<f32>>> {
        Ok(inputs
            .iter()
            .map(|input| {
                let text = match input {
                    EmbeddingInput::Query(text) => text,
                    EmbeddingInput::Passage { text, .. } => text,
                };
                self.inputs.lock().unwrap().push(text.to_string());

                if text.contains("lens") {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                }
            })
            .collect())
    }
}

/// Reads one entity and one fact from passages that mention the camera, and nothing otherwise.
struct Extractor;

#[async_trait]
impl LlmProvider for Extractor {
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let prompt = &request.history[0].content;
        let reply = if prompt.contains("Canon_A") {
            json!({
                "entities": [{"name": "Canon_A", "type": "product"}],
                "facts": [{"subject": "Canon_A", "predicate": "has_issue", "object": "lens", "confidence": 0.8}]
            })
        } else {
            json!({"entities": [], "facts": []})
        };

        Ok(Box::pin(stream::iter([
            Ok(ReplyChunk::Content(format!("```json\n{reply}\n```"))),
            Ok(ReplyChunk::End(RoundEnd::Answer)),
        ])))
    }
}

struct Resolver;

#[async_trait]
impl ExtractionModels for Resolver {
    async fn resolve(&self) -> anyhow::Result<ChatModel> {
        Ok(ChatModel {
            revision: Uuid::nil(),
            name: "test".into(),
            provider: Arc::new(Extractor),
            thinking: Default::default(),
            context_window: None,
        })
    }

    async fn revision(&self) -> anyhow::Result<Uuid> {
        Ok(Uuid::nil())
    }
}

async fn create_chat(store: &SqliteStore) -> ChatId {
    let chat = Chat {
        id: ChatId::now_v7(),
        title: "chat".into(),
    };

    store.create(&chat, REVISION).await.unwrap();

    chat.id
}

fn chunk(ordinal: u32, page: u32, text: &str) -> Chunk {
    Chunk {
        ordinal,
        pages: Pages {
            first: page,
            last: page,
        },
        text: text.into(),
    }
}

/// Stores a document attached to a new chat and returns both.
async fn attached(
    store: &Arc<SqliteStore>,
    directory: &Directory,
    name: &str,
) -> (ChatId, DocumentId) {
    let chat = create_chat(store).await;
    let service = AttachmentService::new(
        store.clone(),
        store.clone(),
        Arc::new(LocalFiles),
        Arc::new(FixedText(Vec::new())),
        store.clone(),
    );
    let listed = service.attach(chat, directory.pdf(name)).await.unwrap();

    (chat, listed.attachment.document.id)
}

#[tokio::test]
async fn keyword_search_ranks_matching_chunks_within_the_given_documents() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (_, camera) = attached(&store, &directory, "Camera.pdf").await;
    let (_, other) = attached(&store, &directory, "Other.pdf").await;

    store
        .replace_chunks(
            camera,
            &[
                chunk(0, 1, "The weather was mild."),
                chunk(1, 2, "Lenses scratch easily. A lens cap helps."),
            ],
        )
        .await
        .unwrap();

    assert_eq!(store.chunked(&[other, camera]).await.unwrap(), vec![camera]);

    let found = store
        .keyword_search(&[camera], "What about lens damage?", 5)
        .await
        .unwrap();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pages, Pages { first: 2, last: 2 });
    assert_eq!(found[0].document_name, "Camera.pdf");
    assert!(
        store
            .keyword_search(&[other], "lens", 5)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .keyword_search(&[camera], "? !", 5)
            .await
            .unwrap()
            .is_empty()
    );

    store
        .replace_chunks(camera, &[chunk(0, 9, "Only weather now.")])
        .await
        .unwrap();

    assert!(
        store
            .keyword_search(&[camera], "lens", 5)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.chunk_count(camera).await.unwrap(), 1);
}

#[tokio::test]
async fn embeddings_are_tracked_per_model() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (_, document) = attached(&store, &directory, "Camera.pdf").await;

    store
        .replace_chunks(document, &[chunk(0, 1, "one"), chunk(1, 1, "two")])
        .await
        .unwrap();
    let pending = store.chunks_without_embedding(document, "a").await.unwrap();

    store
        .store_embeddings("a", &[(pending[0].id, vec![1.0, 0.0])])
        .await
        .unwrap();

    let texts = |chunks: Vec<engine::domain::knowledge::lexical::StoredChunk>| {
        chunks
            .into_iter()
            .map(|chunk| chunk.text)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        texts(store.chunks_without_embedding(document, "a").await.unwrap()),
        vec!["two"]
    );
    assert_eq!(
        texts(store.chunks_without_embedding(document, "b").await.unwrap()),
        vec!["one", "two"]
    );
    assert!(
        store
            .vector_search(&[document], "a", &[1.0, 0.0], 5)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_completed_run_replaces_older_runs_and_resumes_unfinished_ones() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (_, document) = attached(&store, &directory, "Camera.pdf").await;

    store
        .replace_chunks(
            document,
            &[chunk(0, 1, "Canon_A has a lens."), chunk(1, 2, "More.")],
        )
        .await
        .unwrap();

    let old = store.open_run(document, "old-model", 1).await.unwrap();
    let chunks = store.unread_chunks(old).await.unwrap();
    let extraction = ChunkExtraction {
        entities: vec![
            ExtractedEntity {
                name: "Canon A".into(),
                kind: "unknown".into(),
            },
            ExtractedEntity {
                name: "lens".into(),
                kind: "part".into(),
            },
        ],
        facts: vec![Statement {
            subject: "canon_a".into(),
            predicate: "has_part".into(),
            object: "Lens".into(),
            confidence: 0.6,
        }],
    };

    store.record(old, chunks[0].id, &extraction).await.unwrap();
    store.complete_run(old).await.unwrap();

    let facts = store.facts(&[chunks[0].id]).await.unwrap();

    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].statement.subject, "Canon A");
    assert_eq!(facts[0].statement.object, "lens");
    assert_eq!(store.open_run(document, "old-model", 1).await.unwrap(), old);

    let new = store.open_run(document, "new-model", 1).await.unwrap();

    store
        .record(new, chunks[1].id, &ChunkExtraction::default())
        .await
        .unwrap();

    assert_eq!(store.open_run(document, "new-model", 1).await.unwrap(), new);
    assert_eq!(store.unread_chunks(new).await.unwrap().len(), 1);
    assert_eq!(store.facts(&[chunks[0].id]).await.unwrap().len(), 1);

    store
        .record(new, chunks[0].id, &ChunkExtraction::default())
        .await
        .unwrap();
    store.complete_run(new).await.unwrap();

    assert!(store.facts(&[chunks[0].id]).await.unwrap().is_empty());
}

#[tokio::test]
async fn facts_come_from_one_run_per_document() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (_, document) = attached(&store, &directory, "Camera.pdf").await;

    store
        .replace_chunks(document, &[chunk(0, 1, "Canon_A has a lens.")])
        .await
        .unwrap();

    let read = |object: &str| ChunkExtraction {
        entities: Vec::new(),
        facts: vec![Statement {
            subject: "Canon A".into(),
            predicate: "has_part".into(),
            object: object.into(),
            confidence: 0.5,
        }],
    };
    let objects = |facts: Vec<engine::domain::knowledge::subject::Fact>| -> Vec<String> {
        facts
            .into_iter()
            .map(|fact| fact.statement.object)
            .collect()
    };

    let first = store.open_run(document, "first-model", 1).await.unwrap();
    let chunk_id = store.unread_chunks(first).await.unwrap()[0].id;

    store.record(first, chunk_id, &read("lens")).await.unwrap();

    let second = store.open_run(document, "second-model", 1).await.unwrap();

    store.record(second, chunk_id, &read("cap")).await.unwrap();

    assert_eq!(objects(store.facts(&[chunk_id]).await.unwrap()), ["cap"]);

    store.complete_run(first).await.unwrap();

    let third = store.open_run(document, "third-model", 1).await.unwrap();

    store.record(third, chunk_id, &read("strap")).await.unwrap();

    assert_eq!(objects(store.facts(&[chunk_id]).await.unwrap()), ["lens"]);
}

#[tokio::test]
async fn indexing_builds_both_graphs_and_makes_documents_searchable() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (chat, document) = attached(&store, &directory, "Camera.pdf").await;
    let attachment = store.list(chat).await.unwrap()[0].id;
    let embedder = Arc::new(KeywordEmbedder::default());

    let indexing = IndexingService::start(IndexingPorts {
        chats: store.clone(),
        documents: store.clone(),
        files: Arc::new(LocalFiles),
        indexes: store.clone(),
        reader: Arc::new(FixedText(vec![
            Page {
                number: 1,
                text: "The weather was mild that day.".into(),
            },
            Page {
                number: 2,
                text: "Canon_A has a lens issue that blurs photos.".into(),
            },
        ])),
        embedder: embedder.clone(),
        lexical: store.clone(),
        subjects: store.clone(),
        models: Arc::new(Resolver),
    });
    let search = Arc::new(DocumentSearch::new(
        store.clone(),
        store.clone(),
        store.clone(),
        embedder.clone(),
    ));
    let tool = SearchDocumentsTool::new(search.clone());
    let context = ToolContext { chat_id: chat };

    assert!(matches!(
        tool.availability(context).await,
        Availability::Hidden
    ));

    indexing.index(chat, attachment).await.unwrap();

    let index = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let index = store.indexes(&[document]).await.unwrap().remove(0);

            if !index.state.is_active() {
                return index;
            }

            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(index.state, IndexState::Ready);
    assert!(index.searchable);
    assert!(embedder.inputs.lock().unwrap()[0].contains("weather"));

    let findings = search.search(chat, "lens issue", 5).await.unwrap();

    assert_eq!(findings.passages.len(), 1);
    assert_eq!(findings.facts.len(), 1);
    assert_eq!(findings.facts[0].statement.predicate, "has_issue");

    match tool.availability(context).await {
        Availability::Offered {
            instructions: Some(instructions),
        } => assert!(instructions.contains("\"Camera.pdf\"")),
        _ => panic!("the tool should be offered"),
    }

    let mut arguments = Map::new();
    arguments.insert("query".into(), json!("lens"));
    let output = tool.execute(context, arguments).await.unwrap();

    assert_eq!(output.observation["passages"][0]["pages"], "1-2");
    assert_eq!(output.observation["facts"][0]["object"], "lens");
    assert!(
        output
            .instructions
            .is_some_and(|rules| rules.contains("MUST cite"))
    );

    let lookup = LookUpEntityTool::new(search.clone());

    assert!(matches!(
        lookup.availability(context).await,
        Availability::Offered { .. }
    ));

    let mut arguments = Map::new();
    arguments.insert("name".into(), json!("canon"));
    let output = lookup.execute(context, arguments).await.unwrap();

    assert_eq!(output.observation["entities"][0]["name"], "Canon_A");
    assert_eq!(output.observation["facts"][0]["object"], "lens");
    assert_eq!(
        output.details.unwrap()["facts"][0]["source"],
        "Camera.pdf, pp. 1-2"
    );

    let mut arguments = Map::new();
    arguments.insert("name".into(), json!("nikon"));
    let output = lookup.execute(context, arguments).await.unwrap();

    assert_eq!(output.observation["entities"], json!([]));
    assert!(output.details.is_none() && output.instructions.is_none());

    assert_eq!(
        indexing.index(chat, attachment).await.unwrap().state,
        IndexState::Ready
    );
}

/// Records which model read each passage and finds nothing.
struct Named(&'static str, Arc<Mutex<Vec<&'static str>>>);

#[async_trait]
impl LlmProvider for Named {
    async fn stream_chat(&self, _: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        self.1.lock().unwrap().push(self.0);

        Ok(Box::pin(stream::iter([
            Ok(ReplyChunk::Content(
                r#"{"entities": [], "facts": []}"#.into(),
            )),
            Ok(ReplyChunk::End(RoundEnd::Answer)),
        ])))
    }
}

/// Chooses another fact reading model once the first passage has been read.
struct SwitchingResolver(Arc<Mutex<Vec<&'static str>>>);

impl SwitchingResolver {
    fn current(&self) -> (Uuid, &'static str) {
        if self.0.lock().unwrap().is_empty() {
            (Uuid::from_u128(1), "big")
        } else {
            (Uuid::from_u128(2), "small")
        }
    }
}

#[async_trait]
impl ExtractionModels for SwitchingResolver {
    async fn resolve(&self) -> anyhow::Result<ChatModel> {
        let (revision, name) = self.current();

        Ok(ChatModel {
            revision,
            name: name.into(),
            provider: Arc::new(Named(name, self.0.clone())),
            thinking: Default::default(),
            context_window: None,
        })
    }

    async fn revision(&self) -> anyhow::Result<Uuid> {
        Ok(self.current().0)
    }
}

#[tokio::test]
async fn reading_facts_switches_to_a_newly_chosen_model() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (chat, document) = attached(&store, &directory, "Long.pdf").await;
    let attachment = store.list(chat).await.unwrap()[0].id;
    let readers = Arc::new(Mutex::new(Vec::new()));

    let indexing = IndexingService::start(IndexingPorts {
        chats: store.clone(),
        documents: store.clone(),
        files: Arc::new(LocalFiles),
        indexes: store.clone(),
        reader: Arc::new(FixedText(vec![Page {
            number: 1,
            text: "This sentence fills the page. ".repeat(80),
        }])),
        embedder: Arc::new(KeywordEmbedder::default()),
        lexical: store.clone(),
        subjects: store.clone(),
        models: Arc::new(SwitchingResolver(readers.clone())),
    });

    indexing.index(chat, attachment).await.unwrap();

    let state = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let index = store.indexes(&[document]).await.unwrap().remove(0);

            if !index.state.is_active() {
                return index.state;
            }

            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    let chunks = store.chunk_count(document).await.unwrap() as usize;
    let readers = readers.lock().unwrap().clone();

    let started_by_big = readers.iter().take_while(|name| **name == "big").count();

    assert_eq!(state, IndexState::Ready);
    assert!(chunks > 1);
    assert!((1..=4).contains(&started_by_big));
    assert_eq!(readers[started_by_big..], vec!["small"; chunks]);
}

#[tokio::test]
async fn interrupted_indexes_fail_and_can_be_resumed() {
    let store = Arc::new(store().await);
    let directory = Directory::new();
    let (_, document) = attached(&store, &directory, "Camera.pdf").await;

    store
        .set_state(document, &IndexState::Embedding { done: 1, total: 4 })
        .await
        .unwrap();

    assert_eq!(store.fail_active("stopped").await.unwrap(), 1);
    assert_eq!(
        store.indexes(&[document]).await.unwrap()[0].state,
        IndexState::Failed {
            message: "stopped".into()
        }
    );
}

/// Runs only when SQLITE_VECTOR points at the sqlite-vector library.
#[tokio::test]
#[ignore]
async fn vector_search_orders_by_cosine_distance() {
    let extension = PathBuf::from(std::env::var("SQLITE_VECTOR").unwrap());
    let store = Arc::new(
        with_profile(
            SqliteStore::open_with_vectors(Path::new(":memory:"), &extension)
                .await
                .unwrap(),
        )
        .await,
    );
    let directory = Directory::new();
    let chat = create_chat(&store).await;
    let service = AttachmentService::new(
        store.clone(),
        store.clone(),
        Arc::new(LocalFiles),
        Arc::new(FixedText(Vec::new())),
        store.clone(),
    );
    let document = service
        .attach(chat, directory.pdf("Vectors.pdf"))
        .await
        .unwrap()
        .attachment
        .document
        .id;

    store
        .replace_chunks(
            document,
            &[
                chunk(0, 1, "east"),
                chunk(1, 2, "north"),
                chunk(2, 3, "north east"),
            ],
        )
        .await
        .unwrap();
    let chunks = store.chunks_without_embedding(document, "m").await.unwrap();
    store
        .store_embeddings(
            "m",
            &[
                (chunks[0].id, vec![1.0, 0.0]),
                (chunks[1].id, vec![0.0, 1.0]),
                (chunks[2].id, vec![0.6, 0.8]),
            ],
        )
        .await
        .unwrap();

    let found = store
        .vector_search(&[document], "m", &[0.0, 1.0], 2)
        .await
        .unwrap();
    let texts: Vec<_> = found.iter().map(|passage| passage.text.as_str()).collect();

    assert_eq!(texts, vec!["north", "north east"]);
    assert!(
        store
            .vector_search(&[document], "other", &[0.0, 1.0], 2)
            .await
            .unwrap()
            .is_empty()
    );
}
