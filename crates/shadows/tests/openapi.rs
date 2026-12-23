//! The OpenAPI document the protocol is described, not copied.
//!
//! **The decision this file owns.** Clients generate their types from
//! `api/openapi.json`, so that file is the protocol as a client sees it. It is
//! generated from the route table, never written, and the first test below
//! regenerates it and fails on any difference. A route change therefore
//! reaches the checked-in document in the same commit, or the build is red:
//!
//! ```text
//! UPDATE_OPENAPI=1 cargo test --test openapi
//! ```
//!
//! The other tests check what drift cannot: that the document is served, that
//! it names every route a client needs, that each path it names is a real
//! route, and that ids and errors are described the way clients rely on.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use serde_json::Value;
use shadows::cli::router;
use shadows_core::testing::LiveHandles;
use shadows_core::testing::Storage;
use shadows_core::{AppCore, CoreParts};
use shadows_http::{AppState, openapi_document};
use tower::ServiceExt;

use shadows_core::testing::acp;
#[path = "openapi/read_only.rs"]
mod read_only;

fn checked_in() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../api/openapi.json")
}

fn document() -> Value {
    serde_json::from_str(&openapi_document()).unwrap()
}

#[test]
fn recheck_cards_have_named_schemas() {
    let doc = document();
    let schemas = &doc["components"]["schemas"];
    assert!(schemas.get("RecheckNotice").is_some());
    assert!(schemas.get("RecheckFailure").is_some());
}

#[test]
fn no_structure_command_is_exposed() {
    let doc = document();
    assert!(doc["paths"].get("/api/projects/{id}/structure").is_none());
    assert!(
        doc["components"]["schemas"]
            .get("StructureWritten")
            .is_none()
    );
    assert!(
        doc["components"]["schemas"]["PartContent"]["properties"]
            .get("files")
            .is_none()
    );
    assert!(
        doc["components"]["schemas"]["StageView"]["properties"]
            .get("structure_file_count")
            .is_none()
    );
}

#[test]
fn the_checked_in_document_matches_the_routes() {
    let generated = openapi_document();
    let target = checked_in();
    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, &generated).expect("writing api/openapi.json");
        return;
    }
    let on_disk = std::fs::read_to_string(&target).unwrap_or_default();
    if on_disk == generated {
        return;
    }
    let mismatch = on_disk
        .lines()
        .zip(generated.lines())
        .enumerate()
        .find(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| {
            format!(
                "first difference at line {}:\n  checked in: {a}\n  generated:  {b}",
                i + 1
            )
        })
        .unwrap_or_else(|| {
            format!(
                "one is a prefix of the other ({} lines checked in, {} generated)",
                on_disk.lines().count(),
                generated.lines().count()
            )
        });
    panic!(
        "api/openapi.json no longer describes the routes.\n\n{mismatch}\n\n\
         Regenerate it and include it in the same commit as the route change:\n\
         \n    UPDATE_OPENAPI=1 cargo test --test openapi\n"
    );
}

/// The web client's generated types key operations by id, so two routes sharing one id
/// would give one of them the other's parameters.
#[test]
fn every_operation_id_is_unique() {
    let doc = document();
    let mut seen = std::collections::BTreeMap::new();
    for (path, item) in doc["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            let Some(id) = op["operationId"].as_str() else {
                continue;
            };
            if let Some(first) = seen.insert(id.to_owned(), format!("{method} {path}")) {
                panic!("operationId `{id}` is used by {first} and {method} {path}");
            }
        }
    }
}

/// Clients generate their types from the document, and a generator stops at a
/// `$ref` that names no schema, so every `$ref` must name one.
#[test]
fn every_ref_names_a_schema() {
    fn refs<'a>(value: &'a Value, at: &mut Vec<&'a str>) {
        match value {
            Value::Object(map) => {
                if let Some(Value::String(target)) = map.get("$ref") {
                    at.push(target);
                }
                map.values().for_each(|v| refs(v, at));
            }
            Value::Array(items) => items.iter().for_each(|v| refs(v, at)),
            _ => {}
        }
    }
    let doc = document();
    let mut found = Vec::new();
    refs(&doc, &mut found);
    assert!(!found.is_empty(), "the document has no $ref at all");
    let unresolved: std::collections::BTreeSet<&str> = found
        .into_iter()
        .filter(|target| {
            target
                .strip_prefix("#/components/schemas/")
                .is_none_or(|name| doc["components"]["schemas"].get(name).is_none())
        })
        .collect();
    assert!(unresolved.is_empty(), "unresolved $ref: {unresolved:?}");
}

