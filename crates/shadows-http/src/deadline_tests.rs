use axum::http::Method;

use super::Deadline::{self, Finish, Managed, Read};
use super::EXCEPTIONS;
use super::{DeadlinePool, run_with_deadline};
use axum::response::IntoResponse;
use std::time::Duration;

#[tokio::test]
async fn finish_work_completes_after_timeout() {
    let pool = DeadlinePool::new();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let result = run_with_deadline(
        &pool,
        Finish(30),
        "/api/projects",
        Duration::from_millis(20),
        async move {
            tokio::time::sleep(Duration::from_millis(60)).await;
            tx.send(()).unwrap();
            ().into_response()
        },
    )
    .await;
    assert_eq!(result.status(), 504);
    rx.await.unwrap();
}

#[tokio::test]
async fn late_work_is_bounded_and_drained_on_shutdown() {
    let pool = DeadlinePool::new();
    let (tx, rx) = tokio::sync::watch::channel(false);
    let mut jobs = tokio::task::JoinSet::new();
    for _ in 0..100 {
        let pool = pool.clone();
        let mut rx = rx.clone();
        jobs.spawn(async move {
            run_with_deadline(
                &pool,
                Finish(30),
                "/api/projects",
                Duration::from_millis(20),
                async move {
                    rx.changed().await.unwrap();
                    ().into_response()
                },
            )
            .await
        });
    }
    let mut refused = 0;
    while let Some(job) = jobs.join_next().await {
        let res = job.unwrap();
        if res.status() == 503 {
            assert_eq!(res.headers()["retry-after"], "2");
            refused += 1;
        } else {
            assert_eq!(res.status(), 504);
        }
    }
    assert_eq!(refused, 68);
    let stop = || async { ().into_response() };
    assert_eq!(
        run_with_deadline(
            &pool,
            Finish(30),
            "/api/operations/{id}/stop",
            Duration::from_secs(1),
            stop()
        )
        .await
        .status(),
        200
    );
    pool.close_admission();
    assert_eq!(
        run_with_deadline(
            &pool,
            Finish(30),
            "/api/operations/{id}/stop",
            Duration::from_secs(1),
            stop()
        )
        .await
        .status(),
        503
    );
    assert!(!pool.drain(Duration::from_millis(5)).await);
    tx.send(true).unwrap();
    assert!(pool.drain(Duration::from_secs(1)).await);
}

#[tokio::test]
async fn external_wait_and_stream_survive_ordinary_bound() {
    for (method, path) in [
        (Method::POST, "/api/external/task-wait"),
        (Method::GET, "/api/subscribe"),
        (Method::POST, "/mcp"),
    ] {
        let res = run_with_deadline(
            &DeadlinePool::new(),
            policy(method, path),
            path,
            Duration::ZERO,
            async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                ().into_response()
            },
        )
        .await;
        assert_eq!(res.status(), 200);
    }
}

fn policy(method: Method, template: &str) -> Deadline {
    Deadline::for_route(&method, template)
}

/// Every operation the route table serves, as (method, template).
fn operations() -> Vec<(String, String)> {
    let doc = serde_json::to_value(crate::routes().into_openapi()).expect("plain data");
    let mut found = Vec::new();
    for (path, item) in doc["paths"].as_object().expect("paths") {
        for method in item.as_object().expect("a path item").keys() {
            found.push((method.to_uppercase(), path.clone()));
        }
    }
    found
}

