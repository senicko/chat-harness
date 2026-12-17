mod common;

use common::{REVISION, store};
use engine::{
    domain::{
        chat::{
            Chat, ChatDeletion, ChatId, ChatRepository, ChatSummary, Message, MessageId,
            MessagePart, MessageRepository, MessageStatus, ReplyOutcome, Role, SendNow, Submission,
            ToolActivity, ToolStatus,
        },
        inference::{
            Connection, ContextSize, InferenceStore, Profile, Provider, Selection, llm::Thinking,
        },
    },
    infrastructure::persistence::SqliteStore,
};
use uuid::Uuid;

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
async fn archiving_moves_a_chat_out_of_the_list_and_keeps_its_first_archive_time() {
    let store = store().await;
    let kept = create_chat(&store, "kept").await;
    let archived = create_chat(&store, "archived").await;

    assert!(store.set_archived(archived.id, true).await.unwrap());
    let listed = store.list_archived().await.unwrap();
    assert_eq!(store.list_chats().await.unwrap(), vec![idle(kept)]);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].chat, archived);

    assert!(store.set_archived(archived.id, true).await.unwrap());
    assert_eq!(store.list_archived().await.unwrap(), listed);

    assert!(store.set_archived(archived.id, false).await.unwrap());
    assert!(store.list_archived().await.unwrap().is_empty());
    assert!(!store.set_archived(ChatId::now_v7(), true).await.unwrap());
}

#[tokio::test]
async fn deleting_a_chat_removes_its_messages() {
    let store = store().await;
    let chat = create_chat(&store, "chat").await;
    let (prompt, reply) = exchange(chat.id, "hello");

    store.submit(&prompt, reply.id, REVISION).await.unwrap();

    assert_eq!(store.delete(chat.id).await.unwrap(), ChatDeletion::Busy);
    assert!(store.find(prompt.id).await.unwrap().is_some());

    store
        .finish_and_advance(
            chat.id,
            reply.id,
            &[],
            ReplyOutcome::Completed,
            MessageId::now_v7(),
        )
        .await
        .unwrap();

    assert_eq!(store.delete(chat.id).await.unwrap(), ChatDeletion::Deleted);
    assert_eq!(store.find_chat(chat.id).await.unwrap(), None);
    assert_eq!(store.find(prompt.id).await.unwrap(), None);
    assert_eq!(store.delete(chat.id).await.unwrap(), ChatDeletion::NotFound);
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
            details: None,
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

fn connection() -> Connection {
    Connection {
        id: Uuid::now_v7(),
        provider: Provider::Custom,
        endpoint: "https://example.invalid/v1".into(),
        credential: None,
    }
}

fn remote(connection: &Connection, model: &str) -> Profile {
    Profile {
        selection: Selection {
            revision: Uuid::now_v7(),
            provider: connection.provider,
            endpoint: connection.endpoint.clone(),
            model: model.into(),
            has_key: false,
        },
        credential: None,
        connection: Some(connection.id),
    }
}

#[tokio::test]
async fn the_fact_reading_model_starts_as_the_first_default_and_follows_its_replacement() {
    let store = store().await;
    let server = connection();
    let small = remote(&server, "small");
    let replacement = remote(&server, "small v2");
    store
        .add_connection(&server, std::slice::from_ref(&small))
        .await
        .unwrap();

    let first = store.extraction().await.unwrap().unwrap();
    assert_eq!(first.selection.revision, REVISION);

    store
        .choose_extraction(small.selection.revision)
        .await
        .unwrap();
    store
        .update_connection(
            &server,
            &[(small.selection.revision, replacement.clone())],
            false,
        )
        .await
        .unwrap();

    let chosen = store.extraction().await.unwrap().unwrap();
    assert_eq!(chosen.selection.revision, replacement.selection.revision);

    store.unlist(replacement.selection.revision).await.unwrap();
    assert!(store.extraction().await.unwrap().is_none());
    assert!(
        store
            .choose_extraction(replacement.selection.revision)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn connections_keep_their_models_pins_and_provider() {
    let store = store().await;
    let hosted = Connection {
        provider: Provider::Anthropic,
        endpoint: "https://api.anthropic.com/v1/messages".into(),
        credential: Some(Uuid::now_v7()),
        ..connection()
    };
    let sonnet = remote(&hosted, "sonnet");
    let haiku = remote(&hosted, "haiku");
    store
        .add_connection(&hosted, &[sonnet.clone(), haiku.clone()])
        .await
        .unwrap();

    let saved = store.connection(hosted.id).await.unwrap();
    assert_eq!(saved.provider, Provider::Anthropic);
    assert_eq!(saved.credential, hosted.credential);
    assert_eq!(store.connections().await.unwrap().len(), 1);

    store
        .set_pinned(haiku.selection.revision, false)
        .await
        .unwrap();

    let renamed = remote(&hosted, "haiku");
    store
        .update_connection(
            &hosted,
            &[(haiku.selection.revision, renamed.clone())],
            true,
        )
        .await
        .unwrap();

    let library = store.library().await.unwrap();
    let pins: Vec<_> = library
        .iter()
        .filter(|entry| entry.connection == Some(hosted.id))
        .map(|entry| (entry.selection.revision, entry.pinned))
        .collect();
    assert_eq!(
        pins,
        [
            (sonnet.selection.revision, true),
            (renamed.selection.revision, false)
        ]
    );

    store.remove_connection(hosted.id).await.unwrap();

    assert!(store.connections().await.unwrap().is_empty());
    assert!(
        store
            .library()
            .await
            .unwrap()
            .iter()
            .all(|entry| entry.connection.is_none())
    );
    assert!(
        store
            .set_pinned(sonnet.selection.revision, true)
            .await
            .is_err()
    );
    assert!(store.remove_connection(hosted.id).await.is_err());
}

#[tokio::test]
async fn the_thinking_level_starts_automatic_and_is_kept() {
    let store = store().await;

    assert_eq!(store.thinking().await.unwrap(), Thinking::Auto);

    store.set_thinking(Thinking::Low).await.unwrap();

    assert_eq!(store.thinking().await.unwrap(), Thinking::Low);
}

#[tokio::test]
async fn the_context_size_starts_at_auto_and_is_kept() {
    let store = store().await;
    let larger = ContextSize::Fixed(32_768);

    assert_eq!(store.context_size().await.unwrap(), ContextSize::Auto);

    store.set_context_size(larger).await.unwrap();

    assert_eq!(store.context_size().await.unwrap(), larger);

    store.set_context_size(ContextSize::Auto).await.unwrap();

    assert_eq!(store.context_size().await.unwrap(), ContextSize::Auto);
}

#[test]
fn only_listed_context_sizes_can_be_chosen() {
    assert_eq!(ContextSize::try_from(None), Ok(ContextSize::Auto));
    assert!(ContextSize::try_from(Some(131_072)).is_ok());
    assert!(ContextSize::try_from(Some(10_000)).is_err());
}
