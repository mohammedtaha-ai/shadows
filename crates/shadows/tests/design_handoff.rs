use serde_json::json;
use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[tokio::test]
async fn missing_revision_never_creates_a_planner() {
    let a = app::test_app().await;
    let uri = format!(
        "/api/projects/{}/mockups/missing/revisions/1/handoff",
        a.project
    );
    let (_, answer) = app::post(
        &a,
        &uri,
        json!({"command_id":"missing","destination":{"kind":"new","harness":"claude-code"}}),
    )
    .await;
    assert!(answer["code"].is_string(), "{answer}");
    let (_, threads) = app::call(
        &a,
        "GET",
        &format!("/api/projects/{}/threads", a.project),
        None,
    )
    .await;
    assert_eq!(threads.as_array().unwrap().len(), 1);
    app::shut_down_app(a).await;
}
