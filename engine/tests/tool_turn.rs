mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use common::{REVISION, store};
use engine::{
    application::{
        chat_service::{ChatError, ChatService},
        generation_coordinator::GenerationCoordinator,
        tool_registry::ToolRegistry,
        turn_runner::TurnRunner,
    },
    domain::{
        chat::{ChatId, MessageId, MessagePart, MessageStatus, SendNow, Submission, ToolStatus},
        llm::{LlmProvider, ModelRequest, ReplyChunk, ReplyStream, RoundEnd},
        message_event_log::MessageEvent,
        tool::{Tool, ToolCall, ToolDefinition, ToolError, ToolOutput},
    },
    infrastructure::events::MemoryEventLog,
    tools::GetTimeTool,
};
use futures_util::{TryStreamExt, stream};
use serde_json::{Value, json};
use tokio::{sync::Notify, time::timeout};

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

async fn collect_events(
    service: &ChatService,
    chat: ChatId,
    reply: MessageId,
    after: Option<&str>,
) -> Vec<MessageEvent> {
    let stream = service
        .events(chat, reply, after.map(str::to_owned))
        .await
        .unwrap();
    let events = stream.map_ok(|(_, event)| event).try_collect();
    timeout(Duration::from_secs(5), events)
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn one_reply_preserves_the_tool_boundary_in_history_and_replay() {
    let clock =
        GetTimeTool::new("Europe/Warsaw", || "2026-12-13T13:37:52Z".parse().unwrap()).unwrap();
    let registry = ToolRegistry::new(vec![Arc::new(clock)]).unwrap();
    let service = chat_service(Arc::new(ScriptedModel), registry).await;

    let chat = service.create_chat("clock".into(), REVISION).await.unwrap();
    let Submission::Started(reply) = service
        .send(
            chat.id,
            "What time is it?".into(),
            MessageId::now_v7(),
            REVISION,
        )
        .await
        .unwrap()
    else {
        panic!("expected a new reply");
    };
    let events = collect_events(&service, chat.id, reply.id, Some("3")).await;
    let history = service.list_messages(chat.id).await.unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].id, reply.id);
    assert_eq!(history[1].status, MessageStatus::Completed);
    assert_eq!(history[1].content, "14:37");
    assert_eq!(history[1].reasoning, "beforeafter");
    assert_eq!(
        json!(history[1].parts),
        json!([
            {"type":"reasoning","text":"before"},
            {"type":"tool","id":"call_1","name":"getTime","status":"completed","result":"2026-12-13 14:37:52 · Europe/Warsaw (UTC+01:00)"},
            {"type":"reasoning","text":"after"},
            {"type":"text","text":"14:37"}
        ])
    );

    let MessagePart::Tool(completed) = &history[1].parts[1] else {
        panic!("missing completed tool");
    };
    let mut running = completed.clone();
    running.status = ToolStatus::Running;
    running.result = None;
    assert_eq!(
        events,
        [
            MessageEvent::Tool(running),
            MessageEvent::Tool(completed.clone()),
            MessageEvent::Reasoning("after".into()),
            MessageEvent::Delta("14:37".into()),
            MessageEvent::Finished,
        ]
    );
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

async fn chat_service(model: Arc<dyn LlmProvider>, registry: ToolRegistry) -> ChatService {
    let log = Arc::new(MemoryEventLog::default());
    let messages = Arc::new(store().await);
    ChatService::new(
        messages.clone(),
        messages.clone(),
        Arc::new(GenerationCoordinator::new(
            messages,
            log.clone(),
            Arc::new(TurnRunner::new(model, registry)),
        )),
        log,
    )
}

