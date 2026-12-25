//! The project's state over HTTP: the route answers ProjectState's method.

use crate::app;
use crate::plan;

#[tokio::test]
async fn the_state_route_answers_the_method() {
    let app = app::test_app().await;
    plan::approved_v1(&app).await;
    let part = shadows_core::AppCore::design_for_tests(app.storage.clone())
        .seed_roadmap_for_tests(&app.project)
        .await
        .unwrap();
    let path = format!("/api/projects/{}/state", app.project);
    let state = app.core.project_state();
    let (status, whole) = app::call(&app, "GET", &path, None).await;
    assert_eq!(status, 200, "{whole}");
    let expected = state.state(&app.project, None).await.unwrap();
    assert_eq!(whole, serde_json::to_value(&expected).unwrap());
    assert!(whole.get("part").is_none());
    let (status, detail) = app::call(&app, "GET", &format!("{path}?part_id={part}"), None).await;
    assert_eq!(status, 200, "{detail}");
    let expected = state.state(&app.project, Some(&part)).await.unwrap();
    assert_eq!(detail, serde_json::to_value(&expected).unwrap());
    // The tied plan is listed; none of its tasks reaches the seeded folder.
    assert_eq!(detail["part"]["plans"][0]["tasks"], serde_json::json!([]));
    let outcome = shadows_core::AppCore::design_for_tests(app.storage.clone())
        .seed_delivery_outcome_for_tests(&app.project)
        .await
        .unwrap();
    let (status, served) =
        app::call(&app, "GET", &format!("{path}?outcome_id={outcome}"), None).await;
    assert_eq!(status, 200, "{served}");
    let expected = state
        .state_for(&app.project, None, Some(&outcome))
        .await
        .unwrap();
    assert_eq!(served, serde_json::to_value(&expected).unwrap());
    assert_eq!(served["outcome"]["plans"][0]["tasks"][0]["number"], 1);
    assert_eq!(served["task_totals"]["total"], 2);
    let both = format!("{path}?part_id={part}&outcome_id={outcome}");
    let (status, refusal) = app::call(&app, "GET", &both, None).await;
    assert_eq!(status, 422, "{refusal}");
    assert_eq!(refusal["code"], "INVALID_COMMAND");
    let unknown = uuid::Uuid::new_v4();
    let (status, _) = app::call(&app, "GET", &format!("/api/projects/{unknown}/state"), None).await;
    assert_eq!(status, 404);
    app::shut_down_app(app).await;
}

/// A list of projects that cannot be read is an error answer, never an empty standing.
#[tokio::test]
async fn the_standing_route_answers_every_project_or_an_error() {
    let app = app::test_app().await;
    let (status, standing) = app::call(&app, "GET", "/api/standing", None).await;
    assert_eq!(status, 200, "{standing}");
    assert_eq!(standing["projects"][0]["project_id"], app.project.as_str());
    assert_eq!(standing["unread"], serde_json::json!([]));
    sqlx::query("ALTER TABLE project RENAME TO lost")
        .execute(app.storage.reader())
        .await
        .unwrap();
    let (status, refusal) = app::call(&app, "GET", "/api/standing", None).await;
    assert_eq!(status, 500, "{refusal}");
}

/// The one read the galaxy is drawn from: what orbits what, how far it is, and no link to
/// a node that is not there.
#[tokio::test]
async fn the_galaxy_route_draws_the_whole_project() {
    let app = app::test_app().await;
    let workflow = plan::approved_v1(&app).await;
    let part = shadows_core::AppCore::design_for_tests(app.storage.clone())
        .seed_roadmap_for_tests(&app.project)
        .await
        .unwrap();
    let path = format!("/api/projects/{}/galaxy", app.project);
    let (status, galaxy) = app::call(&app, "GET", &path, None).await;
    assert_eq!(status, 200, "{galaxy}");
    let nodes = galaxy["nodes"].as_array().unwrap();
    let of = |kind: &str| nodes.iter().find(|n| n["kind"] == kind).unwrap();
    assert_eq!(of("part")["id"], format!("part:{part}"));
    let plan = of("plan");
    assert_eq!(plan["parent"], format!("part:{part}"));
    assert_eq!(plan["progress"], serde_json::json!({"done": 0, "total": 2}));
    assert_eq!(plan["ref"]["workflow_id"], workflow.as_str());
    let task = of("task");
    assert_eq!(task["parent"], plan["id"]);
    assert_eq!(task["ref"]["task"], 1);
    for link in galaxy["links"].as_array().unwrap() {
        for end in ["from", "to"] {
            assert!(nodes.iter().any(|n| n["id"] == link[end]), "{link}");
        }
    }
    assert_eq!(galaxy["truncated"], false);
    app::shut_down_app(app).await;
}

/// `since` is the route's own reading: a project and a number, more with commas between them.
#[tokio::test]
async fn the_recent_route_answers_the_changes_of_the_projects_it_is_asked_for() {
    let app = app::test_app().await;
    let (status, recent) = app::call(&app, "GET", "/api/recent", None).await;
    assert_eq!(status, 200, "{recent}");
    assert_eq!(recent["projects"][0]["changes"], serde_json::Value::Null);
    let asked = format!("/api/recent?since=gone@4,{}@0", app.project);
    let (status, recent) = app::call(&app, "GET", &asked, None).await;
    assert_eq!(status, 200, "{recent}");
    assert_eq!(recent["projects"][0]["changes"]["more"], 0);
    for wrong in ["", "gone", "gone@", "gone@-1", "gone@4,"] {
        let asked = format!("/api/recent?since={wrong}");
        let (status, refusal) = app::call(&app, "GET", &asked, None).await;
        assert_eq!(status, 400, "{wrong}: {refusal}");
        assert_eq!(refusal["code"], "INVALID_COMMAND");
    }
    app::shut_down_app(app).await;
}
