use std::{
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
        chat_service::ChatService, tool_registry::ToolRegistry, turn_runner::TurnRunner,
    },
    domain::{
        chat::MessageId,
        llm::{LlmProvider, ModelRequest, ReplyChunk, ReplyStream, RoundEnd},
        message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
        tool::ToolCall,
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
    events: Mutex<Vec<(EntryId, MessageEvent)>>,
    closed: Notify,
}

#[async_trait]
impl MessageEventLog for RecordingLog {
    async fn append(&self, _: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId> {
        let mut events = self.events.lock().unwrap();
        let id = (events.len() + 1).to_string();
        events.push((id.clone(), event.clone()));

        if event.is_terminal() {
            self.closed.notify_one();
        }

        Ok(id)
    }

    async fn exists(&self, _: MessageId) -> anyhow::Result<bool> {
        Ok(!self.events.lock().unwrap().is_empty())
    }

    fn read(&self, _: MessageId, after: Option<EntryId>) -> MessageEventStream {
        let start = after.map_or(0, |id| id.parse().unwrap());
        let events = self.events.lock().unwrap()[start..].to_vec();
        Box::pin(stream::iter(events.into_iter().map(Ok)))
    }
}

#[sqlx::test]
async fn one_reply_preserves_the_tool_boundary_in_history_and_sse(pool: PgPool) {
    let clock =
        GetTimeTool::new("Europe/Warsaw", || "2026-12-13T13:37:52Z".parse().unwrap()).unwrap();
    let registry = ToolRegistry::new(vec![Arc::new(clock)]).unwrap();
    let log = Arc::new(RecordingLog::default());
    let service = Arc::new(ChatService::new(
        Arc::new(PostgresChatRepository::new(pool.clone())),
        Arc::new(PostgresMessageRepository::new(pool)),
        Arc::new(TurnRunner::new(Arc::new(ScriptedModel), registry)),
        log.clone(),
    ));

    let chat = service.create_chat("clock".into()).await.unwrap();
    let reply = service
        .send(chat.id, "What time is it?".into())
        .await
        .unwrap();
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
