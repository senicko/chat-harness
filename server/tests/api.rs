mod common;

use axum::http::StatusCode;

use self::common::{app, send};

const PROBLEM_JSON: Option<&str> = Some("application/problem+json");

#[tokio::test]
async fn health_is_outside_api_prefix() {
    let response = send(app(), "GET", "/health").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, "ok");
}

#[tokio::test]
async fn unknown_message_is_not_found() {
    let response = send(
        app(),
        "GET",
        "/api/v1/chats/0194a1b2-0000-7000-8000-000000000000/messages/0194a1b2-0000-7000-8000-000000000001/events",
    )
    .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.content_type.as_deref(), PROBLEM_JSON);
}

#[tokio::test]
async fn unknown_api_path_is_problem() {
    let response = send(app(), "GET", "/api/v1/nope").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.content_type.as_deref(), PROBLEM_JSON);
}

#[tokio::test]
async fn chats_start_empty() {
    let response = send(app(), "GET", "/api/v1/chats").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, "[]");
}

#[tokio::test]
async fn unknown_chat_is_not_found() {
    let response = send(
        app(),
        "GET",
        "/api/v1/chats/0194a1b2-0000-7000-8000-000000000000/messages",
    )
    .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.content_type.as_deref(), PROBLEM_JSON);
}
