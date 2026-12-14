mod chats;
mod problem;

use std::sync::Arc;

use axum::{
    Router,
    http::{HeaderName, HeaderValue, Method, StatusCode, header},
    routing::get,
};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};

use crate::application::chat_service::ChatService;

use self::problem::ProblemDetails;

#[derive(Clone)]
pub struct AppState {
    pub chat_service: Arc<ChatService>,
}

/// Builds the HTTP API. Browsers may call it from its own origin and from cors_allowed_origins.
pub fn router(state: AppState, cors_allowed_origins: Vec<HeaderValue>) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .nest("/api/v1", api_router())
        .with_state(state)
        .layer(cors_layer(cors_allowed_origins))
        .layer(TraceLayer::new_for_http())
}

fn cors_layer(allowed_origins: Vec<HeaderValue>) -> CorsLayer {
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([
            header::CONTENT_TYPE,
            HeaderName::from_static("last-event-id"),
        ])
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
