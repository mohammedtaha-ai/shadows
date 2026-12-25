//! One job: the OpenAPI document that describes this protocol.
//!
//! The protocol is described, not copied. The paths and schemas come
//! from the route table (`utoipa-axum`) and the annotated handlers and types;
//! this file adds only what belongs to the document as a whole, and renders it
//! in the one form that is served, checked in at `api/openapi.json`, and kept
//! current by `tests/openapi.rs`.

use axum::http::header;
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "shadows",
        description = "The local daemon's HTTP API. Every client is on another \
                       origin; only origins passed with `--allow-origin` may call \
                       it. There is no authentication: the daemon binds to \
                       loopback. Errors \
                       answered by the API carry `ErrorBody`, whose `code` is \
                       stable; a request axum rejects before a handler runs \
                       (malformed JSON, a missing parameter) is answered in \
                       plain text."
    ),
    components(schemas(
        crate::streams::StreamFrame, shadows_core::EnvironmentEvent,
        shadows_core::NativeTab, shadows_core::NativeOrder,
        shadows_core::ToolCallCard, shadows_core::DiffHunk, shadows_core::DiffLine,
        shadows_core::DiffOp, shadows_core::CallKind, shadows_core::CallStatus,
        shadows_core::TodoListCard, shadows_core::TodoItem, shadows_core::TodoStatus,
        shadows_core::ToolLive,
        shadows_core::WaitingPermission, shadows_core::PermissionAnswer,
        shadows_core::PermissionOption, shadows_core::AttemptNotice, shadows_core::Notice,
        shadows_core::QuestionId, shadows_core::CheckResult, shadows_core::AgentReplyNotice,
        shadows_core::RecheckNotice, shadows_core::RecheckFailure,
        shadows_core::DecisionRecord, shadows_core::DecisionInput, shadows_core::DecisionState,
        shadows_core::Chooser, shadows_core::ExecutorChoice, shadows_core::ExecutorInput,
        shadows_core::CatalogModel, shadows_core::HarnessCatalog
    )),
    tags(
        (name = "extensions", description = "Native CLI marketplaces"),
        (name = "aylul", description = "AYLUL agents, providers and write-only credentials"),
        (name = "design", description = "Project design workspace"),
        (name = "projects", description = "Projects and the directory each owns"),
        (name = "threads", description = "Planning threads and their entries"),
        (name = "turns", description = "Starting and stopping a Planner turn"),
        (name = "workflows", description = "Plan versions and a person's approval of one"),
        (name = "environment", description = "What a project needs to run, and its running commands"),
        (name = "runs", description = "Executor attempts at a task of an approved plan version"),
        (name = "works", description = "Each work's own folder, its way into the person's \
                                        branch, and where agents write"),
        (name = "grants", description = "External agents' access to the MCP server"),
        (name = "code", description = "The code index: where a name is defined or used, what a \
                                       path holds, and the projects a project reads"),
        (name = "harnesses", description = "The CLIs a conversation runs on, and the choices a \
                                       session offers"),
        (name = "stream", description = "The replay-then-live event stream"),
        (name = "filesystem", description = "Choosing a project directory on this machine"),
        (name = "meta", description = "Protocol document and runtime readiness"),
    )
)]
struct ApiDoc;

/// The document-level part, onto which the route table adds its paths.
/// The protocol numbers ride in `info`, from the same constants as `/api/version`,
/// so a generated client reads them without a second copy.
pub(super) fn base() -> utoipa::openapi::OpenApi {
    let mut doc = ApiDoc::openapi();
    let protocols = [("x-shadows-protocols", super::version::announced())];
    doc.info.extensions = Some(protocols.into_iter().collect());
    doc
}

/// The document, rendered: pretty-printed with every object's keys in sorted
/// order, and a final newline. Sorted because the order `utoipa` builds maps
/// in is not a contract, and a checked-in file that reorders itself would
/// fail its drift test on a dependency bump that changed nothing.
pub fn document() -> String {
    let mut value = serde_json::to_value(super::routes().into_openapi())
        .expect("an OpenAPI document is plain data and always serializes");
    with_deadlines(&mut value);
    let mut text =
        serde_json::to_string_pretty(&sorted(value)).expect("a JSON value always serializes");
    text.push('\n');
    text
}

/// Each bounded operation carries its client deadline (`x-shadows-timeout-ms`)
/// and the 504 it may answer; a `Finish` operation also the 503 of a full
/// work pool. A response an operation already documents is kept.
fn with_deadlines(doc: &mut serde_json::Value) {
    use super::deadline::Deadline;
    let Some(paths) = doc.get_mut("paths").and_then(|p| p.as_object_mut()) else {
        return;
    };
    for (path, item) in paths {
        let Some(item) = item.as_object_mut() else {
            continue;
        };
        for (method, operation) in item {
            let Ok(parsed) = axum::http::Method::from_bytes(method.to_uppercase().as_bytes())
            else {
                continue;
            };
            let deadline = Deadline::for_route(&parsed, path);
            let Some(ms) = deadline.client_ms() else {
                continue;
            };
            let Some(operation) = operation.as_object_mut() else {
                continue;
            };
            operation.insert("x-shadows-timeout-ms".into(), ms.into());
            let responses = operation
                .entry("responses")
                .or_insert_with(|| serde_json::json!({}));
            let Some(responses) = responses.as_object_mut() else {
                continue;
            };
            responses
                .entry("504")
                .or_insert_with(|| error_response("The request ran past its deadline"));
            if matches!(deadline, Deadline::Finish(_)) {
                responses
                    .entry("503")
                    .or_insert_with(|| error_response("Shadows is busy; retry after Retry-After"));
            }
        }
    }
}

fn error_response(description: &str) -> serde_json::Value {
    serde_json::json!({
        "description": description,
        "content": {"application/json": {"schema": {"$ref": "#/components/schemas/ErrorBody"}}}
    })
}

/// `serde_json`'s map is ordered by key unless its `preserve_order` feature is
/// on; nothing here turns it on today, and this keeps the output sorted even
/// if a dependency one day does.
fn sorted(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            serde_json::Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(sorted).collect())
        }
        other => other,
    }
}

/// This document.
#[utoipa::path(
    get,
    path = "/api/openapi.json",
    tag = "meta",
    responses(
        (status = 200, description = "This OpenAPI document", content_type = "application/json")
    )
)]
pub(super) async fn serve() -> ([(header::HeaderName, &'static str); 1], String) {
    ([(header::CONTENT_TYPE, "application/json")], document())
}
