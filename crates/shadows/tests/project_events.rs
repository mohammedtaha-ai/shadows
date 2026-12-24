//! A project's plan notifications through the real HTTP stream.

use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use serde_json::json;
use tokio_stream::StreamExt;
use tower::ServiceExt;

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/plan.rs"]
mod plan;
#[path = "fixtures/stream.rs"]
mod stream;

use stream::next_frame;

#[tokio::test]
async fn a_new_foreign_dependency_invalidates_the_targets_project_once() {
    use shadows_core::{Link, LinkKind, PlanOp, TaskParent};
    let app = app::test_app().await;
    let target = plan::draft(&app).await;
    plan::edit(&app, &target.workflow_id, 0, &[plan::add(3)]).await;
    let (foreign, thread) = app::other_project(&app).await;
    let source = plan::draft_on(&app, &thread, "foreign-draft").await;
    app.core
        .plans()
        .link_projects("foreign-link".into(), &foreign, &app.project)
        .await
        .unwrap();
    let cursor: i64 = sqlx::query_scalar("SELECT MAX(seq) FROM durable_event")
        .fetch_one(app.storage.reader())
        .await
        .unwrap();
    let response = app
        .router
        .clone()
        .oneshot(
            Request::get(format!(
                "/api/projects/{}/events?after={cursor}",
                app.project,
            ))
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    let mut body = response.into_body().into_data_stream();
    let mut pending = String::new();
    assert_eq!(next_frame(&mut body, &mut pending).await.0, "caught-up");
    let ops = [
        plan::add(4),
        PlanOp::LinkPut {
            link: Link {
                task: 4,
                after: TaskParent::Plan {
                    plan_id: target.plan_id.clone(),
                    task: 3,
                },
                kind: LinkKind::Needs,
                label: "API".into(),
                waiting_items: vec![],
            },
        },
    ];
    plan::edit(&app, &source.workflow_id, 0, &ops).await;
    let (_, event) = next_frame(&mut body, &mut pending).await;
    assert_eq!(event["kind"], "PlanDependenciesChanged");
    assert_eq!(event["payload"]["plan_id"], json!(source.plan_id));
    plan::edit(&app, &source.workflow_id, 0, &ops).await;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM durable_event WHERE project_id=? AND kind='PlanDependenciesChanged'",
    )
    .bind(app.project.as_str())
    .fetch_one(app.storage.reader())
    .await
    .unwrap();
    assert_eq!(
        count, 1,
        "replay must not publish a duplicate dependency notification"
    );
    app.core
        .plans()
        .unlink_projects("unlink".into(), &foreign, &app.project)
        .await
        .unwrap();
    let (_, unlinked) = next_frame(&mut body, &mut pending).await;
    assert_eq!(unlinked["kind"], "PlanDependenciesChanged");
    app.core
        .plans()
        .link_projects("restore-link".into(), &foreign, &app.project)
        .await
        .unwrap();
    assert_eq!(
        next_frame(&mut body, &mut pending).await.1["kind"],
        "PlanDependenciesChanged"
    );
    app.core
        .turns()
        .remove_thread("remove-foreign-thread".into(), &thread)
        .await
        .unwrap();
    app.core
        .project_lifecycle()
        .remove("remove-foreign-project".into(), &foreign)
        .await
        .unwrap();
    let (_, removed) = next_frame(&mut body, &mut pending).await;
    assert_eq!(removed["kind"], "PlanDependenciesChanged");

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn design_stream_replays_resumes_and_keeps_projects_separate() {
    let app = app::test_app().await;
    shadows_core::AppCore::design_for_tests(app.storage.clone())
        .seed_map_for_tests(&app.project)
        .await
        .unwrap();
    let (foreign, _) = app::other_project(&app).await;
    let edits = format!("/api/projects/{}/design/edits", app.project);
    let path = format!("/api/projects/{}/events", app.project);
    let vision = json!({"kind":"VisionItemAdd","field":"purpose","text":"رؤية"});
    let first = json!({"command_id":"vision","expected_revision":0,"ops":[vision]});
    assert_eq!(
        app::call(&app, "POST", &edits, Some(first.clone())).await.0,
        200
    );
    // Immutable command replay creates no second notification.
    assert_eq!(app::call(&app, "POST", &edits, Some(first)).await.0, 200);
    let response = app
        .router
        .clone()
        .oneshot(Request::get(&path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let mut body = response.into_body().into_data_stream();
    let mut pending = String::new();
    let (frame, replay) = next_frame(&mut body, &mut pending).await;
    assert_eq!(frame, "durable");
    assert_eq!(replay["kind"], "ProjectDesignChanged");
    assert_eq!(replay["payload"]["vision_changed"], true);
    assert_eq!(next_frame(&mut body, &mut pending).await.0, "caught-up");
    let part = uuid::Uuid::new_v4().to_string();
    let outcome = uuid::Uuid::new_v4().to_string();
    let mixed = json!({"command_id":"mixed","expected_revision":1,"ops":[
        {"kind":"PartCreate","id":part,"parent":null,"before":null,"content":
            {"title":"قسم","responsibility":"","design":"","kind":null,"folder":"qism"}},
        {"kind":"OutcomeCreate","id":outcome,"parent":null,"before":null,"content":
            {"title":"نتيجة","intended_result":"","acceptance":[]}},
        {"kind":"OutcomePartPut","outcome":outcome,"part":part}
    ]});
    let foreign_edit = json!({"command_id":"foreign","expected_revision":0,"ops":[vision]});
    assert_eq!(
        app::call(
            &app,
            "POST",
            &format!("/api/projects/{foreign}/design/edits"),
            Some(foreign_edit)
        )
        .await
        .0,
        200
    );
    assert_eq!(app::call(&app, "POST", &edits, Some(mixed)).await.0, 200);
    let (_, live) = next_frame(&mut body, &mut pending).await;
    assert_eq!(live["payload"]["project_id"], json!(app.project));
    assert_eq!(live["payload"]["changed_parts"], json!([part]));
    assert_eq!(live["payload"]["changed_outcomes"], json!([outcome]));
    drop(body);
    let response = app
        .router
        .clone()
        .oneshot(
            Request::get(format!("{path}?after={}", replay["seq"]))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mut resumed = response.into_body().into_data_stream();
    let mut pending = String::new();
    assert_eq!(next_frame(&mut resumed, &mut pending).await.1, live);
    assert_eq!(next_frame(&mut resumed, &mut pending).await.0, "caught-up");
    assert!(
        tokio::time::timeout(Duration::from_millis(150), resumed.next())
            .await
            .is_err()
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_project_stream_sends_another_conversations_plan_edit() {
    let app = app::test_app().await;
    let (other_project, other_thread) = app::other_project(&app).await;
    let path = format!("/api/projects/{}/events", app.project);
    let response = app
        .router
        .clone()
        .oneshot(Request::get(&path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let mut body = response.into_body().into_data_stream();
    let mut pending = String::new();
    assert_eq!(next_frame(&mut body, &mut pending).await.0, "caught-up");

    // The stream belongs to the project, independently of the conversation.
    let draft = plan::draft(&app).await;
    let (event, started) = next_frame(&mut body, &mut pending).await;
    assert_eq!(event, "durable");
    assert_eq!(started["kind"], "WorkflowDraftStarted");
    assert_eq!(
        started["payload"],
        json!({"plan_id": draft.plan_id, "workflow_id": draft.workflow_id})
    );

    let foreign = plan::draft_on(&app, &other_thread, "foreign-draft").await;
    plan::edit(&app, &foreign.workflow_id, 0, &[plan::add(1)]).await;
    let writer = plan::planner(&app, &app.thread).await;
    let ops = [plan::add(1)];
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .edit_plan_for_test(
            &plan::edit_ctx(&writer, &draft.workflow_id, 0, &ops),
            &writer,
            None,
            &draft.workflow_id,
            0,
            &ops,
        )
        .await
        .unwrap();
    let (_, edited) = next_frame(&mut body, &mut pending).await;
    assert_eq!(edited["kind"], "WorkflowEdited");
    assert_eq!(edited["payload"], started["payload"]);
    let seq = edited["seq"].as_i64().unwrap();
    assert!(seq > started["seq"].as_i64().unwrap());

    // A marker proves the first edit arrived once and no foreign event leaked.
    plan::edit(&app, &draft.workflow_id, 1, &[plan::add(2)]).await;
    let (_, marker) = next_frame(&mut body, &mut pending).await;
    assert_eq!(marker["kind"], "WorkflowEdited");
    assert_eq!(marker["payload"], started["payload"]);
    assert!(marker["seq"].as_i64().unwrap() > seq);

    let resumed = app
        .router
        .clone()
        .oneshot(
            Request::get(format!("{path}?after={seq}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mut resumed = resumed.into_body().into_data_stream();
    let mut replay = String::new();
    assert_eq!(
        next_frame(&mut resumed, &mut replay).await.1["seq"],
        marker["seq"]
    );
    assert_eq!(next_frame(&mut resumed, &mut replay).await.0, "caught-up");

    app.core
        .plans()
        .approve("freeze".into(), &draft.workflow_id, 2)
        .await
        .unwrap();
    assert_eq!(
        next_frame(&mut body, &mut pending).await.1["kind"],
        "WorkflowFrozen"
    );
    app.core
        .plans()
        .archive("archive".into(), &draft.plan_id)
        .await
        .unwrap();
    let (_, archived) = next_frame(&mut body, &mut pending).await;
    assert_eq!(archived["kind"], "PlanArchived");
    assert_eq!(archived["payload"], started["payload"]);
    app.core
        .plans()
        .unarchive("unarchive".into(), &draft.plan_id)
        .await
        .unwrap();
    assert_eq!(
        next_frame(&mut body, &mut pending).await.1["kind"],
        "PlanUnarchived"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(150), body.next())
            .await
            .is_err()
    );

    let unknown = shadows_core::ProjectId::from_literal(uuid::Uuid::new_v4().to_string());
    assert_eq!(
        app::call(
            &app,
            "GET",
            &format!("/api/projects/{unknown}/events"),
            None
        )
        .await
        .0,
        404
    );
    app.core
        .turns()
        .remove_thread("remove-other".into(), &other_thread)
        .await
        .unwrap();
    app.core
        .project_lifecycle()
        .remove("remove-project".into(), &other_project)
        .await
        .unwrap();
    assert_eq!(
        app::call(
            &app,
            "GET",
            &format!("/api/projects/{other_project}/events"),
            None
        )
        .await
        .0,
        404
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn element_and_record_changes_reach_the_project_stream() {
    let app = app::test_app().await;
    let v1 = plan::approved_v1(&app).await;
    let seed = app
        .core
        .design()
        .seed_elements_for_tests(&app.project)
        .await
        .unwrap();
    let turn = app::start_settled(&app, "hang").await;
    let (grant, _) = shadows_core::Grants::issue_thread_grant_for_test(&app.storage, &app.thread)
        .await
        .unwrap();
    let cursor: i64 = sqlx::query_scalar("SELECT MAX(seq) FROM durable_event")
        .fetch_one(app.storage.reader())
        .await
        .unwrap();
    let path = format!("/api/projects/{}/events?after={cursor}", app.project);
    let response = app
        .router
        .clone()
        .oneshot(Request::get(&path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let mut body = response.into_body().into_data_stream();
    let mut pending = String::new();
    assert_eq!(next_frame(&mut body, &mut pending).await.0, "caught-up");

    let table = shadows_core::ElementInput {
        id: None,
        expected_revision: None,
        part_id: Some(seed.database.clone()),
        outcomes: vec![seed.outcome.clone()],
        content: shadows_core::ElementContent::Table(shadows_core::TableContent {
            name: "users".into(),
            purpose: "Store users".into(),
            columns: vec![shadows_core::TableColumn {
                name: "id".into(),
                type_name: "TEXT".into(),
                meaning: String::new(),
                primary_key: true,
                references: None,
            }],
            relations: vec![],
        }),
    };
    app.core
        .design()
        .put_element_for(&grant, "users".into(), table)
        .await
        .unwrap();
    let (_, element) = next_frame(&mut body, &mut pending).await;
    assert_eq!(element["kind"], "DesignElementChanged");
    assert_eq!(
        element["payload"],
        json!({"project_id": app.project, "element_id": "E1", "revision": 1})
    );

    app.core
        .runs()
        .mark_done("done-1".into(), &v1, 1, 1, true, None)
        .await
        .unwrap();
    let (_, progress) = next_frame(&mut body, &mut pending).await;
    assert_eq!(progress["kind"], "TaskProgressChanged");
    let (_, record) = next_frame(&mut body, &mut pending).await;
    assert_eq!(record["kind"], "CodeRecordChanged");
    assert_eq!(
        record["payload"],
        json!({"project_id": app.project, "workflow_id": v1, "version": 1, "task": 1})
    );
    let seqs: Vec<i64> = [&element, &progress, &record]
        .iter()
        .map(|e| e["seq"].as_i64().unwrap())
        .collect();
    assert!(
        seqs[0] > cursor && seqs[0] < seqs[1] && seqs[1] < seqs[2],
        "{seqs:?}"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(150), body.next())
            .await
            .is_err()
    );

    app.core.turns().stop(&turn).await.unwrap();
    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
