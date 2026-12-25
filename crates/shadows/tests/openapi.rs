//! The OpenAPI document the protocol is described, not copied.
//!
//! **The decision this file owns.** Clients generate their types from
//! `api/openapi.json`, so that file is the protocol as a client sees it. It is
//! generated from the route table, never written, and the first test below
//! regenerates it and fails on any difference. A route change therefore
//! reaches the checked-in document in the same commit, or the build is red:
//!
//! ```text
//! UPDATE_OPENAPI=1 cargo test --test all openapi::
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
         \n    UPDATE_OPENAPI=1 cargo test --test all openapi::\n"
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
                    // brief of an attempt whose context was not recorded, the
                    // changes of an attempt whose project has no git folder, its
                    // files that cannot be put back, and
                    // the person's word on the lesson of a stopped task.
                    let runs = path.contains("/versions/{version}/tasks/{task}/")
                        || path == "/api/projects/{id}/lessons/{task}"
                        || path == "/api/workflows/{workflow}/recheck"
                        || path == "/api/attempts/{id}/files"
                        || path == "/api/attempts/{id}/brief"
                        || path == "/api/attempts/{id}/put-back"
                        || path == "/api/attempts/{id}/changes";
                    // A refused work names the works and files it is about too.
                    let works = path.starts_with("/api/works/")
                        || path.ends_with("/works/prepare")
                        || path.ends_with("/work-modes");
                    let expected = if status == "409" && runs {
                        "#/components/schemas/RunRefusal"
                    } else if status == "409" && works {
                        "#/components/schemas/WorkRefusal"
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