#[test]
fn all_deadline_exceptions_are_real_operations() {
    let operations = operations();
    for (method, path, _) in EXCEPTIONS {
        assert!(
            operations.iter().any(|(m, p)| m == method && p == path),
            "the deadline table names {method} {path}, which is not routed"
        );
    }
    assert_eq!(policy(Method::GET, "/api/projects"), Read(30));
    assert_eq!(policy(Method::POST, "/api/projects"), Finish(30));
    assert_eq!(policy(Method::DELETE, "/api/threads/{id}"), Finish(30));
    assert_eq!(policy(Method::GET, "/api/version"), Read(30));
    assert_eq!(policy(Method::POST, "/api/external/task-wait"), Managed);
    assert_eq!(policy(Method::GET, "/api/streams"), Managed);
    assert_eq!(policy(Method::GET, "/api/subscribe"), Managed);
    assert_eq!(policy(Method::GET, "/api/projects/{id}/events"), Managed);
    assert_eq!(
        policy(Method::GET, "/api/rechecks/{recheck}/output"),
        Managed
    );
    assert_eq!(policy(Method::POST, "/mcp"), Managed);
    assert_eq!(
        policy(Method::GET, "/api/extensions/native/{cli}"),
        Read(130)
    );
    assert_eq!(
        policy(Method::GET, "/api/extensions/native/{cli}/items/{item}"),
        Read(130)
    );
    assert_eq!(
        policy(Method::POST, "/api/extensions/native/{cli}/changes"),
        Finish(100)
    );
    assert_eq!(
        policy(
            Method::POST,
            "/api/extensions/native/{cli}/changes/{command_id}/reconcile"
        ),
        Finish(130)
    );
    assert_eq!(
        policy(Method::POST, "/api/projects/{id}/code/refresh"),
        Finish(130)
    );
    // Ordinary code reads start no language server.
    assert_eq!(
        policy(Method::GET, "/api/projects/{id}/code/status"),
        Read(30)
    );
    // A substring of a bounded template is not that template.
    assert_eq!(policy(Method::GET, "/api/subscribe/x"), Read(30));
}

/// The handlers that reach `Sessions::open` or `open_for_images`. A new
/// caller of either joins this list and the table together.
const SESSION_OPENERS: &[(&str, &str)] = &[
    ("POST", "/api/threads/{id}/session"),
    ("PUT", "/api/threads/{id}/session/model"),
    ("PUT", "/api/threads/{id}/session/effort"),
    ("PUT", "/api/threads/{id}/session/mode"),
    ("POST", "/api/threads/{id}/turns"),
    ("POST", "/api/threads/{id}/queue"),
    ("POST", "/api/threads/{id}/queue/{qid}/send-now"),
    ("POST", "/api/groups/{id}/messages"),
    (
        "POST",
        "/api/projects/{id}/threads/{parent}/design-sessions",
    ),
    (
        "POST",
        "/api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts",
    ),
    ("POST", "/api/works/{work}/send-back"),
];

#[test]
fn every_session_opener_has_the_session_bound() {
    for (method, path) in SESSION_OPENERS {
        let method = Method::from_bytes(method.as_bytes()).expect("a method");
        assert_eq!(policy(method, path), Finish(60), "{path}");
    }
    let sixty = EXCEPTIONS
        .iter()
        .filter(|(_, _, d)| *d == Finish(60))
        .count();
    assert_eq!(sixty, SESSION_OPENERS.len());
}

#[test]
fn a_client_waits_five_seconds_past_the_server() {
    assert_eq!(Read(30).client_ms(), Some(35_000));
    assert_eq!(Finish(130).client_ms(), Some(135_000));
    assert_eq!(Managed.client_ms(), None);
}

#[tokio::test]
async fn a_timeout_answers_its_code_and_nothing_else() {
    let response = axum::response::IntoResponse::into_response(crate::Failure::request_timeout());
    assert_eq!(response.status().as_u16(), 504);
    let body = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"code": "REQUEST_TIMEOUT", "message": "The request timed out."})
    );
    let response = axum::response::IntoResponse::into_response(crate::Failure::request_busy());
    assert_eq!(response.status().as_u16(), 503);
    let code = serde_json::to_value(shadows_core::ErrorCode::RequestTimeout).unwrap();
    assert_eq!(code, "REQUEST_TIMEOUT");
    let code = serde_json::to_value(shadows_core::ErrorCode::RequestBusy).unwrap();
    assert_eq!(code, "REQUEST_BUSY");
}
