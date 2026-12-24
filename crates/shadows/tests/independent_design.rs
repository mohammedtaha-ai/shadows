//! A designer conversation before any map, roadmap or plan.
use serde_json::json;
use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/plan.rs"]
mod plan;

#[tokio::test]
async fn a_designer_settles_the_identity_and_draws_its_own_screen_with_no_plan() {
    let server = listening::listening_unseeded().await;
    let project = &server.app.project;
    let threads = format!("/api/projects/{project}/threads");
    let (status, thread) = app::post(
        &server.app,
        &threads,
        json!({"command_id":"designer","title":"Look","harness":"claude-code",
               "agent_role":"ui_ux"}),
    )
    .await;
    assert_eq!(status, 200, "{thread}");
    let id = thread["id"].as_str().unwrap();
    app::start_on(&server.app, id, "hang", app::default_settings()).await;
    let thread_id = shadows_core::ThreadId::from_recorded(id.into());
    let designer = listening::thread_client(&server, &thread_id).await;

    let identity = json!({"command_id":"look","label":"Calm","content":{
        "name":"Rasid","light":{"primary":"#0f766e","on_primary":"#ffffff"}}});
    listening::ok(&designer, "identity_put", identity).await;
    let written = listening::ok(
        &designer,
        "design_elements_put",
        json!({"command_id":"screens","elements":[
            {"content":{"kind":"screen","name":"Home","purpose":"See today's reports"}}]}),
    )
    .await;
    let screen = json!({"id":written[0]["id"],"revision":written[0]["revision"]});
    let targets = listening::ok(&designer, "mockup_targets", json!({})).await;
    assert_eq!(
        targets[0]["id"], screen["id"],
        "what it writes, it may draw: {targets}"
    );
    let saved = listening::ok(
        &designer,
        "mockup_save",
        json!({"command_id":"draw","screen":screen,"expected_revision":0,"files":[
            {"path":"index.html","encoding":"utf8","content":"<main>Home</main>"}]}),
    )
    .await;

    // The person approves the look and everything written, still with no plan.
    let approve = format!(
        "/api/projects/{project}/mockups/{}/revisions/1/approve",
        saved["mockup_id"].as_str().unwrap()
    );
    let body = json!({"command_id":"look-ok","expected_screen_revision":1});
    let (status, approved) = app::post(&server.app, &approve, body).await;
    assert_eq!(status, 200, "{approved}");
    let read = format!("/api/projects/{project}/analysis");
    let (_, analysis) = app::call(&server.app, "GET", &read, None).await;
    let items: Vec<_> = analysis["pending"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["item"].clone())
        .collect();
    assert_eq!(items.len(), 2, "{analysis}");
    let (status, results) = app::post(
        &server.app,
        &format!("/api/projects/{project}/approvals"),
        json!({"command_id":"all","items":items}),
    )
    .await;
    assert_eq!(status, 200, "{results}");
    let (_, after) = app::call(&server.app, "GET", &read, None).await;
    assert_eq!(after["pending"], json!([]));
    assert_eq!(after["areas"][4]["state"], "agreed", "{after}");
    app::shut_down_app(server.app).await
}
