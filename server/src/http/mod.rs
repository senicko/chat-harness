mod chats;
mod problem;

use std::sync::Arc;

use axum::{Router, http::StatusCode, routing::get};
use tower_http::trace::TraceLayer;

use crate::application::chat_service::ChatService;

use self::problem::ProblemDetails;

#[derive(Clone)]
pub struct AppState {
    pub chat_service: Arc<ChatService>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .nest("/api/v1", api_router())
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}

fn api_router() -> Router<AppState> {
    Router::new()
        .nest("/chats", chats::router())
        .fallback(api_not_found_handler)
}

async fn health_handler() -> &'static str {
    "ok"
}

async fn api_not_found_handler() -> ProblemDetails {
    ProblemDetails::about_blank(StatusCode::NOT_FOUND)
}
