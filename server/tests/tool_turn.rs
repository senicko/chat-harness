use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use futures_util::stream;
use serde_json::{Value, json};
use sqlx::PgPool;
use sse::{
    application::{
        chat_service::ChatService, generation_coordinator::GenerationCoordinator,
        tool_registry::ToolRegistry, turn_runner::TurnRunner,
    },
    domain::{
        chat::{MessageId, MessagePart, MessageStatus, SendNow, Submission, ToolStatus},
        llm::{LlmProvider, ModelRequest, ReplyChunk, ReplyStream, RoundEnd},
        message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
        tool::{Tool, ToolCall, ToolDefinition, ToolError, ToolOutput},
    },
    http::{AppState, router},
    infrastructure::{
        clock::GetTimeTool,
        postgres::{PostgresChatRepository, PostgresMessageRepository},
    },
};
use tokio::{sync::Notify, time::timeout};
use tower::ServiceExt;

struct ScriptedModel;

#[async_trait]
impl LlmProvider for ScriptedModel {
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        assert_eq!(request.tools[0].name, "getTime");

        let chunks = match request.exchanges {
            [] => vec![
                ReplyChunk::Reasoning("be".into()),
                ReplyChunk::Reasoning("fore".into()),
                ReplyChunk::End(RoundEnd::Call(ToolCall {
                    id: "call_1".into(),
                    name: "getTime".into(),
                    arguments_json: "{}".into(),
                })),
            ],
            [exchange] => {
                let observation: Value = serde_json::from_str(&exchange.result_json)?;
                assert_eq!(observation["localTime"], "2026-12-13T14:37:52+01:00");
                vec![
                    ReplyChunk::Reasoning("after".into()),
                    ReplyChunk::Content("14:37".into()),
                    ReplyChunk::End(RoundEnd::Answer),
                ]
            }
            _ => panic!("unexpected extra round"),
        };

        Ok(Box::pin(stream::iter(chunks.into_iter().map(Ok))))
    }
}

#[derive(Default)]
struct RecordingLog {
    events: Mutex<HashMap<MessageId, Vec<(EntryId, MessageEvent)>>>,
    closed: Notify,
}

#[async_trait]
impl MessageEventLog for RecordingLog {
    async fn append(&self, reply: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId> {
        let mut streams = self.events.lock().unwrap();
        let events = streams.entry(reply).or_default();
        let id = (events.len() + 1).to_string();
        events.push((id.clone(), event.clone()));

        if event.is_terminal() {
            self.closed.notify_one();
        }

        Ok(id)
    }

    async fn exists(&self, reply: MessageId) -> anyhow::Result<bool> {
        Ok(self.events.lock().unwrap().contains_key(&reply))
    }

    fn read(&self, reply: MessageId, after: Option<EntryId>) -> MessageEventStream {
        let start = after.map_or(0, |id| id.parse().unwrap());
        let events = self.events.lock().unwrap()[&reply][start..].to_vec();
        Box::pin(stream::iter(events.into_iter().map(Ok)))
    }
}

#[sqlx::test]
async fn one_reply_preserves_the_tool_boundary_in_history_and_sse(pool: PgPool) {
    let clock =
        GetTimeTool::new("Europe/Warsaw", || "2026-12-13T13:37:52Z".parse().unwrap()).unwrap();
    let registry = ToolRegistry::new(vec![Arc::new(clock)]).unwrap();
    let log = Arc::new(RecordingLog::default());
    let messages = Arc::new(PostgresMessageRepository::new(pool.clone()));
    let service = Arc::new(ChatService::new(
        Arc::new(PostgresChatRepository::new(pool.clone())),
        messages.clone(),
        Arc::new(GenerationCoordinator::new(
            messages,
            log.clone(),
            Arc::new(TurnRunner::new(Arc::new(ScriptedModel), registry)),
        )),
        log.clone(),
    ));

    let chat = service.create_chat("clock".into()).await.unwrap();
    let Submission::Started(reply) = service
        .send(chat.id, "What time is it?".into(), None)
        .await
        .unwrap()
    else {
        panic!("expected a new reply");
    };
    timeout(Duration::from_secs(5), log.closed.notified())
        .await
        .unwrap();

    let app = router(
        AppState {
            chat_service: service,
        },
        vec![],
    );

    let messages = format!("/api/v1/chats/{}/messages", chat.id);
    let response = app
        .clone()
        .oneshot(Request::get(&messages).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let history: Vec<Value> =
        serde_json::from_slice(&to_bytes(response.into_body(), 8192).await.unwrap()).unwrap();

    assert_eq!(history.len(), 2);
    assert_eq!(
        history[1],
        json!({
            "id":reply.id, "role":"assistant", "status":"completed",
            "content":"14:37", "reasoning":"beforeafter",
            "parts":[
                {"type":"reasoning","text":"before"},
                {"type":"tool","id":"call_1","name":"getTime","status":"completed","result":"2026-12-13 14:37:52 · Europe/Warsaw (UTC+01:00)"},
                {"type":"reasoning","text":"after"},
                {"type":"text","text":"14:37"}
            ]
        })
    );

    let request = Request::get(format!("{messages}/{}/events", reply.id))
        .header("last-event-id", "3")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let bytes = to_bytes(response.into_body(), 8192).await.unwrap();
    let body = std::str::from_utf8(&bytes).unwrap();

    let events: Vec<_> = body
        .lines()
        .filter_map(|line| line.strip_prefix("event: "))
        .collect();
    assert_eq!(events, ["tool", "tool", "reasoning", "delta", "finished"]);

    let mut payloads = body.lines().filter_map(|line| line.strip_prefix("data: "));
    for status in ["running", "completed"] {
        let payload: Value = serde_json::from_str(payloads.next().unwrap()).unwrap();
        let mut expected = json!({"id":"call_1","name":"getTime","status":status});
        if status == "completed" {
            expected["result"] = history[1]["parts"][1]["result"].clone();
        }

        assert_eq!(payload, expected);
    }
}

struct BlockingTool {
    definition: ToolDefinition,
    entered: Notify,
    dropped: Notify,
}

struct InFlight<'a>(&'a Notify);

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

#[async_trait]
impl Tool for BlockingTool {
    fn definition(&self) -> &ToolDefinition {
        &self.definition
    }

