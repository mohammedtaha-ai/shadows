//! The binary's public readiness identity, separate from application state.
use crate::failure::ErrorBody;
use crate::{AppState, Failure};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::{Extension, Json};
use shadows_core::{CoreError, ErrorCode};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct RuntimeIdentity {
    pub runtime_id: String,
    pub configuration_id: String,
}

#[utoipa::path(
    get, path = "/api/runtime", tag = "meta",
    responses(
        (status = 200, description = "The ready desktop runtime identity", body = RuntimeIdentity),
        (status = 404, description = "RUNTIME_NOT_CONFIGURED", body = ErrorBody)
    )
)]
pub(super) async fn identity(
    identity: Option<Extension<RuntimeIdentity>>,
) -> Result<Json<RuntimeIdentity>, Failure> {
    identity
        .map(|Extension(value)| Json(value))
        .ok_or_else(Failure::runtime_not_configured)
}

/// The secret in the desktop's launch receipt, a file only the person can read. It proves that
/// a request comes from their desktop.
#[derive(Clone)]
pub struct DesktopToken(pub String);

#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DesktopBrowser {
    /// `http://127.0.0.1:<port>`, where the open browser takes Chrome DevTools commands; null
    /// when it closed.
    pub endpoint: Option<String>,
}

/// The desktop says whether its browser is open, so that an agent's browser tools drive the
/// pages the person sees.
#[utoipa::path(
    put, path = "/api/desktop/browser", tag = "meta", request_body = DesktopBrowser,
    responses(
        (status = 204, description = "Known until it closes or the daemon stops"),
        (status = 422, body = ErrorBody),
        (status = 403, description = "Not this daemon's own desktop", body = ErrorBody),
        (status = 404, description = "RUNTIME_NOT_CONFIGURED", body = ErrorBody)
    )
)]
pub(super) async fn desktop_browser(
    State(state): State<AppState>,
    token: Option<Extension<DesktopToken>>,
    headers: HeaderMap,
    Json(browser): Json<DesktopBrowser>,
) -> Result<StatusCode, Failure> {
    let Extension(DesktopToken(token)) = token.ok_or_else(Failure::runtime_not_configured)?;
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    if given != Some(token.as_str()) {
        return Err(Failure::origin_refused(
            "only this daemon's own desktop says this",
        ));
    }
    let endpoint = browser.endpoint.as_deref();
    if !state.core.harness().set_desktop_browser(endpoint) {
        return Err(CoreError::Refused {
            code: ErrorCode::InvalidCommand,
            message: "Expected http://127.0.0.1:<port>".into(),
        }
        .into());
    }
    Ok(StatusCode::NO_CONTENT)
}
