use std::time::Duration;

use anyhow::{Context, anyhow};
use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response, StatusCode, Url};
use serde_json::Value;

/// How long a stream may go without data before it fails.
pub(super) const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// The longest part of an error response kept for diagnostics.
const MAX_ERROR_BYTES: usize = 2048;

/// A response the endpoint refused, with the start of its body.
pub(super) struct Refusal {
    status: StatusCode,
    detail: String,
}

impl Refusal {
    /// Whether the endpoint rejected the request as invalid because of the named parameter.
    pub fn names_param(&self, param: &str) -> bool {
        self.status == StatusCode::BAD_REQUEST
            && serde_json::from_str::<Value>(&self.detail)
                .is_ok_and(|error| error["error"]["param"] == param)
    }

    /// Describes the refusal with its status and the start of its body.
    pub fn into_error(self) -> anyhow::Error {
        anyhow!(
            "inference endpoint returned {}: {}",
            self.status,
            self.detail
        )
    }
}

/// Posts a JSON body with an optional bearer key. A response without a success status comes back
/// as a refusal.
pub(super) async fn post(
    http_client: &Client,
    url: &Url,
    key: Option<&str>,
    body: &Value,
) -> anyhow::Result<Result<Response, Refusal>> {
    let mut post = http_client.post(url.clone());

    if let Some(key) = key {
        post = post.bearer_auth(key);
    }

    send(post, body).await
}

/// Sends a prepared request with a JSON body. A response without a success status comes back as
/// a refusal.
pub(super) async fn send(
    request: RequestBuilder,
    body: &Value,
) -> anyhow::Result<Result<Response, Refusal>> {
    let response = request
        .json(body)
        .send()
        .await
        .context("failed to reach inference endpoint")?;
    let status = response.status();

    if status.is_success() {
        return Ok(Ok(response));
    }

    Ok(Err(Refusal {
        status,
        detail: error_body(response).await,
    }))
}

/// Reads the start of an error response as text.
async fn error_body(response: Response) -> String {
    let mut body = Vec::new();
    let mut chunks = response.bytes_stream();

    while body.len() < MAX_ERROR_BYTES {
        match chunks.next().await {
            Some(Ok(chunk)) => body.extend_from_slice(&chunk),
            Some(Err(error)) => {
                tracing::debug!("could not read an error response: {error}");

                break;
            }
            None => break,
        }
    }

    body.truncate(MAX_ERROR_BYTES);

    String::from_utf8_lossy(&body).trim().to_owned()
}
