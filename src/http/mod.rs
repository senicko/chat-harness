mod messages;
mod problem;

use std::{path::PathBuf, sync::Arc};

use axum::{Router, http::StatusCode, routing::get};
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::application::chat_service::ChatService;

use self::problem::ProblemDetails;

#[derive(Clone)]
pub struct AppState {
    pub chat_service: Arc<ChatService>,
}

pub fn router(state: AppState) -> Router {
    let assets_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let static_file_service = ServeDir::new(assets_dir).append_index_html_on_directories(true);

    Router::new()
        .route("/health", get(health_handler))
        .nest("/api/v1", api_router())
        .fallback_service(static_file_service)
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}

fn api_router() -> Router<AppState> {
    Router::new()
        .nest("/messages", messages::router())
        .fallback(api_not_found_handler)
}

async fn health_handler() -> &'static str {
    "ok"
}

async fn api_not_found_handler() -> ProblemDetails {
    ProblemDetails::about_blank(StatusCode::NOT_FOUND)
}
