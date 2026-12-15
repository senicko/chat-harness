mod common;

use common::{REVISION, store};
use engine::{
    domain::{
        chat::{
            Chat, ChatId, ChatRepository, ChatSummary, Message, MessageId, MessagePart,
            MessageRepository, MessageStatus, ReplyOutcome, SendNow, Submission, ToolActivity,
            ToolStatus,
        },
        llm::Role,
    },
    infrastructure::persistence::SqliteStore,
};

async fn create_chat(store: &SqliteStore, title: &str) -> Chat {
    let chat = Chat {
        id: ChatId::now_v7(),
        title: title.to_owned(),
    };

    store.create(&chat, REVISION).await.unwrap();

    chat
}

fn idle(chat: Chat) -> ChatSummary {
    ChatSummary {
        chat,
        generating: false,
    }
}

fn exchange(chat_id: ChatId, prompt: &str) -> (Message, Message) {
    let prompt = Message {
        client_request_id: Some(MessageId::now_v7()),
        id: MessageId::now_v7(),
        chat_id,
        role: Role::User,
        content: prompt.to_owned(),
        reasoning: String::new(),
        parts: Vec::new(),
        status: MessageStatus::Completed,
    };

    let reply = Message {
        client_request_id: None,
        id: MessageId::now_v7(),
        chat_id,
        role: Role::Assistant,
        content: String::new(),
        reasoning: String::new(),
        parts: Vec::new(),
        status: MessageStatus::Generating,
    };

    (prompt, reply)
}

#[tokio::test]
async fn chats_are_listed_newest_first() {
    let store = store().await;
    let older = create_chat(&store, "older").await;
    let newer = create_chat(&store, "newer").await;

    assert_eq!(
        store.list_chats().await.unwrap(),
        vec![idle(newer), idle(older.clone())]
    );
    assert_eq!(store.find_chat(older.id).await.unwrap(), Some(older));
    assert_eq!(store.find_chat(ChatId::now_v7()).await.unwrap(), None);
}

#[tokio::test]
async fn chats_are_listed_as_generating_until_reply_finishes() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (prompt, reply) = exchange(chat.id, "hello");

    store.submit(&prompt, reply.id, REVISION).await.unwrap();
    assert_eq!(
        store.list_chats().await.unwrap(),
        vec![ChatSummary {
            chat: chat.clone(),
            generating: true,
        }]
    );

    store
        .finish_and_advance(
            chat.id,
            reply.id,
            &[MessagePart::Text { text: "hi".into() }],
            ReplyOutcome::Completed,
            MessageId::now_v7(),
        )
        .await
        .unwrap();
    assert_eq!(store.list_chats().await.unwrap(), vec![idle(chat)]);
}

#[tokio::test]
async fn completed_exchange_is_listed_in_order() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (prompt, mut reply) = exchange(chat.id, "hello");

    store.submit(&prompt, reply.id, REVISION).await.unwrap();

    reply.parts = vec![
        MessagePart::Reasoning { text: "a ".into() },
        MessagePart::Tool(ToolActivity {
            id: "call_1".into(),
            name: "getTime".into(),
            status: ToolStatus::Completed,
            result: None,
        }),
        MessagePart::Reasoning {
            text: "greeting".into(),
        },
        MessagePart::Text { text: "hi".into() },
    ];
    store
        .finish_and_advance(
            chat.id,
            reply.id,
            &reply.parts,
            ReplyOutcome::Completed,
            MessageId::now_v7(),
        )
        .await
        .unwrap();

    reply.content = "hi".to_owned();
    reply.reasoning = "a greeting".to_owned();
    reply.status = MessageStatus::Completed;
    assert_eq!(store.find(reply.id).await.unwrap(), Some(reply.clone()));
    assert_eq!(store.list(chat.id).await.unwrap(), vec![prompt, reply]);
}

#[tokio::test]
async fn stale_model_revisions_reject_new_prompts_but_allow_retries() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (prompt, reply) = exchange(chat.id, "hello");
    let stale = uuid::Uuid::now_v7();

    let error = store.submit(&prompt, reply.id, stale).await.unwrap_err();
    assert!(error.is::<engine::domain::inference::SelectionConflict>());
    assert!(store.list(chat.id).await.unwrap().is_empty());

    store.submit(&prompt, reply.id, REVISION).await.unwrap();
    let retry = store
        .submit(&prompt, MessageId::now_v7(), stale)
        .await
        .unwrap();
    assert!(matches!(retry, Submission::Duplicate(row) if row.id == prompt.id));
    assert_eq!(store.list(chat.id).await.unwrap().len(), 2);
}

