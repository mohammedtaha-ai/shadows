//! A project's Planner instructions: each save a new numbered
//! version, nothing overwritten, the current one the highest number.

use serde_json::{Value, json};

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;

use app::{call, get_json, test_app};

#[tokio::test]
async fn the_saved_event_does_not_carry_the_body() {
    let app = test_app().await;
    let body = "Keep every task under a day. لا تكتب رمزاً قبل الخطة.";
    app.core
        .instructions()
        .save("s1".to_string(), &app.project, body)
        .await
        .unwrap();
    let events: Vec<(String, String)> = sqlx::query_as(
        "SELECT kind, payload_json FROM durable_event WHERE project_id = ? ORDER BY seq",
    )
    .bind(app.project.as_str())
    .fetch_all(app.storage.reader())
    .await
    .unwrap();
    let saved: Vec<Value> = events
        .iter()
        .filter(|(k, _)| k == "PlannerInstructionsSaved")
        .map(|(_, p)| serde_json::from_str(p).unwrap())
        .collect();
    assert_eq!(saved, [json!({ "number": 1 })]);
    assert!(events.iter().all(|(_, p)| !p.contains("Keep every task")));

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn the_routes_read_and_save_a_version() {
    let app = test_app().await;
    let path = format!("/api/projects/{}/planner-instructions", app.project);
    let none: Value = get_json(&app, &path).await;
    assert_eq!(none, Value::Null);

    let body = "خطط بمهام صغيرة.";
    let (status, saved) = call(
        &app,
        "PUT",
        &path,
        Some(json!({ "command_id": "s1", "body": body })),
    )
    .await;
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["number"], 1);
    assert_eq!(saved["body"], body);
    assert!(saved["created_at"].is_string());
    assert_eq!(
        saved.as_object().unwrap().len(),
        3,
        "number, body, created_at: {saved}"
    );
    let current: Value = get_json(&app, &path).await;
    assert_eq!(current, saved);

    // The same command id with another body is a conflict, not a save.
    let (status, conflict) = call(
        &app,
        "PUT",
        &path,
        Some(json!({ "command_id": "s1", "body": "other" })),
    )
    .await;
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["code"], "COMMAND_CONFLICT");

    let unknown = "/api/projects/00000000-0000-4000-8000-000000000000/planner-instructions";
    let (status, missing) = call(
        &app,
        "PUT",
        unknown,
        Some(json!({ "command_id": "s2", "body": "x" })),
    )
    .await;
    assert_eq!(status, 404, "{missing}");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
