use sqlx::PgPool;
use sse::{
    domain::{
        chat::{
            Chat, ChatId, ChatRepository, ChatSummary, InsertExchangeError, Message, MessageId,
            MessagePart, MessageRepository, MessageStatus, ReplyOutcome, ToolActivity, ToolStatus,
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
        id: MessageId::now_v7(),
        chat_id,
        role: Role::User,
        content: prompt.to_owned(),
        reasoning: String::new(),
        parts: Vec::new(),
        status: MessageStatus::Completed,
    };

    let reply = Message {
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

    messages.insert_exchange(&prompt, &reply).await.unwrap();
    assert_eq!(
        chats.list().await.unwrap(),
        vec![ChatSummary {
            chat: chat.clone(),
            generating: true,
        }]
    );

    messages
        .finish(
            reply.id,
            &[MessagePart::Text { text: "hi".into() }],
            ReplyOutcome::Completed,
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

    messages.insert_exchange(&prompt, &reply).await.unwrap();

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
        .finish(reply.id, &reply.parts, ReplyOutcome::Completed)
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
        .insert_exchange(&first_prompt, &first_reply)
        .await
        .unwrap();

    let result = messages
        .insert_exchange(&second_prompt, &second_reply)
        .await;

    assert!(matches!(result, Err(InsertExchangeError::ReplyInProgress)));
    assert_eq!(messages.list(chat.id).await.unwrap().len(), 2);
}

#[sqlx::test]
async fn failing_generating_replies_unblocks_chat(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let messages = PostgresMessageRepository::new(pool);
    let (first_prompt, first_reply) = exchange(chat.id, "first");
    let (second_prompt, second_reply) = exchange(chat.id, "second");

    messages
        .insert_exchange(&first_prompt, &first_reply)
        .await
        .unwrap();

    assert_eq!(
        messages.fail_all_generating().await.unwrap(),
        vec![first_reply.id]
    );
    messages
        .insert_exchange(&second_prompt, &second_reply)
        .await
        .unwrap();
}

#[sqlx::test]
async fn finished_reply_cannot_change(pool: PgPool) {
    let chat = create_chat(&pool, "chat").await;
    let messages = PostgresMessageRepository::new(pool);
    let (prompt, reply) = exchange(chat.id, "hello");

    messages.insert_exchange(&prompt, &reply).await.unwrap();
    messages
        .finish(reply.id, &[], ReplyOutcome::Failed)
        .await
        .unwrap();

    assert!(
        messages
            .finish(reply.id, &[], ReplyOutcome::Completed)
            .await
            .is_err()
    );
    assert!(
        messages
            .finish(reply.id, &[], ReplyOutcome::Failed)
            .await
            .is_err()
    );
}
