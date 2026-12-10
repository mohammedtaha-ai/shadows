use serde_json::json;
use shadows_core::testing::acp;

#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/plan.rs"]
mod plan;

#[tokio::test]
async fn a_planner_offer_opens_one_fresh_child_with_the_selected_harness() {
    let server = listening::listening_app().await;
    let project = &server.app.project;
    let parent = &server.app.thread;
    let seed = server
        .app
        .core
        .design()
        .seed_elements_for_tests(project)
        .await
        .unwrap();
    let turn = app::start_settled(&server.app, "hang").await;
    let planner = listening::thread_client(&server, parent).await;
    let screen = listening::ok(
        &planner,
        "design_element_put",
        json!({
            "command_id": "login-screen",
            "part_id": seed.frontend,
            "outcomes": [seed.outcome],
            "content": {"kind": "screen", "name": "Login", "purpose": "Sign in"}
        }),
    )
    .await;
    let offer = listening::ok(
        &planner,
        "design_session_offer",
        json!({
            "command_id": "design-login",
            "screens": [{"id": screen["id"], "revision": screen["revision"]}]
        }),
    )
    .await;
    assert_eq!(offer["parent_thread_id"], parent.as_str());
    let uri = format!("/api/projects/{project}/threads/{parent}/design-sessions");
    let setup = format!("/api/projects/{project}/agent-setup");
    let (status, _) = app::call(
        &server.app,
        "PUT",
        &setup,
        Some(json!({"command_id":"install-designer","action":"install"})),
    )
    .await;
    assert_eq!(status, 200);

    let (status, child) = app::post(
        &server.app,
        &uri,
        json!({"command_id":"start","offer_id":offer["offer_id"],"designer_harness":"claude-code"}),
    )
    .await;
    assert_eq!(status, 200, "{child}");
    assert_eq!(child["design_parent_thread_id"], parent.as_str());
    assert_eq!(child["harness"], "claude-code");
    assert_ne!(child["id"], parent.as_str());
    let entries = format!("/api/threads/{}/entries", child["id"].as_str().unwrap());
    let (status, history) = app::call(&server.app, "GET", &entries, None).await;
    assert_eq!(status, 200);
    assert_eq!(history, json!([]));
    let (status, again) = app::post(
        &server.app, &uri,
        json!({"command_id":"reopen","offer_id":offer["offer_id"],"designer_harness":"claude-code"}),
    ).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["id"], child["id"]);
    let (_, threads) = app::call(
        &server.app,
        "GET",
        &format!("/api/projects/{project}/threads"),
        None,
    )
    .await;
    assert_eq!(threads.as_array().unwrap().len(), 2);
    let child_id = shadows_core::ThreadId::from_recorded(child["id"].as_str().unwrap().into());
    let child_mcp = listening::thread_client(&server, &child_id).await;
    let inventory = child_mcp.list_all_tools().await.unwrap();
    assert!(
        inventory
            .iter()
            .any(|tool| tool.name == "design_session_report")
    );
    assert!(inventory.iter().all(|tool| tool.name != "plan_edit"));

    let follow_up = json!({
        "command_id": "clarify-copy", "child_thread_id": child_id, "message": "Use the short label."
    });
    let message = listening::ok(&planner, "design_session_follow_up", follow_up.clone()).await;
    assert_eq!(
        listening::ok(&planner, "design_session_follow_up", follow_up).await,
        message
    );
    assert_eq!(message["author"]["id"], parent.as_str());
    let entries = listening::ok(
        &planner,
        "design_session_transcript",
        json!({"child_thread_id": child_id, "limit": 10}),
    )
    .await;
    assert_eq!(entries, json!([message]));
    let report = listening::ok(
        &child_mcp,
        "design_session_report",
        json!({
            "command_id": "report", "source_ordinal": 1, "message": "Updated the label."
        }),
    )
    .await;
    assert_eq!(report["card"]["source_entry_id"], message["id"]);
    assert_eq!(report["author"]["id"], child_id.as_str());
    child_mcp.cancel().await.unwrap();

    server.app.core.turns().stop(&turn).await.unwrap();
    planner.cancel().await.unwrap();
    app::shut_down_app(server.app).await;
}