/// Every route a client needs, by method and path.
#[test]
fn the_document_names_every_route() {
    let doc = document();
    let mut named: Vec<String> = doc["paths"]
        .as_object()
        .unwrap()
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .unwrap()
                .keys()
                .map(move |method| format!("{} {path}", method.to_uppercase()))
        })
        .collect();
    named.sort();
    assert_eq!(
        named,
        [
            "DELETE /api/aylul/agents/{slug}",
            "DELETE /api/aylul/agents/{slug}/env/{name}",
            "DELETE /api/aylul/extensions/{kind}/{id}",
            "DELETE /api/aylul/providers/{slug}",
            "DELETE /api/aylul/providers/{slug}/key",
            "DELETE /api/code/servers/{server}",
            "DELETE /api/external-connections/{id}",
            "DELETE /api/projects/{id}",
            "DELETE /api/projects/{id}/code/links/{linked}",
            "DELETE /api/threads/{id}",
            "DELETE /api/threads/{id}/queue/{qid}",
            "GET /api/attempts/{id}/brief",
            "GET /api/attempts/{id}/changes",
            "GET /api/attempts/{id}/checks",
            "GET /api/attempts/{id}/conflict",
            "GET /api/attempts/{id}/diff",
            "GET /api/attempts/{id}/files",
            "GET /api/attempts/{id}/tools/{call}",
            "GET /api/aylul/agent-template",
            "GET /api/aylul/agents",
            "GET /api/aylul/agents/{slug}/env",
            "GET /api/aylul/agents/{slug}/extensions",
            "GET /api/aylul/agents/{slug}/extensions/mcp/{id}/tools",
            "GET /api/aylul/agents/{slug}/threads",
            "GET /api/aylul/extensions",
            "GET /api/aylul/permissions",
            "GET /api/aylul/provider-presets",
            "GET /api/aylul/providers",
            "GET /api/aylul/usage",
            "GET /api/extensions/native/{cli}",
            "GET /api/extensions/native/{cli}/changes/{command_id}",
            "GET /api/extensions/native/{cli}/items/{item}",
            "GET /api/external-connections",
            "GET /api/fs/dirs",
            "GET /api/groups",
            "GET /api/groups/{id}",
            "GET /api/groups/{id}/messages",
            "GET /api/harnesses",
            "GET /api/harnesses/{kind}/account",
            "GET /api/harnesses/{kind}/catalog",
            "GET /api/me",
            "GET /api/openapi.json",
            "GET /api/operations/{id}/context",
            "GET /api/plans/{id}",
            "GET /api/projects",
            "GET /api/projects/{id}/agent-setup",
            "GET /api/projects/{id}/agreements",
            "GET /api/projects/{id}/agreements/{agreement}",
            "GET /api/projects/{id}/agreements/{agreement}/review",
            "GET /api/projects/{id}/code-where",
            "GET /api/projects/{id}/code/files",
            "GET /api/projects/{id}/code/links",
            "GET /api/projects/{id}/code/servers",
            "GET /api/projects/{id}/code/status",
            "GET /api/projects/{id}/codex-designer-extensions",
            "GET /api/projects/{id}/codex-designer-instructions",
            "GET /api/projects/{id}/conversation-roles",
            "GET /api/projects/{id}/decisions",
            "GET /api/projects/{id}/design-targets",
            "GET /api/projects/{id}/design/outcomes",
            "GET /api/projects/{id}/design/outcomes/{outcome}",
            "GET /api/projects/{id}/design/parts",
            "GET /api/projects/{id}/design/parts/{part}",
            "GET /api/projects/{id}/design/vision",
            "GET /api/projects/{id}/elements",
            "GET /api/projects/{id}/elements/{element}/revisions",
            "GET /api/projects/{id}/events",
            "GET /api/projects/{id}/executions",
            "GET /api/projects/{id}/map-proposals",
            "GET /api/projects/{id}/mockups",
            "GET /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}",
            "GET /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/preview",
            "GET /api/projects/{id}/native-access/{cli}",
            "GET /api/projects/{id}/plan-map",
            "GET /api/projects/{id}/planner-extensions",
            "GET /api/projects/{id}/planner-instructions",
            "GET /api/projects/{id}/roadmap-proposals",
            "GET /api/projects/{id}/stage",
            "GET /api/projects/{id}/standards",
            "GET /api/projects/{id}/state",
            "GET /api/projects/{id}/threads",
            "GET /api/projects/{id}/vision-proposals",
            "GET /api/projects/{id}/waiting",
            "GET /api/projects/{id}/workflows",
            "GET /api/rechecks/{recheck}",
            "GET /api/rechecks/{recheck}/output",
            "GET /api/runtime",
            "GET /api/streams",
            "GET /api/subscribe",
            "GET /api/threads/{id}",
            "GET /api/threads/{id}/anchor",
            "GET /api/threads/{id}/attachments/{attachment_id}",
            "GET /api/threads/{id}/entries",
            "GET /api/threads/{id}/entries/page",
            "GET /api/threads/{id}/entries/{entry_id}",
            "GET /api/threads/{id}/operations",
            "GET /api/threads/{id}/queue",
            "GET /api/threads/{id}/tools/{call}",
            "GET /api/version",
            "GET /api/workflows/{id}",
            "GET /api/workflows/{workflow}/recheck",
            "GET /api/workflows/{workflow}/versions/{version}/progress",
            "GET /api/workflows/{workflow}/versions/{version}/tasks/{task}",
            "GET /api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts",
            "GET /api/workflows/{workflow}/versions/{version}/usage",
            "PATCH /api/external-connections/{id}",
            "PATCH /api/me",
            "PATCH /api/projects/{id}",
            "PATCH /api/threads/{id}",
            "POST /api/attempts/{id}/stop",
            "POST /api/aylul/agents",
            "POST /api/aylul/extensions",
            "POST /api/aylul/extensions/mcp",
            "POST /api/aylul/providers",
            "POST /api/aylul/providers/test",
            "POST /api/aylul/providers/{slug}/test",
            "POST /api/code/servers",
            "POST /api/extensions/native/{cli}/changes",
            "POST /api/extensions/native/{cli}/changes/{command_id}/reconcile",
            "POST /api/external-connections",
            "POST /api/external/task-wait",
            "POST /api/fs/dirs",
            "POST /api/groups",
            "POST /api/groups/{id}/messages",
            "POST /api/operations/{id}/stop",
            "POST /api/plans/{id}/archive",
            "POST /api/plans/{id}/unarchive",
            "POST /api/projects",
            "POST /api/projects/{id}/agreements",
            "POST /api/projects/{id}/agreements/{agreement}/agree",
            "POST /api/projects/{id}/code/refresh",
            "POST /api/projects/{id}/decisions/{decision}/accept",
            "POST /api/projects/{id}/decisions/{decision}/decline",
            "POST /api/projects/{id}/design/edits",
            "POST /api/projects/{id}/map-proposals/{proposal_id}/approve",
            "POST /api/projects/{id}/map-proposals/{proposal_id}/decline",
            "POST /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/approve",
            "POST /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/handoff",
            "POST /api/projects/{id}/roadmap-proposals/{proposal_id}/approve",
            "POST /api/projects/{id}/roadmap-proposals/{proposal_id}/decline",
            "POST /api/projects/{id}/threads",
            "POST /api/projects/{id}/threads/{parent}/design-sessions",
            "POST /api/projects/{id}/vision-proposals/{proposal_id}/approve",
            "POST /api/projects/{id}/vision-proposals/{proposal_id}/decline",
            "POST /api/threads/{id}/attachments",
            "POST /api/threads/{id}/context/resend",
            "POST /api/threads/{id}/design-target-suggestions/{entry_id}/dismiss",
            "POST /api/threads/{id}/fork",
            "POST /api/threads/{id}/questions/{question}/answer",
            "POST /api/threads/{id}/queue",
            "POST /api/threads/{id}/queue/{qid}/send-now",
            "POST /api/threads/{id}/session",
            "POST /api/threads/{id}/session/permissions/{request_id}",
            "POST /api/threads/{id}/session/tasks/{task_id}/stop",
            "POST /api/threads/{id}/turns",
            "POST /api/workflows/{id}/approve",
            "POST /api/workflows/{id}/bindings",
            "POST /api/workflows/{workflow}/recheck",
            "POST /api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts",
            "PUT /api/aylul/agents/{slug}",
            "PUT /api/aylul/agents/{slug}/env/{name}",
            "PUT /api/aylul/agents/{slug}/extensions/mcp/{id}/tool-rules",
            "PUT /api/aylul/agents/{slug}/extensions/{kind}/{id}",
            "PUT /api/aylul/extensions/mcp/{id}",
            "PUT /api/aylul/providers/{slug}",
            "PUT /api/aylul/providers/{slug}/key",
            "PUT /api/code/servers/{server}/off",
            "PUT /api/projects/{id}/agent-setup",
            "PUT /api/projects/{id}/agreements/{agreement}",
            "PUT /api/projects/{id}/code/links/{linked}",
            "PUT /api/projects/{id}/codex-designer-extensions/{kind}/{item}",
            "PUT /api/projects/{id}/codex-designer-instructions",
            "PUT /api/projects/{id}/native-access/{cli}",
            "PUT /api/projects/{id}/planner-claude-md",
            "PUT /api/projects/{id}/planner-extensions/{kind}/{item}",
            "PUT /api/projects/{id}/planner-instructions",
            "PUT /api/projects/{id}/standards/additions",
            "PUT /api/streams/subscriptions",
            "PUT /api/threads/{id}/anchor",
            "PUT /api/threads/{id}/design-targets",
            "PUT /api/threads/{id}/session/effort",
            "PUT /api/threads/{id}/session/mode",
            "PUT /api/threads/{id}/session/model",
            "PUT /api/workflows/{workflow}/versions/{version}/tasks/{task}/done",
            "PUT /api/workflows/{workflow}/versions/{version}/tasks/{task}/executor",
        ]
    );
}

