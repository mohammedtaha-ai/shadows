//! One job: `/provider`, where a CLI session on a saved provider finds its API.
//!
//! Not part of the API and not in its document: Claude Code speaks Anthropic's Messages API
//! here with the pass its session was opened with. Core adds the provider's key and answers with
//! what the provider says, as it arrives.
use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use shadows_core::{HarnessError, RELAY_PATH, RelayRequest};

use crate::AppState;

/// A long conversation with images; the providers' own limits are at or below it.
const LARGEST: usize = 64 * 1024 * 1024;

pub(super) fn router() -> Router<AppState> {
    Router::new().route(&format!("{RELAY_PATH}/v1/{{*rest}}"), any(forward))
}

async fn forward(State(state): State<AppState>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let Some(pass) = pass(&parts.headers) else {
        return refused(StatusCode::UNAUTHORIZED, "authentication_error", CLOSED);
    };
    let path = parts
        .uri
        .path_and_query()
        .map(|path| path.as_str())
        .and_then(|path| path.strip_prefix(RELAY_PATH))
        .unwrap_or_default()
        .to_owned();
    let Ok(body) = axum::body::to_bytes(body, LARGEST).await else {
        return refused(
            StatusCode::PAYLOAD_TOO_LARGE,
            "request_too_large",
            "The request is larger than Shadows passes on.",
        );
    };
    let request = RelayRequest {
        method: parts.method,
        path,
        headers: parts.headers,
        body: body.into(),
    };
    match state.core.harness().relay(&pass, request).await {
        None => refused(StatusCode::UNAUTHORIZED, "authentication_error", CLOSED),
        Some(Ok(answer)) => {
            let mut response = Response::builder().status(answer.status());
            if let Some(headers) = response.headers_mut() {
                headers.extend(
                    answer
                        .headers()
                        .iter()
                        .filter(|(name, _)| answers(name))
                        .map(|(name, value)| (name.clone(), value.clone())),
                );
            }
            response
                .body(Body::from_stream(answer.bytes_stream()))
                .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
        }
        // The CLI shows this message in the conversation.
        Some(Err(error)) => {
            tracing::warn!(%error, "relay.failed");
            let status = match error {
                HarnessError::Providers(shadows_core::ProvidersError::KeyMissing(_)) => {
                    StatusCode::UNAUTHORIZED
                }
                _ => StatusCode::BAD_GATEWAY,
            };
            refused(status, "api_error", &format!("Shadows: {error}"))
        }
    }
}

const CLOSED: &str = "Shadows: this session is closed, so its pass no longer works.";

fn pass(headers: &HeaderMap) -> Option<String> {
    let bearer = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    bearer.strip_prefix("Bearer ").map(str::to_owned)
}

/// What describes the answer, and not the connection it came on.
fn answers(name: &HeaderName) -> bool {
    [header::CONTENT_TYPE, header::RETRY_AFTER].contains(name)
        || ["anthropic-", "x-ratelimit-", "request-id", "x-should-retry"]
            .iter()
            .any(|prefix| name.as_str().starts_with(prefix))
}

/// A refusal in the shape the CLI reads.
fn refused(status: StatusCode, kind: &str, message: &str) -> Response {
    let body = serde_json::json!({
        "type": "error", "error": { "type": kind, "message": message },
    });
    (status, axum::Json(body)).into_response()
}
