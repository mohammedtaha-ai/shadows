//! A blocked upload times out inside CORS, but the started command still settles.
use axum::{
    body::{Body, Bytes},
    http::Request,
};
use serde_json::{Value, json};
use shadows_core::testing::acp;
use shadows_http::{AppState, DeadlinePool};
use std::time::Duration;
use tower::ServiceExt;
#[path = "fixtures/app.rs"]
mod app;

#[tokio::test]
async fn timeout_has_cors_and_trace_status() {
    let mut app = app::test_app().await;
    let origin = "http://localhost:5173";
    let (_shutdown, shutdown) = tokio::sync::watch::channel(false);
    let pool = DeadlinePool::new();
    app.router = shadows_http::router(
        AppState {
            core: app.core.clone(),
            allowed_origins: vec![origin.into()],
            shutdown,
        },
        axum::Router::new().route("/mcp", axum::routing::get(|| async { "ok" })),
        pool.clone(),
    );
    let path = format!("/api/projects/{}/threads", app.project);
    let request = |method: &str| {
        Request::builder()
            .method(method)
            .uri(&path)
            .header("origin", origin)
            .header("content-type", "application/json")
    };
    let pre = app
        .router
        .clone()
        .oneshot(
            request("OPTIONS")
                .header("access-control-request-method", "POST")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(pre.status().is_success());
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(1);
    let body = Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx));
    let res = app
        .router
        .clone()
        .oneshot(request("POST").body(body).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), 504);
    assert_eq!(res.headers()["access-control-allow-origin"], origin);
    let bytes = axum::body::to_bytes(res.into_body(), 4096).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap()["code"],
        "REQUEST_TIMEOUT"
    );
    let cmd = json!({"title":"Late","command_id":"late-1"});
    tx.send(Ok(Bytes::from(cmd.to_string()))).await.unwrap();
    drop(tx);
    assert!(pool.drain(Duration::from_secs(5)).await);
    let created = app::create_thread(&app, cmd).await;
    let list: Vec<Value> = app::get_json(&app, &path).await;
    assert_eq!(list.iter().filter(|t| t["title"] == "Late").count(), 1);
    assert!(list.iter().any(|t| t["id"] == created["id"]));
    pool.close_admission();
    let mcp = app
        .router
        .clone()
        .oneshot(Request::get("/mcp").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(mcp.status(), 200);
    app::shut_down_app(app).await;
}
