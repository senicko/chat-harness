mod common;

use axum::http::StatusCode;

use self::common::{ALLOWED_ORIGIN, app, get_from, preflight, send};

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

const CHAT: &str = "/api/v1/chats/0194a1b2-0000-7000-8000-000000000000";
const EVENTS: &str = "/api/v1/chats/0194a1b2-0000-7000-8000-000000000000/messages/0194a1b2-0000-7000-8000-000000000001/events";

#[tokio::test]
async fn allowed_origin_passes_preflight_for_creating_a_chat() {
    let allowed = preflight(
        app(),
        "/api/v1/chats",
        ALLOWED_ORIGIN,
        "POST",
        "content-type",
    )
    .await;

    assert_eq!(allowed.as_deref(), Some(ALLOWED_ORIGIN));
}

#[tokio::test]
async fn allowed_origin_passes_preflight_for_sending_a_message() {
    let uri = format!("{CHAT}/messages");
    let allowed = preflight(app(), &uri, ALLOWED_ORIGIN, "POST", "content-type").await;

    assert_eq!(allowed.as_deref(), Some(ALLOWED_ORIGIN));
}

#[tokio::test]
async fn allowed_origin_passes_preflight_for_resuming_events() {
    let allowed = preflight(app(), EVENTS, ALLOWED_ORIGIN, "GET", "last-event-id").await;

    assert_eq!(allowed.as_deref(), Some(ALLOWED_ORIGIN));
}

#[tokio::test]
async fn other_origin_fails_preflight() {
    let allowed = preflight(
        app(),
        "/api/v1/chats",
        "https://example.com",
        "POST",
        "content-type",
    )
    .await;

    assert_eq!(allowed, None);
}

#[tokio::test]
async fn allowed_origin_reads_responses() {
    let allowed = get_from(app(), "/api/v1/chats", ALLOWED_ORIGIN).await;

    assert_eq!(allowed.as_deref(), Some(ALLOWED_ORIGIN));
}

#[tokio::test]
async fn allowed_origin_reads_problems() {
    let uri = format!("{CHAT}/messages");

    for uri in [uri.as_str(), EVENTS, "/api/v1/nope"] {
        let allowed = get_from(app(), uri, ALLOWED_ORIGIN).await;

        assert_eq!(allowed.as_deref(), Some(ALLOWED_ORIGIN), "{uri}");
    }
}

#[tokio::test]
async fn other_origin_cannot_read_responses() {
    let allowed = get_from(app(), "/api/v1/chats", "https://example.com").await;

    assert_eq!(allowed, None);
}
