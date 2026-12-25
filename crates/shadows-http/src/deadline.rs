//! One job: how long each route may hold its request.
//!
//! A route is named by its method and its matched template (axum's
//! `MatchedPath`), never by a substring a client sent. The same table gives
//! the server its deadline and the API document each operation's client
//! deadline, so the two cannot drift.

use crate::Failure;
use axum::extract::{MatchedPath, Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::Instrument;

const NORMAL: u32 = 32;
const URGENT: u32 = 8;

#[derive(Clone)]
pub struct DeadlinePool {
    normal: Arc<Semaphore>,
    urgent: Arc<Semaphore>,
    closed: Arc<AtomicBool>,
}

impl Default for DeadlinePool {
    fn default() -> Self {
        Self::new()
    }
}

impl DeadlinePool {
    pub fn new() -> Self {
        Self {
            normal: Arc::new(Semaphore::new(NORMAL as usize)),
            urgent: Arc::new(Semaphore::new(URGENT as usize)),
            closed: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn close_admission(&self) {
        self.closed.store(true, Ordering::Release);
    }

    pub async fn drain(&self, bound: Duration) -> bool {
        // Hold all permits together so a successful drain observes both queues idle.
        let drained = timeout(bound, async {
            let _normal = self.normal.acquire_many(NORMAL).await;
            let _urgent = self.urgent.acquire_many(URGENT).await;
        })
        .await
        .is_ok();
        if !drained {
            tracing::warn!(
                remaining = (NORMAL + URGENT) as usize
                    - self.normal.available_permits()
                    - self.urgent.available_permits(),
                "http.drain_timeout"
            );
        }
        drained
    }

    fn slots(&self, path: &str) -> Arc<Semaphore> {
        match path {
            "/api/operations/{id}/stop"
            | "/api/attempts/{id}/stop"
            | "/api/threads/{id}/session/tasks/{task_id}/stop"
            | "/api/threads/{id}/session/permissions/{request_id}" => self.urgent.clone(),
            _ => self.normal.clone(),
        }
    }
}

pub(super) async fn enforce(
    State(pool): State<DeadlinePool>,
    request: Request,
    next: Next,
) -> Response {
    let Some(path) = request.extensions().get::<MatchedPath>().cloned() else {
        return next.run(request).await;
    };
    let policy = Deadline::for_route(request.method(), path.as_str());
    let seconds = match policy {
        Deadline::Managed => return next.run(request).await,
        Deadline::Read(n) | Deadline::Finish(n) => n,
    };
    run_with_deadline(
        &pool,
        policy,
        path.as_str(),
        Duration::from_secs(seconds),
        next.run(request),
    )
    .await
}

async fn run_with_deadline(
    pool: &DeadlinePool,
    policy: Deadline,
    path: &str,
    bound: Duration,
    work: impl Future<Output = Response> + Send + 'static,
) -> Response {
    match policy {
        Deadline::Managed => work.await,
        Deadline::Read(_) => timeout(bound, work)
            .await
            .unwrap_or_else(|_| Failure::request_timeout().into_response()),
        Deadline::Finish(_) => {
            let Ok(permit) = pool.slots(path).try_acquire_owned() else {
                return Failure::request_busy().into_response();
            };
            if pool.closed.load(Ordering::Acquire) {
                return Failure::runtime_stopping().into_response();
            }
            let start = Instant::now();
            let mut job = tokio::spawn(
                async move {
                    let _permit = permit;
                    work.await
                }
                .in_current_span(),
            );
            match timeout(bound, &mut job).await {
                Ok(Ok(answer)) => answer,
                Ok(Err(_)) => Failure::handler_failed().into_response(),
                Err(_) => {
                    tracing::warn!(
                        route = path,
                        elapsed_ms = start.elapsed().as_millis(),
                        "http.deadline"
                    );
                    let route = path.to_owned();
                    tokio::spawn(async move {
                        let result = job.await;
                        tracing::info!(
                            route,
                            elapsed_ms = start.elapsed().as_millis(),
                            success = result.is_ok(),
                            "http.late_finished"
                        );
                    });
                    Failure::request_timeout().into_response()
                }
            }
        }
    }
}

/// How long one route's request may run, in seconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Deadline {
    /// Bounded by its own protocol (a stream's lifetime, the external
    /// wait's ceiling), never by this table.
    Managed,
    /// Side-effect free: dropping the work at the deadline loses nothing.
    Read(u64),
    /// The work keeps its owner past the deadline; only the answer is given up.
    Finish(u64),
}

/// The routes whose deadline is not the default for their method, in the
/// order they are matched. Each names a real operation; a test holds that.
const EXCEPTIONS: &[(&str, &str, Deadline)] = &[
    ("GET", "/api/streams", Deadline::Managed),
    // Nothing is written; the provider's own limit (60 s, 180 s for a local server) is
    // the shorter one.
    ("POST", "/api/speech/transcribe", Deadline::Read(185)),
    ("POST", "/api/speech/speak", Deadline::Read(65)),
    ("GET", "/api/subscribe", Deadline::Managed),
    ("GET", "/api/projects/{id}/events", Deadline::Managed),
    ("GET", "/api/rechecks/{recheck}/output", Deadline::Managed),
    // Its own default (300 s) and ceiling (540 s) sit inside the hook's 600 s.
    ("POST", "/api/external/task-wait", Deadline::Managed),
    // One provider template is shared, each CLI's own limit stays shorter.
    ("GET", "/api/extensions/native/{cli}", Deadline::Read(130)),
    (
        "GET",
        "/api/extensions/native/{cli}/items/{item}",
        Deadline::Read(130),
    ),
    // The receipt is written whether or not the answer arrives in time.
    (
        "POST",
        "/api/extensions/native/{cli}/changes",
        Deadline::Finish(100),
    ),
    (
        "POST",
        "/api/extensions/native/{cli}/changes/{command_id}/reconcile",
        Deadline::Finish(130),
    ),
    // A check's own limit is at most 120 s, and its answer is kept whether or not this one
    // arrives in time.
    (
        "POST",
        "/api/aylul/extensions/{kind}/{id}/trial",
        Deadline::Finish(130),
    ),
    (
        "POST",
        "/api/projects/{id}/code/refresh",
        Deadline::Finish(130),
    ),
    // Each of these may open a session: two 20 s setup windows and 20 s for
    // the probe or the teardown.
    ("POST", "/api/threads/{id}/session", Deadline::Finish(60)),
    (
        "PUT",
        "/api/threads/{id}/session/model",
        Deadline::Finish(60),
    ),
    (
        "PUT",
        "/api/threads/{id}/session/effort",
        Deadline::Finish(60),
    ),
    (
        "PUT",
        "/api/threads/{id}/session/mode",
        Deadline::Finish(60),
    ),
    ("POST", "/api/threads/{id}/turns", Deadline::Finish(60)),
    ("POST", "/api/threads/{id}/queue", Deadline::Finish(60)),
    (
        "POST",
        "/api/threads/{id}/queue/{qid}/send-now",
        Deadline::Finish(60),
    ),
    ("POST", "/api/groups/{id}/messages", Deadline::Finish(60)),
    (
        "POST",
        "/api/projects/{id}/threads/{parent}/design-sessions",
        Deadline::Finish(60),
    ),
    (
        "POST",
        "/api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts",
        Deadline::Finish(60),
    ),
    ("POST", "/api/works/{work}/send-back", Deadline::Finish(60)),
    // Git writes the files of a whole checkout, or removes them.
    (
        "POST",
        "/api/projects/{id}/works/prepare",
        Deadline::Finish(120),
    ),
    (
        "DELETE",
        "/api/works/prepared/{prepared}",
        Deadline::Finish(120),
    ),
    ("POST", "/api/works/accept", Deadline::Finish(120)),
    ("POST", "/api/works/{work}/undo", Deadline::Finish(120)),
    ("DELETE", "/api/works/{work}", Deadline::Finish(120)),
];

impl Deadline {
    /// The deadline of the route `method` and `template` name. A path outside
    /// `/api` (`/mcp`) is bound by its own transport.
    pub(crate) fn for_route(method: &Method, template: &str) -> Deadline {
        if !template.starts_with("/api/") {
            return Deadline::Managed;
        }
        let named = EXCEPTIONS
            .iter()
            .find(|(m, path, _)| *m == method.as_str() && *path == template);
        match named {
            Some((_, _, deadline)) => *deadline,
            None if *method == Method::GET => Deadline::Read(30),
            None => Deadline::Finish(30),
        }
    }

    /// What a client waits: the server's deadline and 5 s for the answer
    /// to travel, in milliseconds. `None` for a managed route.
    pub(crate) fn client_ms(self) -> Option<u64> {
        match self {
            Self::Managed => None,
            Self::Read(s) | Self::Finish(s) => Some((s + 5) * 1000),
        }
    }
}

#[cfg(test)]
#[path = "deadline_tests.rs"]
mod deadline_tests;
