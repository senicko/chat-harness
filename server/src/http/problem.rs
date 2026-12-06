use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::application::chat_service::ChatError;

const CONTENT_TYPE: &str = "application/problem+json";

/// Problem details object as specified in https://www.rfc-editor.org/rfc/rfc9457.html
#[derive(Debug, Serialize)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    problem_type: &'static str,
    title: &'static str,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl ProblemDetails {
    /// A problem with no semantics beyond its status code.
    pub fn about_blank(status: StatusCode) -> Self {
        Self {
            problem_type: "about:blank",
            title: status.canonical_reason().unwrap_or("Unknown Error"),
            status: status.as_u16(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl IntoResponse for ProblemDetails {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        (status, [(header::CONTENT_TYPE, CONTENT_TYPE)], Json(self)).into_response()
    }
}

impl From<ChatError> for ProblemDetails {
    fn from(error: ChatError) -> Self {
        match error {
            ChatError::ChatNotFound(id) => ProblemDetails::about_blank(StatusCode::NOT_FOUND)
                .with_detail(format!("Chat {id} does not exist.")),
            ChatError::ReplyInProgress => ProblemDetails::about_blank(StatusCode::CONFLICT)
                .with_detail("A reply is still being generated in this chat."),
            ChatError::MessageNotFound(id) => ProblemDetails::about_blank(StatusCode::NOT_FOUND)
                .with_detail(format!("Message {id} does not exist or has expired.")),
            ChatError::Unexpected(e) => {
                tracing::error!(error = format!("{e:#}"), "request failed");
                ProblemDetails::about_blank(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}

impl From<JsonRejection> for ProblemDetails {
    fn from(rejection: JsonRejection) -> Self {
        ProblemDetails::about_blank(rejection.status()).with_detail(rejection.body_text())
    }
}

impl From<PathRejection> for ProblemDetails {
    fn from(rejection: PathRejection) -> Self {
        ProblemDetails::about_blank(rejection.status()).with_detail(rejection.body_text())
    }
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use serde_json::{Value, json};

    use super::*;

    async fn render(problem: ProblemDetails) -> (StatusCode, String, Value) {
        let response = problem.into_response();
        let status = response.status();
        let content_type = response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .to_owned();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();

        (status, content_type, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn uses_problem_json_content_type() {
        let (_, content_type, _) = render(ProblemDetails::about_blank(StatusCode::NOT_FOUND)).await;
        assert_eq!(content_type, "application/problem+json");
    }

    #[tokio::test]
    async fn status_member_matches_response_status() {
        let (status, _, body) = render(ProblemDetails::about_blank(StatusCode::NOT_FOUND)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["status"], 404);
    }

    #[tokio::test]
    async fn about_blank_title_is_status_phrase() {
        let (_, _, body) =
            render(ProblemDetails::about_blank(StatusCode::NOT_FOUND).with_detail("gone")).await;
        assert_eq!(
            body,
            json!({
                "type": "about:blank",
                "title": "Not Found",
                "status": 404,
                "detail": "gone"
            })
        );
    }

    #[tokio::test]
    async fn detail_is_omitted_when_absent() {
        let (_, _, body) = render(ProblemDetails::about_blank(
            StatusCode::INTERNAL_SERVER_ERROR,
        ))
        .await;
        assert!(body.get("detail").is_none());
    }

    #[tokio::test]
    async fn unexpected_error_hides_internals() {
        let error = ChatError::Unexpected(anyhow::anyhow!("redis://:password@localhost refused"));
        let (status, _, body) = render(ProblemDetails::from(error)).await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            body,
            json!({
                "type": "about:blank",
                "title": "Internal Server Error",
                "status": 500
            })
        );
    }
}
