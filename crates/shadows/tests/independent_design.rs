use serde_json::json;
use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/plan.rs"]
mod plan;

#[tokio::test]
async fn independent_design_needs_approved_work_and_a_known_role() {
    let a = app::test_app().await;
    let url = format!("/api/projects/{}/threads", a.project);
    for role in ["ui_ux", "unregistered"] {
        let (status, _) = app::post(
            &a,
            &url,
            json!({"command_id":role,"title":"designer","harness":"claude-code","agent_role":role}),
        )
        .await;
        assert_eq!(status, 422);
    }
    let (_, threads) = app::call(&a, "GET", &url, None).await;
    assert_eq!(threads.as_array().unwrap().len(), 1);
    app::shut_down_app(a).await
}