    async fn execute(&self, _: serde_json::Map<String, Value>) -> Result<ToolOutput, ToolError> {
        let _request = InFlight(&self.dropped);
        self.entered.notify_one();
        std::future::pending().await
    }
}

#[derive(Default)]
struct QueueModel {
    histories: Mutex<Vec<Vec<String>>>,
    entered: Notify,
    release: Notify,
}

#[async_trait]
impl LlmProvider for QueueModel {
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        assert!(request.exchanges.is_empty());
        let history = request
            .history
            .iter()
            .map(|message| message.content.clone())
            .collect();
        self.histories.lock().unwrap().push(history);

        let chunks = if request.history.len() == 1 && !request.tools.is_empty() {
            vec![
                ReplyChunk::Content("partial".into()),
                ReplyChunk::End(RoundEnd::Call(ToolCall {
                    id: "lookup".into(),
                    name: "browse".into(),
                    arguments_json: "{}".into(),
                })),
            ]
        } else {
            self.entered.notify_one();
            self.release.notified().await;
            vec![
                ReplyChunk::Content("answer".into()),
                ReplyChunk::End(RoundEnd::Answer),
            ]
        };
        Ok(Box::pin(stream::iter(chunks.into_iter().map(Ok))))
    }
}

async fn wait(signal: &Notify) {
    timeout(Duration::from_secs(3), signal.notified())
        .await
        .unwrap();
}

fn queue_service(
    pool: PgPool,
    model: Arc<QueueModel>,
    registry: ToolRegistry,
) -> (Arc<ChatService>, Arc<RecordingLog>) {
    let log = Arc::new(RecordingLog::default());
    let messages = Arc::new(PostgresMessageRepository::new(pool.clone()));
    let service = Arc::new(ChatService::new(
        Arc::new(PostgresChatRepository::new(pool)),
        messages.clone(),
        Arc::new(GenerationCoordinator::new(
            messages,
            log.clone(),
            Arc::new(TurnRunner::new(model, registry)),
        )),
        log.clone(),
    ));

    (service, log)
}