/// Ids are UUID strings under their own names; every error a route documents
/// carries `ErrorBody`; the stream is `text/event-stream` and says what its
/// frames are.
#[test]
fn ids_errors_and_the_stream_are_described_as_clients_rely_on() {
    let doc = document();
    let schemas = &doc["components"]["schemas"];
    for id in [
        "ProjectId",
        "ThreadId",
        "ThreadEntryId",
        "OperationId",
        "RuntimeInstanceId",
        "GrantId",
    ] {
        assert_eq!(schemas[id]["type"], "string", "{id}: {}", schemas[id]);
        assert_eq!(schemas[id]["format"], "uuid", "{id}: {}", schemas[id]);
    }
    assert_eq!(
        schemas["Project"]["properties"]["id"]["$ref"],
        "#/components/schemas/ProjectId"
    );

    for (path, item) in doc["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            for (status, response) in op["responses"].as_object().unwrap() {
                if status.starts_with('4') || status.starts_with('5') {
                    if path.ends_with("/revisions/{revision}/preview")
                        && response["content"].get("text/html").is_some()
                    {
                        assert_eq!(response["content"]["text/html"]["schema"]["type"], "string");
                        continue;
                    }
                    // The one exception: a refused run is 409 with Runs' own
                    // code and reason, the pair a task's `start` answer carries;
                    // reading a file outside the task's writes is one, and so is the
                    // brief of an attempt whose context was not recorded, and
                    // the changes of an attempt whose project has no git folder.
                    let runs = path.contains("/tasks/{task}/")
                        || path == "/api/workflows/{workflow}/recheck"
                        || path == "/api/attempts/{id}/files"
                        || path == "/api/attempts/{id}/brief"
                        || path == "/api/attempts/{id}/changes";
                    let expected = if status == "409" && runs {
                        "#/components/schemas/RunRefusal"
                    } else {
                        "#/components/schemas/ErrorBody"
                    };
                    assert_eq!(
                        response["content"]["application/json"]["schema"]["$ref"], expected,
                        "{method} {path} {status}"
                    );
                }
            }
        }
    }

    let stream = &doc["paths"]["/api/subscribe"]["get"]["responses"]["200"];
    assert!(
        stream["content"]["text/event-stream"].is_object(),
        "{stream}"
    );
    let description = stream["description"].as_str().unwrap();
    for kind in [
        "`durable`",
        "`caught-up`",
        "`delta`",
        "`turn-end`",
        "`lagged`",
        "`fatal`",
    ] {
        assert!(description.contains(kind), "{kind} is not described");
    }
}

