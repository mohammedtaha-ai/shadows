use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/plan.rs"]
mod plan;
#[tokio::test]
async fn roles_differ_by_entry_mode() {
    let a = app::test_app().await;
    let uri = format!("/api/projects/{}/conversation-roles", a.project);
    let (status, roles) = app::call(&a, "GET", &uri, None).await;
    assert_eq!(status, 200);
    assert_eq!(roles["default_role"], "planner");
    let designer = &roles["roles"][1];
    assert_eq!(designer["id"], "ui_ux");
    assert!(
        designer["harnesses"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["kind"] == "claude-code" && h["available"] == true)
    );
    app::shut_down_app(a).await;
}
