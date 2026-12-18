//! Harness routes preserve model-change ordering: the harness is checked, then the
//! thread's busyness, before any session is touched.

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;

use std::time::Duration;

use app::{App, call, create_thread, post, start_settled, test_app, test_app_with, wait_terminal};
use serde_json::{Value, json};
use shadows_core::testing::SessionsConfig;

async fn put_model(app: &App, thread: &str, model: &str) -> (u16, Value) {
    let path = format!("/api/threads/{thread}/session/model");
    call(app, "PUT", &path, Some(json!({ "model": model }))).await
}

/// Busy: a model change while a turn runs is THREAD_BUSY, and the
/// running turn's session keeps the model it holds. Stopping the turn then
/// records `Cancelled`. Either check alone refuses it (the early one at once,
/// the lease after its wait), so this pins the answer, not which check gave it.
#[tokio::test]
async fn change_model_is_refused_while_a_turn_runs() {
    let app = test_app().await;
    let op = start_settled(&app, "hang").await;
    let before = app.sessions.offered(&app.thread).await.unwrap();
    let (s, b) = put_model(&app, app.thread.as_str(), "fake-small").await;
    assert_eq!((s, b["code"].as_str()), (409, Some("THREAD_BUSY")), "{b}");
    let after = app.sessions.offered(&app.thread).await.unwrap();
    assert_eq!(
        after.current.model, before.current.model,
        "session untouched"
    );
    assert_eq!(after.current.model, "fake-large");
    let (s, b) = post(&app, &format!("/api/operations/{op}/stop"), json!({})).await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(wait_terminal(&app, &op).await.status_kind, "Cancelled");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// Busy, under the lease: whoever holds the session's events has it
/// to itself, even with no operation for the early check to see (a turn
/// taking the session between the check and the change). The
/// change waits out the lease, is THREAD_BUSY, and leaves the model alone;
/// once the events are given back, the same change is made.
#[tokio::test]
async fn change_model_is_refused_while_another_holds_the_session() {
    let tmp = tempfile::tempdir().unwrap();
    let config = SessionsConfig {
        cancel_wait: Duration::from_millis(200),
        ..acp::test_config()
    };
    let app = test_app_with(tmp.path(), config, acp::MCP_URL)
        .await
        .owning(tmp);
    let opened = app.sessions.open(&app.thread).await.unwrap();
    let held = app
        .sessions
        .lease_events(&app.thread, &opened)
        .await
        .unwrap();
    let (s, b) = put_model(&app, app.thread.as_str(), "fake-small").await;
    assert_eq!((s, b["code"].as_str()), (409, Some("THREAD_BUSY")), "{b}");
    let offered = app.sessions.offered(&app.thread).await.unwrap();
    assert_eq!(offered.current.model, "fake-large", "session untouched");
    app.sessions
        .give_back_events(&app.thread, &opened, held)
        .await;
    let (s, b) = put_model(&app, app.thread.as_str(), "fake-small").await;
    assert_eq!(
        (s, b["current"]["model"].as_str()),
        (200, Some("fake-small"))
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// The early busy check comes before the session: a thread with an operation
/// not yet ended is refused without opening an adapter. Without it, nothing
/// holds the lease here, so the session would open and its model change.
#[tokio::test]
async fn change_model_on_a_busy_thread_opens_no_session() {
    let app = test_app().await;
    shadows_core::Turns::create_pending_operation_for_test(
        &app.storage,
        &app.thread,
        app.runtime.instance_id(),
    )
    .await
    .unwrap();
    let (s, b) = put_model(&app, app.thread.as_str(), "fake-small").await;
    assert_eq!((s, b["code"].as_str()), (409, Some("THREAD_BUSY")), "{b}");
    assert_eq!(app.sessions.live_count().await, 0, "no session was opened");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// Harness availability is checked before any session work.
#[tokio::test]
async fn change_model_on_an_unavailable_harness_opens_no_session() {
    let app = test_app().await;
    let t = create_thread(
        &app,
        json!({ "command_id": "c9", "title": "x", "harness": "codex" }),
    )
    .await;
    let (s, b) = put_model(&app, t["id"].as_str().unwrap(), "fake-small").await;
    assert_eq!(
        (s, b["code"].as_str()),
        (422, Some("HARNESS_UNAVAILABLE")),
        "{b}"
    );
    assert_eq!(app.sessions.live_count().await, 0, "no session was opened");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// Harness carries no command: opening a session and changing its model
/// record nothing in the command log, so there is no
/// fingerprint for the move to shift.
#[tokio::test]
async fn harness_calls_record_no_command() {
    let app = test_app().await;
    let thread = app.thread.as_str().to_string();
    let count = || async {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM command_record")
            .fetch_one(app.storage.reader())
            .await
            .unwrap();
        n
    };
    let before = count().await;
    let (s, b) = post(&app, &format!("/api/threads/{thread}/session"), json!({})).await;
    assert_eq!(s, 200, "{b}");
    let (s, b) = put_model(&app, &thread, "fake-small").await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(count().await, before, "no command was recorded");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

async fn grant_rows(app: &App) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM mcp_grant")
        .fetch_one(app.storage.reader())
        .await
        .unwrap()
}

/// An executor thread whose attempt is gone is refused before any adapter
/// starts: no process is spawned (not even one started and then killed), no
/// session is live and no grant is issued. A planner's opening still spawns
/// once, and its cached session is reused without another spawn.
#[tokio::test]
async fn executor_open_without_attempt_spawns_nothing() {
    let app = test_app().await;
    let t = create_thread(
        &app,
        json!({ "command_id": "executor-gone", "title": "ended attempt" }),
    )
    .await;
    let executor = t["id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE planning_thread SET kind = 'executor' WHERE id = ?")
        .bind(&executor)
        .execute(app.storage.reader())
        .await
        .unwrap();
    let (spawned, live, grants) = (
        app.sessions.spawn_count(),
        app.sessions.live_count().await,
        grant_rows(&app).await,
    );
    let (s, body) = post(&app, &format!("/api/threads/{executor}/session"), json!({})).await;
    assert_eq!(s, 502, "{body}");
    assert_eq!(body["code"], "HARNESS_START_FAILED");
    assert_eq!(
        app.sessions.spawn_count(),
        spawned,
        "no adapter was spawned"
    );
    assert_eq!(app.sessions.live_count().await, live);
    assert_eq!(grant_rows(&app).await, grants, "no grant was issued");

    let planner = app.thread.as_str();
    let (s, body) = post(&app, &format!("/api/threads/{planner}/session"), json!({})).await;
    assert_eq!(s, 200, "{body}");
    assert_eq!(app.sessions.spawn_count(), spawned + 1, "the planner opens");
    let (s, body) = post(&app, &format!("/api/threads/{planner}/session"), json!({})).await;
    assert_eq!(s, 200, "{body}");
    assert_eq!(
        app.sessions.spawn_count(),
        spawned + 1,
        "the cached session is reused"
    );

    app.core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
