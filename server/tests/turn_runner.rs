use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures_util::stream;
use serde_json::json;
use sse::{
    application::{
        reply_writer::ReplyWriter, tool_registry::ToolRegistry, turn_runner::TurnRunner,
    },
    domain::{
        chat::{MessageId, ToolActivity, ToolStatus},
        llm::{
            ChatMessage, LlmProvider, ModelRequest, ReplyChunk, ReplyStream, Role, RoundEnd,
            ToolChoice, ToolExchange,
        },
        message_event_log::{EntryId, MessageEvent, MessageEventLog, MessageEventStream},
        tool::ToolCall,
    },
    infrastructure::clock::GetTimeTool,
};

struct Script {
    rounds: Vec<Vec<ReplyChunk>>,
    requests: Mutex<Vec<(ToolChoice, Vec<ToolExchange>)>>,
}

#[async_trait]
impl LlmProvider for Script {
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        assert_eq!(request.history.len(), 1);
        assert_eq!(request.tools.len(), 1);
        assert_eq!(request.tools[0].name, "getTime");

        let mut requests = self.requests.lock().unwrap();
        let round = &self.rounds[requests.len()];
        requests.push((request.choice, request.exchanges.to_vec()));

        Ok(Box::pin(stream::iter(round.clone().into_iter().map(Ok))))
    }
}

#[derive(Default)]
struct Log(Mutex<Vec<MessageEvent>>);

#[async_trait]
impl MessageEventLog for Log {
    async fn append(&self, _: MessageId, event: &MessageEvent) -> anyhow::Result<EntryId> {
        let mut events = self.0.lock().unwrap();
        events.push(event.clone());
        Ok(events.len().to_string())
    }

    async fn exists(&self, _: MessageId) -> anyhow::Result<bool> {
        unreachable!()
    }

    fn read(&self, _: MessageId, _: Option<EntryId>) -> MessageEventStream {
        unreachable!()
    }
}

fn call(id: &str, arguments: &str) -> ReplyChunk {
    ReplyChunk::End(RoundEnd::Call(ToolCall {
        id: id.into(),
        name: "getTime".into(),
        arguments_json: arguments.into(),
    }))
}

fn tool_event(status: ToolStatus) -> MessageEvent {
    MessageEvent::Tool(ToolActivity {
        id: "c1".into(),
        name: "getTime".into(),
        status,
        result: (status == ToolStatus::Completed)
            .then(|| "2026-12-13 14:37:52 · Europe/Warsaw (UTC+01:00)".into()),
    })
}

fn clock() -> Arc<GetTimeTool> {
    Arc::new(GetTimeTool::new("Europe/Warsaw", || "2026-12-13T13:37:52Z".parse().unwrap()).unwrap())
}

struct Run {
    result: anyhow::Result<()>,
    events: Vec<MessageEvent>,
    requests: Vec<(ToolChoice, Vec<ToolExchange>)>,
}

async fn run(rounds: Vec<Vec<ReplyChunk>>) -> Run {
    let provider = Arc::new(Script {
        rounds,
        requests: Mutex::default(),
    });
    let runner = TurnRunner::new(provider.clone(), ToolRegistry::new(vec![clock()]).unwrap());

    let log = Log::default();
    let mut writer = ReplyWriter::new(MessageId::now_v7(), &log);
    let history = vec![ChatMessage {
        role: Role::User,
        content: "What time is it?".into(),
    }];

    let result = runner.run(history, &mut writer).await;

    Run {
        result,
        events: log.0.into_inner().unwrap(),
        requests: provider.requests.lock().unwrap().clone(),
    }
}

#[test]
fn rejects_duplicate_tool_names() {
    assert!(ToolRegistry::new(vec![clock(), clock()]).is_err());
}

#[tokio::test]
async fn exposes_the_clock_and_keeps_results_in_the_private_transcript() {
    let turn = run(vec![
        vec![ReplyChunk::Reasoning("before".into()), call("c1", "{}")],
        vec![
            ReplyChunk::Reasoning("after".into()),
            ReplyChunk::Content("14:37".into()),
            ReplyChunk::End(RoundEnd::Answer),
        ],
    ])
    .await;

    turn.result.unwrap();
    assert_eq!(
        turn.events,
        [
            MessageEvent::Reasoning("before".into()),
            tool_event(ToolStatus::Running),
            tool_event(ToolStatus::Completed),
            MessageEvent::Reasoning("after".into()),
            MessageEvent::Delta("14:37".into())
        ]
    );
    assert_eq!(turn.requests.len(), 2);
    assert_eq!(turn.requests[0], (ToolChoice::Auto, vec![]));

    let observation = &turn.requests[1].1[0];
    assert_eq!(observation.call.id, "c1");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&observation.result_json).unwrap(),
        json!({
            "timeZone":"Europe/Warsaw","localTime":"2026-12-13T14:37:52+01:00","utcTime":"2026-12-13T13:37:52Z"
        })
    );
}

#[tokio::test]
async fn ordinary_answer_needs_no_tool() {
    let turn = run(vec![vec![
        ReplyChunk::Content("4".into()),
        ReplyChunk::End(RoundEnd::Answer),
    ]])
    .await;

    turn.result.unwrap();
    assert_eq!(turn.events, [MessageEvent::Delta("4".into())]);
}

#[tokio::test]
async fn invalid_zone_is_reported_as_a_failed_tool_before_the_final_answer() {
    let turn = run(vec![
        vec![call("c1", r#"{"timeZone":"no/such/zone"}"#)],
        vec![
            ReplyChunk::Content("Unknown zone".into()),
            ReplyChunk::End(RoundEnd::Answer),
        ],
    ])
    .await;

    turn.result.unwrap();
    assert_eq!(turn.requests[1].0, ToolChoice::None);
    assert_eq!(
        turn.events,
        [
            tool_event(ToolStatus::Running),
            tool_event(ToolStatus::Failed),
            MessageEvent::Delta("Unknown zone".into())
        ]
    );
}

#[tokio::test]
async fn rejects_incomplete_and_malformed_rounds_before_execution() {
    for round in [
        vec![],
        vec![ReplyChunk::End(RoundEnd::Answer)],
        vec![call("c1", "{}"), ReplyChunk::End(RoundEnd::Answer)],
        vec![call("c1", "[1]")],
        vec![call("c1", "{")],
        vec![call("", "{}")],
        vec![call("id\0", "{}")],
        vec![ReplyChunk::End(RoundEnd::Call(ToolCall {
            id: "x".into(),
            name: "other".into(),
            arguments_json: "{}".into(),
        }))],
    ] {
        let turn = run(vec![round]).await;
        assert!(turn.result.is_err());
        assert!(turn.events.is_empty());
    }
}

#[tokio::test]
async fn duplicate_calls_cannot_execute_twice() {
    let turn = run(vec![vec![call("c1", "{}")], vec![call("c1", "{}")]]).await;

    assert!(turn.result.is_err());
    assert_eq!(
        turn.events,
        [
            tool_event(ToolStatus::Running),
            tool_event(ToolStatus::Completed)
        ]
    );
}

#[tokio::test]
async fn budget_forces_a_final_answer_and_rejects_another_call() {
    let turn = run((1..=4)
        .map(|id| vec![call(&id.to_string(), "{}")])
        .collect())
    .await;

    assert!(turn.result.is_err());
    assert_eq!(turn.requests[3].0, ToolChoice::None);
    assert_eq!(turn.events.len(), 6);
}
