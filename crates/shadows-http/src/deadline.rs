//! One job: how long each route may hold its request.
//!
//! A route is named by its method and its matched template (axum's
//! `MatchedPath`), never by a substring a client sent. The same table gives
//! the server its deadline and the API document each operation's client
//! deadline, so the two cannot drift.

use axum::http::Method;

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
