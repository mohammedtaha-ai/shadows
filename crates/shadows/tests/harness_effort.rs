//! The effort a thread's session runs at: no `default`
//! asked of the adapter, an effort set as soon as it is picked, and the
//! effort remembered per model.

use serde_json::{Value, json};

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;

use app::{App, call, get_json, names, post, start_and_finish, test_app};

fn session_path(app: &App) -> String {
    format!("/api/threads/{}/session", app.thread)
}

async fn put(app: &App, what: &str, value: &str) -> (u16, Value) {
    let path = format!("/api/threads/{}/session/{what}", app.thread);
    call(app, "PUT", &path, Some(json!({ what: value }))).await
}

fn current(c: &Value) -> (&str, Option<&str>) {
    (
        c["current"]["model"].as_str().unwrap(),
        c["current"]["effort"].as_str(),
    )
}

/// `initialize` advertises the adapter's `recommendedValue`, under
/// which it offers no effort or model `default`. What the fake received is
/// what Shadows sent.
#[tokio::test]
async fn initialize_advertises_recommended_value() {
    let app = test_app().await;
    let done = start_and_finish(&app, "report", app::default_settings()).await;
    assert_eq!(done.status_kind, "Completed");
    let reply: Value = serde_json::from_str(&app::last_agent_entry(&app).await.body).unwrap();
    assert_eq!(
        reply["client_meta"],
        json!({ "jetbrains": { "air": { "version": 1,
            "capabilities": ["recommendedValue", "asyncTasks"] } } })
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A picked effort is set at once and answered as `POST /session`
/// answers; twice is the same state, and nothing is remembered.
#[tokio::test]
async fn picking_an_effort_sets_it_at_once() {
    let app = test_app().await;
    let (s, c) = put(&app, "effort", "low").await;
    assert_eq!(s, 200, "{c}");
    assert_eq!(current(&c), ("fake-large", Some("low")));
    assert_eq!(names(&c["efforts"]), ["low", "high", "max"]);
    let (_, again) = put(&app, "effort", "low").await;
    assert_eq!(again, c, "the same effort twice is the same state");
    let (_, opened) = post(&app, &session_path(&app), json!({})).await;
    assert_eq!(opened, c, "the session answers the effort it now holds");
    let h: Vec<Value> = get_json(&app, "/api/harnesses").await;
    assert!(h[0]["remembered"].is_null(), "only a turn is remembered");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_effort_the_model_does_not_offer_is_not_offered() {
    let app = test_app().await;
    let (s, b) = put(&app, "effort", "xhigh").await;
    assert_eq!((s, b["code"].as_str()), (422, Some("SETTING_NOT_OFFERED")));
    put(&app, "model", "fake-tiny").await;
    let (s, b) = put(&app, "effort", "low").await;
    assert_eq!(
        (s, b["code"].as_str()),
        (422, Some("SETTING_NOT_OFFERED")),
        "a model with no effort offers none"
    );
    let (_, c) = put(&app, "model", "fake-large").await;
    assert_eq!(current(&c), ("fake-large", Some("high")), "unchanged");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_running_turns_effort_is_not_changed() {
    let app = test_app().await;
    let op = app::start_settled(&app, "hang").await;
    let (s, b) = put(&app, "effort", "low").await;
    assert_eq!((s, b["code"].as_str()), (409, Some("THREAD_BUSY")), "{b}");
    let (s, _) = post(&app, &format!("/api/operations/{op}/stop"), json!({})).await;
    assert_eq!(s, 200);
    app::wait_terminal(&app, &op).await;
    let (s, c) = put(&app, "effort", "low").await;
    assert_eq!((s, current(&c)), (200, ("fake-large", Some("low"))));

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A turn remembers its effort for its model. Choosing a model, or
/// opening a session, comes back at that model's effort; a model no turn ran
/// on starts at the harness's current value (the fake's `high`).
#[tokio::test]
async fn the_effort_is_remembered_per_model() {
    let app = test_app().await;
    let settings =
        |model, effort| json!({ "model": model, "mode": "acceptEdits", "effort": effort });
    let done = start_and_finish(&app, "hi", settings("fake-small", "low")).await;
    assert_eq!(done.status_kind, "Completed");
    let (_, c) = put(&app, "model", "fake-large").await;
    assert_eq!(current(&c), ("fake-large", Some("high")), "never used");

    let done = start_and_finish(&app, "hi", settings("fake-large", "max")).await;
    assert_eq!(done.status_kind, "Completed");
    let (_, c) = put(&app, "model", "fake-small").await;
    assert_eq!(current(&c), ("fake-small", Some("low")));
    let (_, c) = put(&app, "model", "fake-large").await;
    assert_eq!(current(&c), ("fake-large", Some("max")));

    // A new session opens at the last model and its effort.
    put(&app, "effort", "low").await;
    app.sessions.terminate(&app.thread).await.unwrap();
    let (_, c) = post(&app, &session_path(&app), json!({})).await;
    assert_eq!(current(&c), ("fake-large", Some("max")));
    let h: Vec<Value> = get_json(&app, "/api/harnesses").await;
    assert_eq!(
        h[0]["remembered"],
        json!({ "model": "fake-large", "effort": "max" })
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
