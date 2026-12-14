use sqlx::PgPool;
use sse::{
    domain::{
        chat::{
            Chat, ChatId, ChatRepository, ChatSummary, Message, MessageId, MessagePart,
            MessageRepository, MessageStatus, ReplyOutcome, SendNow, Submission, ToolActivity,
            ToolStatus,
        },
        llm::Role,
    },
    infrastructure::postgres::{PostgresChatRepository, PostgresMessageRepository},
};

async fn create_chat(pool: &PgPool, title: &str) -> Chat {
    let chat = Chat {
        id: ChatId::now_v7(),
        title: title.to_owned(),
    };

    PostgresChatRepository::new(pool.clone())
        .create(&chat)
        .await
        .unwrap();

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
        client_request_id: None,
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

#[sqlx::test]
async fn chats_are_listed_newest_first(pool: PgPool) {
    let older = create_chat(&pool, "older").await;
    let newer = create_chat(&pool, "newer").await;
    let chats = PostgresChatRepository::new(pool);

    assert_eq!(
        chats.list().await.unwrap(),
        vec![idle(newer), idle(older.clone())]
    );
    assert_eq!(chats.find(older.id).await.unwrap(), Some(older));
    assert_eq!(chats.find(ChatId::now_v7()).await.unwrap(), None);
}

#[sqlx::test]
async fn chats_are_listed_as_generating_until_reply_finishes(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let chats = PostgresChatRepository::new(pool.clone());
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, reply) = exchange(chat.id, "hello");

    messages.submit(&prompt, reply.id).await.unwrap();
    assert_eq!(
        chats.list().await.unwrap(),
        vec![ChatSummary {
            chat: chat.clone(),
            generating: true,
        }]
    );

    messages
        .finish_and_advance(
            chat.id,
            reply.id,
            &[MessagePart::Text { text: "hi".into() }],
            ReplyOutcome::Completed,
            MessageId::now_v7(),
        )
        .await
        .unwrap();
    assert_eq!(chats.list().await.unwrap(), vec![idle(chat)]);
}

#[sqlx::test]
async fn completed_exchange_is_listed_in_order(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, mut reply) = exchange(chat.id, "hello");

    messages.submit(&prompt, reply.id).await.unwrap();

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
    messages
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
    assert_eq!(messages.find(reply.id).await.unwrap(), Some(reply.clone()));
    assert_eq!(messages.list(chat.id).await.unwrap(), vec![prompt, reply]);
}

#[sqlx::test]
async fn only_one_reply_generates_per_chat(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let messages = PostgresMessageRepository::new(pool);
    let (first_prompt, first_reply) = exchange(chat.id, "first");
    let (second_prompt, second_reply) = exchange(chat.id, "second");

    messages
        .submit(&first_prompt, first_reply.id)
        .await
        .unwrap();

    let result = messages.submit(&second_prompt, second_reply.id).await;

    assert!(matches!(result.unwrap(), Submission::Queued(_)));
    let rows = messages.list(chat.id).await.unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2].status, MessageStatus::Queued);
    assert!(matches!(
        messages
            .send_now(
                chat.id,
                second_prompt.id,
                Some(second_reply.id),
                MessageId::now_v7()
            )
            .await
            .unwrap(),
        SendNow::Stale
    ));
}

#[sqlx::test]
async fn failing_generating_replies_unblocks_chat(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let messages = PostgresMessageRepository::new(pool);
    let (first_prompt, first_reply) = exchange(chat.id, "first");
    let (second_prompt, second_reply) = exchange(chat.id, "second");

    messages
        .submit(&first_prompt, first_reply.id)
        .await
        .unwrap();

    assert_eq!(
        messages.fail_all_generating().await.unwrap(),
        vec![first_reply.id]
    );
    messages
        .submit(&second_prompt, second_reply.id)
        .await
        .unwrap();
}

#[sqlx::test]
async fn finished_reply_cannot_change(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, reply) = exchange(chat.id, "hello");

    messages.submit(&prompt, reply.id).await.unwrap();
    messages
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
        messages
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
        messages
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

#[sqlx::test]
async fn racing_submission_and_completion_cannot_strand_a_prompt(pool: PgPool) {
    let chat = create_chat(&pool, "race").await;
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, reply) = exchange(chat.id, "first");
    let (followup, candidate) = exchange(chat.id, "next");
    messages.submit(&prompt, reply.id).await.unwrap();

    let (submitted, advanced) = tokio::join!(
        messages.submit(&followup, candidate.id),
        messages.finish_and_advance(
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

    let rows = messages.list(chat.id).await.unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[2], followup);
    assert_eq!(rows[3].status, MessageStatus::Generating);
}

#[sqlx::test]
async fn restart_preserves_waiting_prompts_until_resumed_once(pool: PgPool) {
    let chat = create_chat(&pool, "paused").await;
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, reply) = exchange(chat.id, "first");
    let (followup, candidate) = exchange(chat.id, "next");
    messages.submit(&prompt, reply.id).await.unwrap();
    messages.submit(&followup, candidate.id).await.unwrap();

    assert_eq!(messages.fail_all_generating().await.unwrap(), [reply.id]);
    assert_eq!(
        messages.list(chat.id).await.unwrap()[2].status,
        MessageStatus::Queued
    );
    let resume = || messages.send_now(chat.id, followup.id, None, MessageId::now_v7());
    assert!(matches!(resume().await.unwrap(), SendNow::Started(_)));
    assert!(matches!(resume().await.unwrap(), SendNow::Stale));
}

#[sqlx::test]
async fn failed_reply_leaves_batch_for_an_explicit_resume(pool: PgPool) {
    let chat = create_chat(&pool, "paused").await;
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, reply) = exchange(chat.id, "first");
    let (followup, candidate) = exchange(chat.id, "next");
    messages.submit(&prompt, reply.id).await.unwrap();
    messages.submit(&followup, candidate.id).await.unwrap();

    let next = messages
        .finish_and_advance(chat.id, reply.id, &[], ReplyOutcome::Failed, candidate.id)
        .await
        .unwrap();
    assert!(next.is_none());
    let rows = messages.list(chat.id).await.unwrap();
    assert_eq!(rows[1].status, MessageStatus::Failed);
    assert_eq!(rows[2].status, MessageStatus::Queued);
    assert!(matches!(
        messages
            .send_now(chat.id, followup.id, Some(reply.id), candidate.id)
            .await
            .unwrap(),
        SendNow::Stale
    ));
    assert!(matches!(
        messages
            .send_now(chat.id, followup.id, None, candidate.id)
            .await
            .unwrap(),
        SendNow::Started(_)
    ));
}
