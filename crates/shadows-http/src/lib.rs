//! One job: wiring. What shared state a route may reach, which path reaches
//! which handler, and which origins may call at all.
//!
//! CLAUDE.md names `shadows-http` an accretion point: every feature this project
//! ever adds puts a route here. So routes are split by domain, and this file
//! only wires them: `project.rs` (projects and their threads),
//! `conversation.rs` (entries, a thread's turns, starting and stopping one),
//! `harness.rs` (the harnesses and a thread's session), `thread.rs` (changing
//! a thread itself), `workflow.rs` (plan versions and their approval),
//! `runs.rs` (a task's attempts: Start, Stop, diff, done marks),
//! `grants.rs` (external agents' MCP grants), `instructions.rs` (a project's
//! Planner instructions), `code.rs` (the code index: questions, links, settings), `roadmap.rs`
//! (roadmap proposals),
//! `environment.rs` (what a project needs to run, and its running commands),
//! `routes/` (the order route groups mount in, and each group's routes),
//! `sse.rs` (the replay-then-live stream), `fs.rs` (choosing a project directory),
//! `openapi.rs` (the document describing all of it), `failure.rs` (the
//! transport mapping), `guard.rs` (refusing requests pages were made to send).
//! A new feature adds a file or a route to one of them.
//!
//! This module is also the sole owner of HTTP and SSE types (CLAUDE.md). None
//! of them appear in a domain or application signature; a handler is where
//! `axum` stops.

mod add_ons;
mod agreements;
mod analysis;
mod attachments;
mod aylul_agents;
mod aylul_env;
mod aylul_extensions;
mod aylul_person;
mod aylul_providers;
mod aylul_threads;
mod aylul_usage;
mod branches;
mod code;
mod code_record;
mod conversation;
mod deadline;
pub use deadline::DeadlinePool;
mod design;
mod entry_pages;
mod environment;
mod external_wait;
mod failure;
mod fs;
mod grants;
mod groups;
mod guard;
mod harness;
mod instructions;
mod intake;
mod layers;
mod mockups;
mod native_extensions;
mod openapi;
mod plan_design;
mod planner_switches;
mod planning_context;
mod project;
mod project_state;
mod queue;
mod relay;
mod roadmap;
mod role_models;
mod routes;
mod runs;
mod runtime;
mod standards;
mod structures;
mod transport;
pub use runtime::{DesktopToken, RuntimeIdentity};
mod speech;
mod sse;
mod streams;
mod terminals;
mod thread;
mod tool_calls;
mod version;
mod workflow;

pub use failure::Failure;
pub use openapi::document as openapi_document;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderValue, Method, Request, Response, header};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use shadows_core::AppCore;

#[derive(Clone)]
pub struct AppState {
    /// The application every route calls.
    pub core: Arc<AppCore>,
    /// The only origins a browser may call this daemon from. Every
    /// client is cross-origin, because the daemon serves no page. Validated
    /// by `config::allowed_origin` before it gets here.
    pub allowed_origins: Vec<String>,
    /// Becomes `true` once the daemon is stopping. A live stream has no end of
    /// its own, and a graceful HTTP shutdown waits for every open response to
    /// finish — so without this, one open browser tab holds the daemon up
    /// forever after its stop signal. A dropped sender means the same thing.
    pub shutdown: tokio::sync::watch::Receiver<bool>,
}