async fn exercise_queue(pool: PgPool, interrupt: bool) {
    let model = Arc::new(QueueModel::default());
    let tool = Arc::new(BlockingTool {
        definition: ToolDefinition {
            name: "browse".into(),
            description: "Test lookup".into(),
            input_schema: json!({"type":"object"}),
        },
        entered: Notify::new(),
        dropped: Notify::new(),
    });
    let registry = if interrupt {
        ToolRegistry::new(vec![tool.clone()]).unwrap()
    } else {
        ToolRegistry::default()
    };

    let (service, log) = queue_service(pool, model.clone(), registry);
    let chat = service.create_chat("queue".into()).await.unwrap();
    let Submission::Started(first) = service.send(chat.id, "plan".into(), None).await.unwrap()
    else {
        panic!("missing first reply");
    };
    wait(if interrupt {
        &tool.entered
    } else {
        &model.entered
    })
    .await;

    let app = router(
        AppState {
            chat_service: service.clone(),
        },
        vec![],
    );
    let url = format!("/api/v1/chats/{}/messages", chat.id);
    let request_id = MessageId::now_v7();
    let prompt = |text| {
        Request::post(&url)
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"content":text,"clientRequestId":request_id}).to_string(),
            ))
            .unwrap()
    };
    for (text, expected) in [("Saturday", 202), ("Saturday", 200), ("different", 409)] {
        let response = app.clone().oneshot(prompt(text)).await.unwrap();
        assert_eq!(response.status(), expected);
    }
    let Submission::Queued(last) = service
        .send(chat.id, "no museums".into(), None)
        .await
        .unwrap()
    else {
        panic!("expected waiting prompt");
    };
    assert_eq!(model.histories.lock().unwrap().len(), 1);

    let send_now = || {
        Request::post(format!("{url}/{}/send-now", last.id))
            .header("content-type", "application/json")
            .body(Body::from(json!({"expectedReplyId":first.id}).to_string()))
            .unwrap()
    };
    if interrupt {
        assert_eq!(app.clone().oneshot(send_now()).await.unwrap().status(), 202);
        wait(&tool.dropped).await;
    } else {
        model.release.notify_one();
    }

    wait(&log.closed).await;
    wait(&model.entered).await;
    let rows = service.list_messages(chat.id).await.unwrap();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[4].status, MessageStatus::Generating);
    assert_eq!(rows[2].status, MessageStatus::Completed);
    assert_eq!(rows[3].status, MessageStatus::Completed);
    let expected = if interrupt {
        assert_eq!(rows[1].status, MessageStatus::Interrupted);
        assert_eq!(rows[1].content, "partial");
        assert!(
            matches!(&rows[1].parts[1], MessagePart::Tool(activity) if activity.status == ToolStatus::Interrupted)
        );
        let replay = Request::get(format!("{url}/{}/events", first.id))
            .header("last-event-id", "3")
            .body(Body::empty())
            .unwrap();
        let body = app.clone().oneshot(replay).await.unwrap().into_body();
        let data = String::from_utf8(to_bytes(body, 8192).await.unwrap().to_vec()).unwrap();
        assert!(data.contains("event: interrupted"));
        assert!(!data.contains("event: delta"));
        vec!["plan", "Saturday", "no museums"]
    } else {
        assert_eq!(rows[1].status, MessageStatus::Completed);
        vec!["plan", "answer", "Saturday", "no museums"]
    };
    assert_eq!(model.histories.lock().unwrap()[1], expected);

    let response = app.oneshot(send_now()).await.unwrap();
    assert_eq!(response.status(), 200);
    model.release.notify_one();
    wait(&log.closed).await;
    let final_rows = service.list_messages(chat.id).await.unwrap();
    assert_eq!(final_rows[4].status, MessageStatus::Completed);
    assert_eq!(model.histories.lock().unwrap().len(), 2);
}

#[sqlx::test]
async fn send_now_drops_a_running_tool_and_starts_one_fresh_reply(pool: PgPool) {
    exercise_queue(pool, true).await;
}

#[sqlx::test]
async fn natural_completion_includes_the_answer_and_all_waiting_prompts(pool: PgPool) {
    exercise_queue(pool, false).await;
}

#[sqlx::test]
async fn stop_pauses_the_queue_and_cannot_cancel_another_reply(pool: PgPool) {
    let model = Arc::new(QueueModel::default());
    let (service, log) = queue_service(pool, model.clone(), ToolRegistry::default());
    let app = router(
        AppState {
            chat_service: service.clone(),
        },
        vec![],
    );
    let chat = service.create_chat("stop".into()).await.unwrap();
    let other = service.create_chat("other".into()).await.unwrap();
    let Submission::Started(first) = service.send(chat.id, "plan".into(), None).await.unwrap()
    else {
        panic!("missing first reply");
    };
    wait(&model.entered).await;

    let stop = |chat_id, reply_id| {
        Request::post(format!("/api/v1/chats/{chat_id}/messages/{reply_id}/stop"))
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(
        app.clone()
            .oneshot(stop(other.id, first.id))
            .await
            .unwrap()
            .status(),
        200
    );
    let Submission::Queued(queued) = service
        .send(chat.id, "Saturday".into(), None)
        .await
        .unwrap()
    else {
        panic!("expected waiting prompt");
    };

    assert_eq!(
        app.clone()
            .oneshot(stop(chat.id, first.id))
            .await
            .unwrap()
            .status(),
        202
    );
    wait(&log.closed).await;
    let rows = service.list_messages(chat.id).await.unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].status, MessageStatus::Interrupted);
    assert_eq!(rows[2].status, MessageStatus::Queued);
    assert_eq!(model.histories.lock().unwrap().len(), 1);
    assert!(
        !service
            .list_chats()
            .await
            .unwrap()
            .iter()
            .any(|chat| chat.generating)
    );

    let SendNow::Started(second) = service.send_now(chat.id, queued.id, None).await.unwrap() else {
        panic!("expected the paused queue to resume");
    };
    wait(&model.entered).await;
    assert_eq!(
        app.clone()
            .oneshot(stop(chat.id, first.id))
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        app.oneshot(stop(chat.id, second.id))
            .await
            .unwrap()
            .status(),
        202
    );
    wait(&log.closed).await;
    let rows = service.list_messages(chat.id).await.unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[3].status, MessageStatus::Interrupted);
    assert_eq!(model.histories.lock().unwrap()[1], ["plan", "Saturday"]);
}