/// The router serves the document, and every path it names is a real route:
/// none answers the router's own empty 404 or a 405.
#[tokio::test]
async fn the_document_is_served_and_every_path_it_names_is_routed() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (runtime, _report) = shadows_core::AppCore::runtime_for_tests(storage.clone())
        .await
        .unwrap();
    let (bus, _) = tokio::sync::broadcast::channel(64);
    let (_stopping, shutdown) = tokio::sync::watch::channel(false);
    let app = router(AppState {
        core: AppCore::assemble(CoreParts {
            operations: shadows_core::AppCore::operations_for_tests(storage.clone()),
            secrets: shadows_core::testing::secrets(storage.clone(), None),
            sessions: acp::fake_sessions(storage.clone()),
            storage: storage.clone(),
            runtime: Arc::new(runtime),
            handles: Arc::new(LiveHandles::default()),
            bus,
            ui: tokio::sync::broadcast::channel(16).0,
            mcp_url: acp::MCP_URL.to_string(),
        }),
        allowed_origins: Vec::new(),
        shutdown,
    });

    let response = app
        .clone()
        .oneshot(
            Request::get("/api/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(std::str::from_utf8(&body).unwrap(), openapi_document());

    let doc = document();
    for (path, item) in doc["paths"].as_object().unwrap() {
        let uri = path.replace("{id}", "00000000-0000-4000-8000-000000000000");
        let uri = if uri == "/api/subscribe" {
            format!("{uri}?thread_id=00000000-0000-4000-8000-000000000000")
        } else {
            uri
        };
        for method in item.as_object().unwrap().keys() {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method.to_uppercase().as_str())
                        .uri(&uri)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = response.status();
            assert_ne!(status, StatusCode::METHOD_NOT_ALLOWED, "{method} {path}");
            // Only a 404's body is read: the stream's never ends.
            if status == StatusCode::NOT_FOUND {
                let body = axum::body::to_bytes(response.into_body(), 1 << 16)
                    .await
                    .unwrap();
                assert!(
                    !body.is_empty(),
                    "{method} {path} is documented and not routed"
                );
            }
        }
    }

    storage.close().await.unwrap();
}

