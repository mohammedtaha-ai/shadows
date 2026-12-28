//! One job: Shadows' MCP server, served at `/mcp`.
//!
//! `shadows_core::grants` says who may do what; `auth.rs` answers a request
//! without a live grant with 401; `server.rs` is the `rmcp` handler, which
//! lists the tools a grant's kind holds; the service tool modules each call
//! their Core owner; `refusal.rs` is what a tool answers, refusals included. The route
//! itself is mounted by `shadows_http::router`, under the daemon's request guard.
//!
//! Streamable HTTP without protocol sessions: `rmcp` serves MCP `2026-07-28`
//! statelessly always, and the `2025-11-25` fallback Claude Code 2.1.281 uses
//! statelessly because `legacy_session_mode` is off. Every
//! request stands alone, with its own bearer.

mod agreement_tools;
mod assistant_tools;
mod auth;
mod code_tools;
mod decision_tools;
mod design_session_tools;
mod element_tools;
mod environment_tools;
mod external_tools;
mod guide_tools;
mod identity_tools;
mod intake_tools;
mod layer_tools;
mod lenient;
mod mockup_tools;
mod plan_tools;
mod record_tools;
mod refusal;
mod run_tools;
mod server;
mod state_tools;
mod structure_tools;
mod turn_tools;
mod workspace_tools;

use std::sync::Arc;

use axum::Router;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};

use shadows_core::AppCore;

/// `/mcp`: the bearer check, then `rmcp`'s Streamable HTTP service.
///
/// `rmcp`'s own `Host` check stays at its default, loopback names on any port,
/// which is what the daemon binds; its `Origin` list stays empty, because the
/// daemon's guard in front of this router owns `Origin`.
pub fn service(core: Arc<AppCore>) -> Router {
    let tools = server::Tools::new();
    let handler_core = core.clone();
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true);
    let mcp = StreamableHttpService::new(
        move || Ok(server::Shadows::new(handler_core.clone(), tools.clone())),
        Arc::new(NeverSessionManager::default()),
        config,
    );
    Router::new()
        .route_service("/mcp", mcp)
        .route_layer(axum::middleware::from_fn_with_state(
            core,
            auth::require_grant,
        ))
}
