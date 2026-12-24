//! A client disconnecting never cancels or strands work.
//!
//! Hyper drops a handler's future when its connection closes. Here each
//! request's future is dropped after its first poll through the real router,
//! which is that, and the work the request began must still reach its end.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use serde_json::{Value, json};
use shadows::cli::router;
use shadows_core::ThreadId;
use shadows_core::testing::LiveHandles;
use shadows_core::testing::Storage;
use shadows_core::{AppCore, CoreParts};
use shadows_http::AppState;
use tower::ServiceExt;

use shadows_core::testing::acp;

/// The turn still starts and runs, and the stop still terminates it and
/// records `Cancelled` — nothing is left `Pending`, or `Running` over a dead
/// tree, because the client that asked went away mid-request.
#[tokio::test]
async fn a_client_that_disconnects_mid_request_strands_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (runtime, _report) = shadows_core::AppCore::runtime_for_tests(storage.clone())
        .await
        .unwrap();
    let (bus, _) = tokio::sync::broadcast::channel(64);
    let (_stopping, shutdown) = tokio::sync::watch::channel(false);
    let handles = Arc::new(LiveHandles::default());
    let app = router(AppState {
        core: AppCore::assemble(CoreParts {
            operations: shadows_core::AppCore::operations_for_tests(storage.clone()),
            secrets: shadows_core::testing::secrets(storage.clone(), None),
            storage: storage.clone(),
            runtime: Arc::new(runtime),
            sessions: acp::fake_sessions(storage.clone()),
            handles: handles.clone(),
            bus,
            ui: tokio::sync::broadcast::channel(16).0,
            mcp_url: acp::MCP_URL.to_string(),
        }),
        allowed_origins: Vec::new(),
        shutdown,
    });

    // Its own empty folder: a turn reads the whole of its project's.
    let folder = tempfile::tempdir().unwrap();
    let project = post(
        &app,
        "/api/projects",
        json!({
            "command_id": "c1", "slug": "demo", "name": "Demo",
            "directory": folder.path(),
        }),
    )
    .await;
    let thread = post(
        &app,
        &format!("/api/projects/{}/threads", project["id"].as_str().unwrap()),
        json!({ "command_id": "c2", "title": "T" }),
    )
    .await;
    let thread = ThreadId::from_literal(thread["id"].as_str().unwrap());

    let start = Request::post(format!("/api/threads/{}/turns", thread.as_str()))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "command_id": uuid::Uuid::new_v4().to_string(),
                "prompt": "hang",
                "model": "fake-large",
                "mode": "acceptEdits",
                "effort": "high",
            })
            .to_string(),
        ))
        .unwrap();
    let dropped = tokio::time::timeout(Duration::ZERO, app.clone().oneshot(start)).await;
    assert!(
        dropped.is_err(),
        "the request ended before it could be dropped"
    );

    let op = wait_for(|| async {
        let ops = shadows_core::Turns::list_operations_for_thread_for_test(&storage, &thread)
            .await
            .unwrap();
        ops.into_iter()
            .find(|op| op.status_kind == "Running")
            .map(|op| op.id)
    })
    .await
    .expect("the turn never ran after its request was dropped");

    let stop = Request::post(format!("/api/operations/{}/stop", op.as_str()))
        .body(Body::empty())
        .unwrap();
    let dropped = tokio::time::timeout(Duration::ZERO, app.clone().oneshot(stop)).await;
    assert!(
        dropped.is_err(),
        "the request ended before it could be dropped"
    );

    let status = wait_for(|| async {
        let op = shadows_core::Turns::get_operation_for_test(&storage, &op)
            .await
            .unwrap();
        op.finished_at.is_some().then_some(op.status_kind)
    })
    .await
    .expect("the stop never finished after its request was dropped");
    assert_eq!(status, "Cancelled");
    assert!(!handles.contains(&op).await);

    storage.close().await.unwrap();
}

async fn post(app: &Router, uri: &str, body: Value) -> Value {
    let request = Request::post(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// Polls `probe` until it answers, for up to twenty seconds.
async fn wait_for<T, F: std::future::Future<Output = Option<T>>>(
    probe: impl Fn() -> F,
) -> Option<T> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while tokio::time::Instant::now() < deadline {
        if let Some(found) = probe().await {
            return Some(found);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    None
}
