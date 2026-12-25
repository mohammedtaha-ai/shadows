//! One job: how a failure becomes a status code.
//!
//! Transport mapping lives here and nowhere else. `Blocked` and `Rejected`
//! are domain outcomes carried by successful responses, not HTTP failures.
//!
//! What reaches a client is public-safe. A storage failure's own
//! text names tables, columns, and driver internals, so a client is told what
//! happened in words written here, and the cause goes to the log only.

use axum::Json;
use axum::http::StatusCode;

use shadows_core::ErrorCode;
use shadows_core::StartError;

mod other;
mod runs;
mod storage;
mod works;

pub use runs::{RunFailure, RunRefusal};
pub use works::{WorkFailure, WorkRefusal};

/// A failed request: its status and the body it answers with.
pub struct Failure {
    status: StatusCode,
    code: ErrorCode,
    message: String,
    /// The internal cause, logged with a 5xx and never sent.
    cause: Option<String>,
    detail: Detail,
}

/// What some refusals carry besides their message, for a client to act on
/// without reading it.
#[derive(Default)]
struct Detail {
    field: Option<String>,
    current_revision: Option<i64>,
    problems: Option<Box<[String]>>,
    /// One version at a time is served, so one number; a fixed array keeps `Failure` small.
    supported: Option<&'static [u32; 1]>,
}

/// The body of every error this API answers: the stable code a client
/// matches on, and a human message nobody should match on. A
/// request axum rejects before a handler runs (malformed JSON, a missing query
/// parameter) gets one too, through
/// [`rejections_as_error_bodies`].
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// `REVISION_CONFLICT` only: the resource's revision now, to read again at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_revision: Option<i64>,
    /// `WORKFLOW_VALIDATION_FAILED` only: each problem, the same sentences
    /// `message` joins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problems: Option<Vec<String>>,
    /// `PROTOCOL_UNSUPPORTED` only: the protocol versions this Core serves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supported: Option<Vec<u32>>,
}

