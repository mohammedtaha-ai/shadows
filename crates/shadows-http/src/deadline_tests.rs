use axum::http::Method;

use super::Deadline::{self, Finish, Managed, Read};
use super::EXCEPTIONS;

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