#[test]
fn person_patch_fields_are_optional_with_explicit_nullability() {
    let doc = document();
    let me = &doc["paths"]["/api/me"];
    assert!(me["get"].is_object());
    assert!(me["patch"].is_object());
    assert!(me.get("put").is_none());
    let patch = &doc["components"]["schemas"]["PersonPatch"];
    assert!(patch.get("required").is_none());
    for field in ["name", "aylul_calls_me", "language"] {
        assert_eq!(
            patch["properties"][field]["type"],
            serde_json::json!(["string", "null"])
        );
    }
    let theme = &patch["properties"]["theme"];
    assert_eq!(theme["$ref"], "#/components/schemas/Theme");
    assert!(theme.get("oneOf").is_none());
}

#[test]
fn bounded_operations_carry_their_client_deadline_and_timeout() {
    let doc = document();
    let op = |method: &str, path: &str| doc["paths"][path][method].clone();
    let timeout = |method: &str, path: &str| op(method, path)["x-shadows-timeout-ms"].as_u64();
    assert_eq!(timeout("get", "/api/projects"), Some(35_000));
    assert_eq!(timeout("get", "/api/version"), Some(35_000));
    assert_eq!(timeout("post", "/api/threads/{id}/turns"), Some(65_000));
    assert_eq!(
        timeout("post", "/api/projects/{id}/code/refresh"),
        Some(135_000)
    );
    assert_eq!(timeout("post", "/api/external/task-wait"), None);
    assert_eq!(timeout("get", "/api/streams"), None);
    assert_eq!(timeout("put", "/api/streams/subscriptions"), Some(35_000));
    assert_eq!(timeout("get", "/api/subscribe"), None);
    assert_eq!(timeout("get", "/api/projects/{id}/events"), None);

    let error_body = "#/components/schemas/ErrorBody";
    let schema = |method: &str, path: &str, status: &str| {
        op(method, path)["responses"][status]["content"]["application/json"]["schema"]["$ref"]
            .as_str()
            .map(str::to_owned)
    };
    assert_eq!(
        schema("get", "/api/projects", "504").as_deref(),
        Some(error_body)
    );
    assert_eq!(
        schema("post", "/api/projects", "504").as_deref(),
        Some(error_body)
    );
    assert_eq!(
        schema("post", "/api/projects", "503").as_deref(),
        Some(error_body)
    );
    assert_eq!(schema("get", "/api/projects", "503"), None);
    assert_eq!(schema("post", "/api/external/task-wait", "504"), None);

    let codes = &doc["components"]["schemas"]["ErrorCode"]["enum"];
    let codes: Vec<&str> = codes
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(codes.contains(&"REQUEST_TIMEOUT"));
    assert!(codes.contains(&"REQUEST_BUSY"));
}