/// The daemon serves no page — there is no `GET /`. A client is
/// served from its own origin and reaches this API cross-origin.
///
/// `mcp` is `/mcp` (`shadows_mcp::service`), passed in so this crate does not
/// depend on the MCP adapter. It is mounted outside
/// `rejections_as_error_bodies` and inside the guard.
pub fn router(state: AppState, mcp: Router, pool: DeadlinePool) -> Router {
    let cors = cors(&state.allowed_origins);
    let guard = axum::middleware::from_fn_with_state(state.clone(), guard::refuse_foreign_pages);
    let (routes, _document) = routes().split_for_parts();
    let relay = relay::router().with_state(state.clone());
    routes
        .merge(mockups::pages())
        .with_state(state)
        // Innermost: an extractor's plain-text refusal becomes an `ErrorBody`
        // before anything outside adds its headers to it.
        .layer(axum::middleware::map_response(
            failure::rejections_as_error_bodies,
        ))
        .layer(axum::middleware::from_fn_with_state(pool,deadline::enforce))
        // `/mcp` is MCP's own transport: its refusals are not
        // `ErrorBody`s, so it joins after that layer and before the guard.
        .merge(mcp)
        // A provider's API as a session's CLI calls it: Anthropic's errors, and a reply that
        // streams for as long as the model works.
        .merge(relay)
        // Inside the CORS layer: a preflight is answered before it gets here,
        // and a refusal sent to an allowed origin still carries the header
        // that lets that client read why.
        .layer(guard)
        // Inside the trace layer, so a refused or answered preflight is
        // logged like any other request.
        .layer(cors)
        // One `http.response` line per request: method, path, status,
        // latency. The path is logged without its query string and no body
        // ever is — a body can hold a prompt; at debug the request's size is
        // added, from `Content-Length`, never its contents. For
        // `/api/subscribe` the latency is time to the stream's headers, not
        // its lifetime; `sse.closed` records when it ends.
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|req: &Request<Body>| {
                    tracing::info_span!("http", method = %req.method(), path = %req.uri().path())
                })
                .on_request(|req: &Request<Body>, _: &tracing::Span| {
                    tracing::debug!(bytes = content_length(req.headers()), "http.request");
                })
                .on_response(|res: &Response<Body>, latency: Duration, _: &tracing::Span| {
                    tracing::info!(
                        status = res.status().as_u16(),
                        latency_ms = u64::try_from(latency.as_millis()).unwrap_or(u64::MAX),
                        "http.response"
                    );
                })
                // A 5xx is logged by `Failure` with its cause; the default
                // failure line would repeat it without one.
                .on_failure(()),
        )
}

/// The route table, built in `routes/`; the router and the OpenAPI document
/// both take it from here.
fn routes() -> utoipa_axum::router::OpenApiRouter<AppState> {
    routes::build()
}

fn content_length(headers: &axum::http::HeaderMap) -> Option<u64> {
    headers
        .get(axum::http::header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse()
        .ok()
}

/// Cross-origin access for the configured origins only; any other origin's
/// request gets no `Access-Control-Allow-Origin` and the browser withholds the
/// response. The methods and headers are exactly what the routes use: `GET`,
/// `POST`, `PUT`, `PATCH` and `DELETE` (revoking a grant), JSON bodies, and
/// `Last-Event-ID`, which a browser's `EventSource` sends when it reconnects a
/// stream. No credentials: the API
/// has none to send.
fn cors(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::HeaderName::from_static("last-event-id"),
        ])
        // A busy answer tells the client when to retry.
        .expose_headers([header::RETRY_AFTER])
        .max_age(Duration::from_secs(600))
}

#[cfg(test)]
#[path = "aylul_profiles_tests.rs"]
mod aylul_profiles_tests;

#[cfg(test)]
mod adapter_agreements_tests;

#[cfg(test)]
mod route_table_stack {
    const CHILD: &str = "SHADOWS_ROUTE_TABLE_STACK_KB";
    /// Half of a Windows main thread's megabyte.
    const BOUND_KB: usize = 512;

    /// An overflow aborts its process, so the build runs in a child of this
    /// test binary, on a thread of the bounded size.
    #[test]
    fn the_route_table_builds_on_half_a_megabyte_of_stack() {
        if let Ok(kb) = std::env::var(CHILD) {
            let kb: usize = kb.parse().expect("a size in KiB");
            std::thread::Builder::new()
                .stack_size(kb * 1024)
                .spawn(|| drop(super::routes::build().split_for_parts()))
                .expect("the bounded thread starts")
                .join()
                .expect("the bounded thread ends");
            return;
        }
        let status = std::process::Command::new(std::env::current_exe().expect("this binary"))
            .args([
                "--exact",
                "route_table_stack::the_route_table_builds_on_half_a_megabyte_of_stack",
            ])
            .env(CHILD, BOUND_KB.to_string())
            .status()
            .expect("the child runs");
        assert!(
            status.success(),
            "the route table overflowed {BOUND_KB} KiB of stack: split the group that grew"
        );
    }
}