async fn exercise_queue(interrupt: bool) {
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

    let service = chat_service(model.clone(), registry).await;
    let chat = service.create_chat("queue".into(), REVISION).await.unwrap();
    let Submission::Started(first) = service
        .send(chat.id, "plan".into(), MessageId::now_v7(), REVISION)
        .await
        .unwrap()
    else {
        panic!("missing first reply");
    };
    wait(if interrupt {
        &tool.entered
    } else {
        &model.entered
    })
    .await;

    let request_id = MessageId::now_v7();
    let prompt = |text: &str| service.send(chat.id, text.to_owned(), request_id, REVISION);
    assert!(matches!(
        prompt("Saturday").await,
        Ok(Submission::Queued(_))
    ));
    assert!(matches!(
        prompt("Saturday").await,
        Ok(Submission::Duplicate(_))
    ));
    assert!(matches!(
        prompt("different").await,
        Err(ChatError::RequestConflict)
    ));

    let Submission::Queued(last) = service
        .send(chat.id, "no museums".into(), MessageId::now_v7(), REVISION)
        .await
        .unwrap()
    else {
        panic!("expected waiting prompt");
    };
    assert_eq!(model.histories.lock().unwrap().len(), 1);

    let send_now = || service.send_now(chat.id, last.id, Some(first.id), REVISION);
    if interrupt {
        assert!(matches!(send_now().await.unwrap(), SendNow::Interrupt(id) if id == first.id));
        wait(&tool.dropped).await;
    } else {
        model.release.notify_one();
    }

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
        let replay = collect_events(&service, chat.id, first.id, Some("3")).await;
        assert_eq!(replay.last(), Some(&MessageEvent::Interrupted));
        assert!(!replay.iter().any(|e| matches!(e, MessageEvent::Delta(_))));
        vec!["plan", "Saturday", "no museums"]
    } else {
        assert_eq!(rows[1].status, MessageStatus::Completed);
        vec!["plan", "answer", "Saturday", "no museums"]
    };
    assert_eq!(model.histories.lock().unwrap()[1], expected);

    assert!(matches!(send_now().await.unwrap(), SendNow::Stale));
    model.release.notify_one();
    let events = collect_events(&service, chat.id, rows[4].id, None).await;
    assert_eq!(events.last(), Some(&MessageEvent::Finished));
    let final_rows = service.list_messages(chat.id).await.unwrap();
    assert_eq!(final_rows[4].status, MessageStatus::Completed);
    assert_eq!(model.histories.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn send_now_drops_a_running_tool_and_starts_one_fresh_reply() {
    exercise_queue(true).await;
}

#[tokio::test]
async fn natural_completion_includes_the_answer_and_all_waiting_prompts() {
    exercise_queue(false).await;
}

#[tokio::test]
async fn stop_pauses_the_queue_and_cannot_cancel_another_reply() {
    let model = Arc::new(QueueModel::default());
    let service = chat_service(model.clone(), ToolRegistry::default()).await;
    let chat = service.create_chat("stop".into(), REVISION).await.unwrap();
    let other = service.create_chat("other".into(), REVISION).await.unwrap();
    let Submission::Started(first) = service
        .send(chat.id, "plan".into(), MessageId::now_v7(), REVISION)
        .await
        .unwrap()
    else {
        panic!("missing first reply");
    };
    wait(&model.entered).await;

    assert!(!service.stop(other.id, first.id));
    let Submission::Queued(queued) = service
        .send(chat.id, "Saturday".into(), MessageId::now_v7(), REVISION)
        .await
        .unwrap()
    else {
        panic!("expected waiting prompt");
    };

    assert!(service.stop(chat.id, first.id));
    let events = collect_events(&service, chat.id, first.id, None).await;
    assert_eq!(events.last(), Some(&MessageEvent::Interrupted));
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

    let SendNow::Started(second) = service
        .send_now(chat.id, queued.id, None, REVISION)
        .await
        .unwrap()
    else {
        panic!("expected the paused queue to resume");
    };
    wait(&model.entered).await;
    assert!(!service.stop(chat.id, first.id));
    assert!(service.stop(chat.id, second.id));
    let events = collect_events(&service, chat.id, second.id, None).await;
    assert_eq!(events.last(), Some(&MessageEvent::Interrupted));
    let rows = service.list_messages(chat.id).await.unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[3].status, MessageStatus::Interrupted);
    assert_eq!(model.histories.lock().unwrap()[1], ["plan", "Saturday"]);
}
