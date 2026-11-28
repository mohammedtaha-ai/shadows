//! A plan's lifecycle: one Draft per plan held by the database, a reason
//! from v2 on, and the writer an approval speaks to.

use serde_json::json;
use shadows_core::testing::Anchor;
use shadows_core::testing::Writer;
use shadows_core::{CoreError, DraftStart, DraftStarted, ErrorCode, WorkflowState, WrittenBy};

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/plan.rs"]
mod plan;

use app::{App, ctx, test_app};
use plan::{
    add, approved_v1, draft_on, edit, edit_ctx, in_an_hour, insert_draft_ref, insert_grant,
    planner, writer_ctx,
};

/// One Draft per plan, held by the database. The second start answers
/// the first's Draft.
#[tokio::test]
async fn two_starts_make_one_draft() {
    let app = test_app().await;
    let v1 = approved_v1(&app).await;
    let (a, b) = tokio::join!(
        draft_on(&app, &app.thread, "start-a"),
        draft_on(&app, &app.thread, "start-b"),
    );
    assert_eq!((a.workflow_id.clone(), a.version), (b.workflow_id, 2));
    assert_eq!(
        a.plan_id,
        shadows_core::AppCore::plans_for_tests(app.storage.clone())
            .get_plan_for_test(&v1)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .plan_id
    );
    let drafts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM workflow WHERE plan_id = ? AND state = 'Draft'")
            .bind(a.plan_id.as_str())
            .fetch_one(app.storage.reader())
            .await
            .unwrap();
    assert_eq!(drafts, 1);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// V2 needs its reason, refused INVALID_COMMAND without one; v1 has
/// none, and a Draft answered again keeps the reason it was started with.
#[tokio::test]
async fn a_new_version_needs_its_reason() {
    let app = test_app().await;
    let v1 = approved_v1(&app).await;
    let grant = shadows_core::Grants::issue_project_grant_for_test(
        &app.storage,
        &ctx("g1", "McpGrantIssue"),
        &app.project,
    )
    .await
    .unwrap()
    .grant;
    let plan_id = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .plan_id;
    let plans = app.core.plans();
    let start = |reason: Option<&'static str>| {
        let (grant, plan_id) = (&grant, &plan_id);
        async move {
            let draft_ref = plans.prepare_draft(grant).await.unwrap();
            let args = DraftStart {
                title: None,
                goal: None,
                plan_id: Some(plan_id.clone()),
                reason: reason.map(str::to_string),
                parts: vec![],
                draft_ref: Some(draft_ref),
                outcomes: Vec::new(),
            };
            plans.start_draft(grant, args).await
        }
    };
    for blank in [None, Some("  ")] {
        match start(blank).await.map_err(CoreError::from) {
            Err(CoreError::Refused {
                code: ErrorCode::InvalidCommand,
                message,
            }) => assert!(
                message.starts_with("a new version needs its reason"),
                "{message}"
            ),
            other => panic!("expected INVALID_COMMAND, got {other:?}"),
        }
    }
    let v2 = start(Some("the API changed")).await.unwrap();
    assert_eq!(v2.version, 2);
    let again = start(Some("something else")).await.unwrap();
    assert_eq!(
        again.workflow_id, v2.workflow_id,
        "the Draft, answered again"
    );
    let plans = shadows_core::AppCore::plans_for_tests(app.storage.clone());
    let read = |id| plans.get_plan_for_test(id);
    assert_eq!(
        read(&v2.workflow_id)
            .await
            .unwrap()
            .change_reason
            .as_deref(),
        Some("the API changed")
    );
    assert_eq!(read(&v1).await.unwrap().change_reason, None);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A Planner's first start under one command id and its exact fingerprint.
async fn first_start(app: &App, writer: &Writer) -> DraftStarted {
    let params = json!({
        "project": app.project,
        "plan_id": null,
        "title": "Login",
        "goal": "log in",
        "reason": null,
    });
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .start_draft_for_test(
            &writer_ctx(writer, "first", "DraftStart", params),
            writer,
            &app.project,
            None,
            None,
            Some(("Login", "log in")),
            None,
            None,
            None,
            std::slice::from_ref(app.part.as_ref().unwrap()),
        )
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
}

/// An identical retry of a Planner's first start still answers
/// v1 after approval; it does not start v2.
#[tokio::test]
async fn a_retried_first_start_answers_its_v1() {
    let app = test_app().await;
    let writer = planner(&app, &app.thread).await;
    let v1 = first_start(&app, &writer).await;
    edit(&app, &v1.workflow_id, 0, &[add(1)]).await;
    plan::serve_outcome(&app, &app.project, &v1.plan_id).await;
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .approve_plan_for_test(&ctx("approve", "PlanApprove"), &v1.workflow_id, 1)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(first_start(&app, &writer).await, v1);
    let versions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM workflow WHERE plan_id = ?")
        .bind(v1.plan_id.as_str())
        .fetch_one(app.storage.reader())
        .await
        .unwrap();
    assert_eq!(versions, 1);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A person's approval of an external agent's version has no
/// conversation to speak in.
#[tokio::test]
async fn approving_an_external_version_writes_no_entry() {
    let app = test_app().await;
    let grant = insert_grant(&app, "project", &app.project, None).await;
    let external = Writer::External {
        grant: grant.clone(),
    };
    let r = insert_draft_ref(&app, &grant, &in_an_hour()).await;
    let started = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .start_draft_for_test(
            &writer_ctx(
                &external,
                &Anchor::derived_id(Anchor::DraftRef(&r), ""),
                "DraftStart",
                json!({}),
            ),
            &external,
            &app.project,
            None,
            None,
            Some(("Search", "find things")),
            None,
            None,
            Some(&r),
            std::slice::from_ref(app.part.as_ref().unwrap()),
        )
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    plan::serve_outcome(&app, &app.project, &started.plan_id).await;
    let v1 = started.workflow_id;
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .edit_plan_for_test(
            &edit_ctx(&external, &v1, 0, &[add(1)]),
            &external,
            None,
            &v1,
            0,
            &[add(1)],
        )
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let approved = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .approve_plan_for_test(&ctx("approve-ext", "PlanApprove"), &v1, 1)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(
        (approved.workflow_id.clone(), approved.version),
        (v1.clone(), 1)
    );

    let plan = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(plan.state, WorkflowState::Frozen);
    assert_eq!(plan.written_by, WrittenBy::External { grant_id: grant });
    let threads: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM planning_thread")
        .fetch_one(app.storage.reader())
        .await
        .unwrap();
    assert_eq!(threads, 1, "only the app's own thread");
    let approvals: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM thread_entry WHERE kind = 'PlanApproved'")
            .fetch_one(app.storage.reader())
            .await
            .unwrap();
    assert_eq!(approvals, 0);
    let frozen: Vec<Option<String>> = sqlx::query_scalar(
        "SELECT thread_id FROM durable_event WHERE kind = 'WorkflowFrozen' AND project_id = ?",
    )
    .bind(app.project.as_str())
    .fetch_all(app.storage.reader())
    .await
    .unwrap();
    assert_eq!(frozen, vec![None]);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