impl Failure {
    pub(super) fn invalid_window() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: ErrorCode::InvalidCommand,
            message: "Invalid entry window.".into(),
            cause: None,
            detail: Detail::default(),
        }
    }
    pub(super) fn stream_control(error: shadows_core::StreamControlError) -> Self {
        use shadows_core::StreamControlError::{Conflict, Invalid, Unknown};
        let (status, code, message) = match error {
            Invalid => (
                StatusCode::BAD_REQUEST,
                ErrorCode::InvalidCommand,
                "invalid subscription set",
            ),
            Unknown => return shadows_core::StorageError::NotFound("stream").into(),
            Conflict => (
                StatusCode::CONFLICT,
                ErrorCode::CommandConflict,
                "subscription revision conflict",
            ),
        };
        Self {
            status,
            code,
            message: message.into(),
            cause: None,
            detail: Detail::default(),
        }
    }
    pub(super) fn handler_failed() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: ErrorCode::StorageUnavailable,
            message: "The request could not be completed.".into(),
            cause: None,
            detail: Detail::default(),
        }
    }
    pub(super) fn invalid_env_json() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: ErrorCode::InvalidCommand,
            message: "the request body is not valid JSON for this route".into(),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// The thread's project has no usable directory. A 4xx whose message is
    /// the reason, because the user can act on it: the text is ours, about a
    /// directory the user chose.
    pub(super) fn project_directory_unusable(reason: String) -> Self {
        Failure {
            status: StatusCode::CONFLICT,
            code: ErrorCode::PathNotFound,
            message: reason,
            cause: None,
            detail: Detail::default(),
        }
    }
    pub(super) fn harness_start_failed(reason: String) -> Self {
        Failure {
            status: StatusCode::BAD_GATEWAY,
            code: ErrorCode::HarnessStartFailed,
            message: "the harness could not start".into(),
            cause: Some(reason),
            detail: Detail::default(),
        }
    }
    /// The thread's harness is listed but cannot run here yet.
    pub(super) fn harness_unavailable(harness: &str) -> Self {
        Failure {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: ErrorCode::HarnessUnavailable,
            message: format!("the {harness} harness is not available yet"),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// `what` (model, effort, mode or harness) is not among the
    /// choices on offer. `detail`, when given, is the harness's own refusal,
    /// which reports a setting the user chose in the harness's own words.
    pub(super) fn setting_not_offered(what: &str, id: &str, detail: Option<&str>) -> Self {
        let message = match detail {
            Some(detail) => format!("{what} {id} was refused by the harness: {detail}"),
            None => format!("{what} {id} is not offered"),
        };
        Failure {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: ErrorCode::SettingNotOffered,
            message,
            cause: None,
            detail: Detail::default(),
        }
    }

    /// The project does not allow `mode`.
    pub(super) fn mode_not_allowed(mode: &str) -> Self {
        Failure {
            status: StatusCode::FORBIDDEN,
            code: ErrorCode::ModeNotAllowed,
            message: format!("this project does not allow the {mode} mode"),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// A stopping daemon takes no new work. 503, because the
    /// refusal is about this daemon's state, not the request — the same
    /// request succeeds against the next one.
    pub(super) fn runtime_stopping() -> Self {
        Failure {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: ErrorCode::RuntimeStopping,
            message: StartError::RuntimeStopping.to_string(),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// A refusal whose code and text a service wrote. A fixed thread harness
    /// conflicts with the thread's state; other refusals are invalid requests.
    pub(super) fn refused(code: ErrorCode, message: String) -> Self {
        if matches!(code, ErrorCode::GrantInvalid | ErrorCode::GrantScope)
            && matches!(
                message.as_str(),
                "the grant is unknown or revoked" | "outside what the grant allows"
            )
        {
            tracing::error!(%message, "http.grant_refusal_on_route");
            return Failure {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                code: ErrorCode::StorageUnavailable,
                message: "the daemon refused its own request".into(),
                cause: Some(message),
                detail: Detail::default(),
            };
        }
        Failure {
            status: match code {
                ErrorCode::QueuedMessageGone | ErrorCode::ContextNotCarried => {
                    StatusCode::NOT_FOUND
                }
                ErrorCode::SpeechProviderFailed => StatusCode::BAD_GATEWAY,
                ErrorCode::ThreadBusy
                | ErrorCode::SpeechNotConfigured
                | ErrorCode::QueuedNoticeKept
                | ErrorCode::HarnessLocked
                | ErrorCode::ProjectHasThreads
                | ErrorCode::StageBlocked
                | ErrorCode::DecisionStale
                | ErrorCode::ElementStale
                | ErrorCode::InventoryStale
                | ErrorCode::RevisionConflict
                | ErrorCode::WorkflowFrozenImmutable => StatusCode::CONFLICT,
                _ => StatusCode::UNPROCESSABLE_ENTITY,
            },
            code,
            message,
            cause: None,
            detail: Detail::default(),
        }
    }

    /// The request names a protocol version this Core does not serve.
    pub(super) fn protocol_unsupported(supported: &'static [u32; 1]) -> Self {
        Failure {
            status: StatusCode::BAD_REQUEST,
            code: ErrorCode::ProtocolUnsupported,
            message: "this protocol version is not served; update the client or Shadows".into(),
            cause: None,
            detail: Detail {
                supported: Some(supported),
                ..Detail::default()
            },
        }
    }

    /// The request ran past its route's deadline. Nothing of the work
    /// it waited on is told: its owner may still finish it.
    pub fn request_timeout() -> Self {
        Failure {
            status: StatusCode::GATEWAY_TIMEOUT,
            code: ErrorCode::RequestTimeout,
            message: "The request timed out.".into(),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// No slot was free to run the request in; the same request may
    /// succeed after `Retry-After`.
    pub fn request_busy() -> Self {
        Failure {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: ErrorCode::RequestBusy,
            message: "Shadows is busy; try again shortly.".into(),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// The desktop runtime identity extension is absent. The identity route
    /// returns 404 because this daemon has no desktop runtime identity configured.
    pub(super) fn runtime_not_configured() -> Self {
        Failure {
            status: StatusCode::NOT_FOUND,
            code: ErrorCode::RuntimeNotConfigured,
            message: "desktop runtime identity is not configured".into(),
            cause: None,
            detail: Detail::default(),
        }
    }

    pub(super) fn origin_refused(why: &'static str) -> Self {
        Failure {
            status: StatusCode::FORBIDDEN,
            code: ErrorCode::OriginRefused,
            message: why.into(),
            cause: None,
            detail: Detail::default(),
        }
    }

    /// The tree could not be terminated. The daemon failed
    /// to do what Stop asks, so this is a 5xx, and the operation was not
    /// recorded `Cancelled` — it is still running as far as anyone can tell.
    pub(super) fn termination_failed() -> Self {
        Failure {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: ErrorCode::ProcessTerminationFailed,
            message: "the turn's process tree could not be terminated; it was not \
                      recorded as cancelled"
                .into(),
            cause: None,
            detail: Detail::default(),
        }
    }
}

impl axum::response::IntoResponse for Failure {
    fn into_response(self) -> axum::response::Response {
        if self.status.is_server_error() {
            // Inside the request's `http` span, so the line names the route.
            tracing::error!(
                error = %self.message,
                cause = self.cause.as_deref().unwrap_or_default(),
                "http.failure"
            );
        }
        let busy = matches!(self.code, ErrorCode::RequestBusy);
        let mut response = (
            self.status,
            Json(ErrorBody {
                code: self.code,
                message: self.message,
                field: self.detail.field,
                current_revision: self.detail.current_revision,
                problems: self.detail.problems.map(Vec::from),
                supported: self.detail.supported.map(|list| list.to_vec()),
            }),
        )
            .into_response();
        if busy {
            response.headers_mut().insert(
                axum::http::header::RETRY_AFTER,
                axum::http::HeaderValue::from_static("2"),
            );
        }
        response
    }
}

/// Axum answers a request its extractors refuse — a body that is not the JSON
/// a route takes, a query or path that does not parse — before any handler
/// runs, in plain text. Every such answer is a 4xx `text/plain`, and no
/// handler here answers one, so this rewrites exactly those into an
/// [`ErrorBody`] with `INVALID_COMMAND`: a client reads one error shape from
/// every route. Axum's text names only the field and the reason, which is safe
/// to pass on.
pub(super) async fn rejections_as_error_bodies(
    response: axum::response::Response,
) -> axum::response::Response {
    use axum::http::header::CONTENT_TYPE;
    let plain = response
        .headers()
        .get(CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"text/plain"));
    if !response.status().is_client_error() || !plain {
        return response;
    }
    let status = response.status();
    let text = match axum::body::to_bytes(response.into_body(), 64 * 1024).await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    };
    let message = if text.is_empty() {
        status
            .canonical_reason()
            .unwrap_or("the request was refused")
            .to_string()
    } else {
        text
    };
    axum::response::IntoResponse::into_response((
        status,
        Json(ErrorBody {
            code: ErrorCode::InvalidCommand,
            message,
            field: None,
            current_revision: None,
            problems: None,
            supported: None,
        }),
    ))
}
