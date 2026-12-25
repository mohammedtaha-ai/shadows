//! Standards delivered to Planner sessions.
use super::*;

const STANDARDS: &str = "[Shadows] The project's standards changed";

async fn save_additions(app: &App, command: &str, part: &str) {
    let path = format!("/api/projects/{}/standards/additions", app.project);
    let body = json!({ "command_id": command, "content": {
        "rules": [], "parts": [{ "name": part, "owns": "Payments." }]
    }});
    let (status, saved) = call(app, "PUT", &path, Some(body)).await;
    assert_eq!(status, 200, "{saved}");
}

#[tokio::test]
async fn every_turn_ends_with_the_stage_line() {
    let l = listening_app().await;
    let first = report(&l.app).await;
    let sent = blocks(&first);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent[1].contains("Seeded part"));
    assert!(sent[2].starts_with(STAGE_IDEA), "{}", sent[2]);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_session_opens_with_the_effective_standards() {
    let l = listening_app().await;
    save_additions(&l.app, "s1", "billing").await;
    let first = report(&l.app).await;
    let append = first["append"].as_str().expect("append");
    let version = shadows_core::Standards::base().version;
    let header = format!("(structure Full v{version}; project additions v1)");
    assert!(append.contains(&header), "{append}");
    assert!(append.contains("- backend (required):"));
    assert!(append.contains("- billing (project):"));
    assert!(append.contains("S1 ["));

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn changed_standards_reach_the_next_turn_once() {
    let l = listening_app().await;
    reply(&l.app, "hi").await;
    save_additions(&l.app, "s1", "billing").await;
    let next = report(&l.app).await;
    let sent = blocks(&next);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent[1].starts_with(STANDARDS) && sent[1].contains("billing"));
    assert!(sent[2].starts_with(STAGE_IDEA));
    assert_eq!(blocks(&report(&l.app).await).len(), 2, "sent once");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn the_planner_works_by_the_structure_the_project_uses() {
    let l = listening_app().await;
    l.app.core.standards().start().await.unwrap();
    let choose = async |structure: &str| {
        let path = format!("/api/projects/{}/structure", l.app.project);
        let body = json!({ "command_id": structure, "structure_id": structure, "number": 1 });
        let (status, now) = call(&l.app, "PUT", &path, Some(body)).await;
        assert_eq!(status, 200, "{now}");
    };
    choose("react").await;
    let first = report(&l.app).await;
    let append = first["append"].as_str().expect("append");
    assert!(append.contains("(structure React v1;"), "{append}");
    assert!(!append.contains("- backend ("));
    assert_eq!(blocks(&first).len(), 3, "told once: {first}");

    choose("small").await;
    let next = report(&l.app).await;
    let sent = blocks(&next);
    assert!(sent[1].starts_with(STANDARDS) && sent[1].contains("(structure Small v1;"));
    assert_eq!(blocks(&report(&l.app).await).len(), 2, "sent once");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_exception_reaches_the_planner_once_and_so_does_its_end() {
    let l = listening_app().await;
    let path = format!("/api/projects/{}/structure/exceptions", l.app.project);
    let grant = |command: &str, to_layer: &str| {
        Some(
            json!({ "command_id": command, "path": "legacy", "to_layer": to_layer,
            "reason": "Rewritten in spring.", "ends": { "on": "2099-03-31" } }),
        )
    };
    let (status, _) = call(&l.app, "POST", &path, grant("bad", "schema")).await;
    assert_eq!(status, 422);
    let (status, now) = call(&l.app, "POST", &path, grant("e1", "database.schema")).await;
    assert_eq!(status, 200, "{now}");
    let given = &now["exceptions"][0];
    assert_eq!(given["ends"], json!({ "on": "2099-03-31" }));
    assert_eq!(given["state"], "granted");
    let first = report(&l.app).await;
    let append = first["append"].as_str().expect("append");
    assert!(append.contains("Rewritten in spring."), "{append}");
    assert_eq!(blocks(&first).len(), 3, "told once: {first}");

    sqlx::query("UPDATE structure_exception SET last_day = '2020-03-31'")
        .execute(l.app.storage.reader())
        .await
        .unwrap();
    let next = report(&l.app).await;
    let sent = blocks(&next);
    assert!(sent[1].starts_with(STANDARDS), "{sent:?}");
    assert!(!sent[1].contains("Rewritten in spring."));
    assert_eq!(blocks(&report(&l.app).await).len(), 2, "sent once");

    let one = format!("{path}/{}?command_id=w1", given["id"].as_str().unwrap());
    let (status, now) = call(&l.app, "DELETE", &one, None).await;
    assert_eq!((status, &now["exceptions"]), (200, &json!([])));

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn additions_saved_after_session_open_reach_its_first_turn() {
    let l = listening_app().await;
    let path = format!("/api/threads/{}/session", l.app.thread);
    assert_eq!(post(&l.app, &path, json!({})).await.0, 200);
    save_additions(&l.app, "s1", "billing").await;
    let first = report(&l.app).await;
    let sent = blocks(&first);
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert!(sent[1].starts_with(STANDARDS) && sent[1].contains("billing"));
    assert_eq!(blocks(&report(&l.app).await).len(), 2, "sent once");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_thread_from_before_the_standards_gets_them_once() {
    let l = listening_app().await;
    reply(&l.app, "hi").await;
    sqlx::query("UPDATE agent_invocation SET standards_version = NULL")
        .execute(l.app.storage.reader())
        .await
        .unwrap();
    assert_eq!(blocks(&report(&l.app).await).len(), 3, "standards once");
    assert_eq!(blocks(&report(&l.app).await).len(), 2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_pending_turn_delivers_the_standards_version_it_recorded() {
    use shadows_core::testing::turn::{new_turn, turn_command};
    use shadows_core::testing::{PlannerTurn, PlannerTurnRequest};
    let l = listening_app().await;
    let app = &l.app;
    let opened = app.sessions.open(&app.thread).await.unwrap();
    let leased = app
        .sessions
        .lease_events(&app.thread, &opened)
        .await
        .unwrap();
    save_additions(app, "s1", "billing").await;
    let first = app
        .core
        .standards()
        .current(&app.project)
        .await
        .unwrap()
        .unwrap();
    let settings = app::settings();
    let command = turn_command("pinned", &app.thread, "report", &settings);
    let mut turn = new_turn(&app.thread, &app.runtime, "report", &settings);
    let mut told = turn.standards.clone();
    told.additions = Some(first.id.clone());
    turn.standards = &told;
    let started = shadows_core::Turns::start_turn_for_test(&app.storage, &command, turn)
        .await
        .unwrap();
    save_additions(app, "s2", "shipping").await;
    PlannerTurn::start(
        app.runtime.clone(),
        app.runtime.storage_for_test(),
        app.handles.clone(),
        app.sessions.clone(),
        opened,
        PlannerTurnRequest {
            planning: Ok(None),
            root: None,
            images: Vec::new(),
            thread_id: app.thread.clone(),
            harness: "claude-code".into(),
            operation_id: started.operation_id.clone(),
            prompt: "report".into(),
            settings,
            focus: None,
            continue_plan: None,
            client_tab: None,
            events: leased,
            on_completed: None,
            hold: None,
            own: None,
        },
        app.bus.clone(),
    )
    .await
    .unwrap();
    assert_eq!(
        wait_terminal(app, &started.operation_id).await.status_kind,
        "Completed"
    );
    let delivered: Value = serde_json::from_str(&last_agent_entry(app).await.body).unwrap();
    let sent = blocks(&delivered);
    assert!(sent[1].contains("billing"), "{sent:?}");
    assert!(!sent[1].contains("shipping"), "{sent:?}");
    let next = report(app).await;
    assert!(blocks(&next)[1].starts_with(STANDARDS));
    assert!(blocks(&next)[1].contains("shipping"));
    assert_eq!(blocks(&report(app).await).len(), 2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
