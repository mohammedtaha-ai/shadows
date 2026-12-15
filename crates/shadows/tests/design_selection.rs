use serde_json::json;
use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/plan.rs"]
mod plan;
#[tokio::test]
async fn planner_cannot_acquire_designer_scope() {
    let a = app::test_app().await;
    let (status, _) = app::call(
        &a,
        "PUT",
        &format!("/api/threads/{}/design-targets", a.thread),
        Some(json!({"command_id":"set","expected_scope_revision":1,"targets":[]})),
    )
    .await;
    assert_eq!(status, 422);
    app::shut_down_app(a).await;
}