#[tokio::test]
async fn only_one_reply_generates_per_chat() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (first_prompt, first_reply) = exchange(chat.id, "first");
    let (second_prompt, second_reply) = exchange(chat.id, "second");

    store
        .submit(&first_prompt, first_reply.id, REVISION)
        .await
        .unwrap();

    let result = store
        .submit(&second_prompt, second_reply.id, REVISION)
        .await;

    assert!(matches!(result.unwrap(), Submission::Queued(_)));
    let rows = store.list(chat.id).await.unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2].status, MessageStatus::Queued);
    assert!(matches!(
        store
            .send_now(
                chat.id,
                second_prompt.id,
                Some(second_reply.id),
                MessageId::now_v7(),
                REVISION
            )
            .await
            .unwrap(),
        SendNow::Stale
    ));
}

#[tokio::test]
async fn failing_generating_replies_unblocks_chat() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (first_prompt, first_reply) = exchange(chat.id, "first");
    let (second_prompt, second_reply) = exchange(chat.id, "second");

    store
        .submit(&first_prompt, first_reply.id, REVISION)
        .await
        .unwrap();

    assert_eq!(
        store.fail_all_generating().await.unwrap(),
        vec![first_reply.id]
    );
    store
        .submit(&second_prompt, second_reply.id, REVISION)
        .await
        .unwrap();
}

#[tokio::test]
async fn finished_reply_cannot_change() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (prompt, reply) = exchange(chat.id, "hello");

    store.submit(&prompt, reply.id, REVISION).await.unwrap();
    store
        .finish_and_advance(
            chat.id,
            reply.id,
            &[],
            ReplyOutcome::Failed,
            MessageId::now_v7(),
        )
        .await
        .unwrap();

    assert!(
        store
            .finish_and_advance(
                chat.id,
                reply.id,
                &[],
                ReplyOutcome::Completed,
                MessageId::now_v7()
            )
            .await
            .is_err()
    );
    assert!(
        store
            .finish_and_advance(
                chat.id,
                reply.id,
                &[],
                ReplyOutcome::Failed,
                MessageId::now_v7()
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn racing_submission_and_completion_cannot_strand_a_prompt() {
    let store = store().await;
    let chat = create_chat(&store, "race").await;
    let (prompt, reply) = exchange(chat.id, "first");
    let (followup, candidate) = exchange(chat.id, "next");
    store.submit(&prompt, reply.id, REVISION).await.unwrap();

    let (submitted, advanced) = tokio::join!(
        store.submit(&followup, candidate.id, REVISION),
        store.finish_and_advance(
            chat.id,
            reply.id,
            &[],
            ReplyOutcome::Completed,
            MessageId::now_v7()
        )
    );
    assert!(matches!(
        (submitted.unwrap(), advanced.unwrap()),
        (Submission::Started(_), None) | (Submission::Queued(_), Some(_))
    ));

    let rows = store.list(chat.id).await.unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2], followup);
    assert_eq!(rows[3].status, MessageStatus::Generating);
}

#[tokio::test]
async fn restart_preserves_waiting_prompts_until_resumed_once() {
    let store = store().await;
    let chat = create_chat(&store, "paused").await;
    let (prompt, reply) = exchange(chat.id, "first");
    let (followup, candidate) = exchange(chat.id, "next");
    store.submit(&prompt, reply.id, REVISION).await.unwrap();
    store
        .submit(&followup, candidate.id, REVISION)
        .await
        .unwrap();

    assert_eq!(store.fail_all_generating().await.unwrap(), [reply.id]);
    assert_eq!(
        store.list(chat.id).await.unwrap()[2].status,
        MessageStatus::Queued
    );
    let resume = || store.send_now(chat.id, followup.id, None, MessageId::now_v7(), REVISION);
    assert!(matches!(resume().await.unwrap(), SendNow::Started(_)));
    assert!(matches!(resume().await.unwrap(), SendNow::Stale));
}

#[tokio::test]
async fn failed_reply_leaves_batch_for_an_explicit_resume() {
    let store = store().await;
    let chat = create_chat(&store, "paused").await;
    let (prompt, reply) = exchange(chat.id, "first");
    let (followup, candidate) = exchange(chat.id, "next");
    store.submit(&prompt, reply.id, REVISION).await.unwrap();
    store
        .submit(&followup, candidate.id, REVISION)
        .await
        .unwrap();

    let next = store
        .finish_and_advance(chat.id, reply.id, &[], ReplyOutcome::Failed, candidate.id)
        .await
        .unwrap();
    assert!(next.is_none());
    let rows = store.list(chat.id).await.unwrap();
    assert_eq!(rows[1].status, MessageStatus::Failed);
    assert_eq!(rows[2].status, MessageStatus::Queued);
    assert!(matches!(
        store
            .send_now(chat.id, followup.id, Some(reply.id), candidate.id, REVISION)
            .await
            .unwrap(),
        SendNow::Stale
    ));
    assert!(matches!(
        store
            .send_now(chat.id, followup.id, None, candidate.id, REVISION)
            .await
            .unwrap(),
        SendNow::Started(_)
    ));
}
