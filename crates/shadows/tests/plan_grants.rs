//! What a writer's grant permits a plan write: checked
//! inside the write's transaction, scoped to a thread or a project, and the
//! command ids an external agent starts plans with.

use serde_json::json;
use shadows_core::testing::ProjectDirectory;
use shadows_core::testing::Writer;
use shadows_core::{DraftStarted, GrantId, ProjectId, WrittenBy};

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/plan.rs"]
mod plan;

#[path = "fixtures/listening.rs"]
mod listening;

use app::{App, ctx, test_app};
use listening::{listening_app, ok, project_client, refused};
use plan::{
    add, approved_v1, draft, edit_ctx, events, insert_grant, revision, revoke_grant, writer_ctx,
};

/// An external agent's start under `command`: from scratch in `project`
/// when `plan` is `None`, else the plan's next version with a reason.
async fn external_start(
    app: &App,
    external: &Writer,
    project: &ProjectId,
    plan: Option<&shadows_core::PlanId>,
    command: &str,
) -> Result<DraftStarted, shadows_core::CoreError> {
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .start_draft_for_test(
            &writer_ctx(external, command, "DraftStart", json!({})),
            external,
            project,
            plan,
            None,
            Some(("Search", "find things")),
            Some("the search changed"),
            None,
            &[],
        )
        .await
        .map_err(shadows_core::CoreError::from)
}

async fn other_project(app: &App) -> ProjectId {
    shadows_core::testing::create_project(
        &app.storage,
        &ctx("p2", "project.create"),
        "other",
        "Other",
        &ProjectDirectory::resolve(&std::env::temp_dir()).unwrap(),
        &shadows_agent::policy::default_modes(),
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn an_external_start_stays_in_its_grants_project() {
    let app = test_app().await;
    let grant = insert_grant(&app, "project", &app.project, None).await;
    let external = Writer::External {
        grant: grant.clone(),
    };

    // From scratch: a new plan and its v1.
    let scratch = external_start(&app, &external, &app.project, None, "c-scratch")
        .await
        .unwrap();

    // From a frozen plan: its next version.
    let v1 = approved_v1(&app).await;
    let plan = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .plan_id;
    let v2 = external_start(&app, &external, &app.project, Some(&plan), "c-next")
        .await
        .unwrap();
    assert_eq!(v2.version, 2);

    // Another project is outside the grant's.
    let foreign = other_project(&app).await;
    let outside = external_start(&app, &external, &foreign, None, "c-foreign").await;
    assert!(
        matches!(
            outside,
            Err(shadows_core::CoreError::Refused {
                code: shadows_core::ErrorCode::GrantScope,
                ..
            })
        ),
        "{outside:?}"
    );

    let plans = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .list_plans_for_test(&app.project, true)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(plans.len(), 2, "the refused start created no plan");
    let threads =
        shadows_core::Threads::list_threads_for_project_for_test(&app.storage, &app.project)
            .await
            .unwrap();
    assert_eq!(
        threads.len(),
        1,
        "an external start creates no thread (§16.3)"
    );

    // Replaying the first start still answers it.
    let replayed = external_start(&app, &external, &app.project, None, "c-scratch")
        .await
        .unwrap();
    assert_eq!(replayed, scratch);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_edit_by_a_revoked_grant_writes_nothing() {
    let app = test_app().await;
    let v1 = draft(&app).await.workflow_id;
    let grant = insert_grant(&app, "project", &app.project, None).await;
    revoke_grant(&app, &grant).await;
    let external = Writer::External { grant };
    let refused = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .edit_plan_for_test(
            &edit_ctx(&external, &v1, 0, &[add(1)]),
            &external,
            None,
            &v1,
            0,
            &[add(1)],
        )
        .await
        .map_err(shadows_core::CoreError::from);
    assert!(
        matches!(
            refused,
            Err(shadows_core::CoreError::Refused {
                code: shadows_core::ErrorCode::GrantInvalid,
                ..
            })
        ),
        "{refused:?}"
    );
    assert_eq!(revision(&app, &v1).await, 0);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// Storage holds a Planner to its own project; which of the project's
/// plans it reaches is `Plans`' scope check, not this one.
#[tokio::test]
async fn a_planner_grant_writes_only_in_its_own_project() {
    let app = test_app().await;
    let v1 = draft(&app).await.workflow_id;
    let foreign = other_project(&app).await;
    let other = shadows_core::Threads::create_planning_thread_for_test(
        &app.storage,
        &ctx("t2", "thread.create"),
        &foreign,
        "O",
        "claude-code",
        None,
    )
    .await
    .unwrap()
    .id;
    let grant = insert_grant(&app, "thread", &foreign, Some(&other)).await;
    let planner = Writer::Planner {
        thread: other,
        grant,
    };
    let refused = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .edit_plan_for_test(
            &edit_ctx(&planner, &v1, 0, &[add(1)]),
            &planner,
            None,
            &v1,
            0,
            &[add(1)],
        )
        .await
        .map_err(shadows_core::CoreError::from);
    assert!(
        matches!(
            refused,
            Err(shadows_core::CoreError::Refused {
                code: shadows_core::ErrorCode::GrantScope,
                ..
            })
        ),
        "{refused:?}"
    );

    let own = insert_grant(&app, "thread", &app.project, Some(&app.thread)).await;
    let planner = Writer::Planner {
        thread: app.thread.clone(),
        grant: own,
    };
    let done = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .edit_plan_for_test(
            &edit_ctx(&planner, &v1, 0, &[add(1)]),
            &planner,
            None,
            &v1,
            0,
            &[add(1)],
        )
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(done.revision, 1);
    let edited = events(&app, &app.thread).await;
    let last = edited.iter().rfind(|e| e.0 == "WorkflowEdited").unwrap();
    assert_eq!(
        (last.1.as_str(), last.2.as_str()),
        ("Thread", app.thread.as_str())
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// `(kind, actor_kind, actor_id, thread_id)` of every event of `project`.
async fn project_events(
    app: &App,
    project: &ProjectId,
) -> Vec<(String, String, String, Option<String>)> {
    sqlx::query_as(
        "SELECT kind, actor_kind, actor_id, thread_id FROM durable_event
          WHERE project_id = ? ORDER BY seq",
    )
    .bind(project.as_str())
    .fetch_all(app.storage.reader())
    .await
    .unwrap()
}

/// An external agent's plan from scratch has no conversation; its
/// version is written by the grant, which is also the event's actor.
#[tokio::test]
async fn an_external_start_from_scratch_creates_a_plan_and_no_thread() {
    let app = test_app().await;
    let grant = insert_grant(&app, "project", &app.project, None).await;
    let external = Writer::External {
        grant: grant.clone(),
    };
    let started = external_start(&app, &external, &app.project, None, "c-from-scratch")
        .await
        .unwrap();
    assert_eq!(started.version, 1);

    let threads =
        shadows_core::Threads::list_threads_for_project_for_test(&app.storage, &app.project)
            .await
            .unwrap();
    assert_eq!(threads.len(), 1, "only the app's own thread");
    let plan = shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .get_plan_for_test(&started.workflow_id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(
        (plan.title.as_str(), plan.goal.as_str()),
        ("Search", "find things")
    );
    assert_eq!(plan.plan_id, started.plan_id);
    assert_eq!(
        plan.written_by,
        WrittenBy::External {
            grant_id: grant.clone()
        }
    );
    assert_eq!(plan.change_reason, None, "v1 has no reason");

    let all = project_events(&app, &app.project).await;
    let e = all.iter().find(|e| e.0 == "WorkflowDraftStarted").unwrap();
    assert_eq!(
        (e.1.as_str(), e.2.as_str(), e.3.as_deref()),
        ("Grant", grant.as_str(), None)
    );

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_external_start_returns_an_existing_draft() {
    let app = test_app().await;
    let first = draft(&app).await;
    let grant: GrantId = insert_grant(&app, "project", &app.project, None).await;
    let external = Writer::External { grant };
    let repeated = external_start(
        &app,
        &external,
        &app.project,
        Some(&first.plan_id),
        "existing-draft",
    )
    .await;
    assert_eq!(repeated.unwrap(), first);

    app.core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

async fn plan_of_version(app: &App, version: &shadows_core::WorkflowId) -> shadows_core::PlanId {
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .get_plan_for_test(version)
        .await
        .unwrap()
        .plan_id
}

async fn version_count(app: &App, plan: &shadows_core::PlanId) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM workflow WHERE plan_id = ?")
        .bind(plan.as_str())
        .fetch_one(app.storage.reader())
        .await
        .unwrap()
}

#[tokio::test]
async fn an_external_agent_starts_a_next_version() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let tools = external.list_all_tools().await.unwrap();
    assert!(tools.iter().all(|tool| tool.name != "draft_prepare"));

    let unnamed = refused(
        &external,
        "draft_start",
        json!({ "title": "A", "goal": "B" }),
    )
    .await;
    assert!(unnamed.starts_with("GRANT_SCOPE: "), "{unnamed}");
    assert!(unnamed.contains("command_id"), "{unnamed}");

    let scratch = json!({ "command_id": "start-search", "title": "Search", "goal": "find" });
    let first = ok(&external, "draft_start", scratch.clone()).await;
    assert_eq!(ok(&external, "draft_start", scratch).await, first);

    let v1 = approved_v1(&l.app).await;
    let plan = plan_of_version(&l.app, &v1).await;
    let next = json!({ "command_id": "next-search", "plan_id": plan, "reason": "the API changed" });
    let v2 = ok(&external, "draft_start", next.clone()).await;
    assert_eq!(v2["version"], 2);
    assert_eq!(v2["plan_id"], json!(plan));
    assert_eq!(ok(&external, "draft_start", next).await, v2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_command_id_names_one_plan() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let a = plan_of_version(&l.app, &approved_v1(&l.app).await).await;
    let b = ok(
        &external,
        "draft_start",
        json!({ "command_id": "plan-b", "title": "B", "goal": "b" }),
    )
    .await;
    let b: shadows_core::PlanId = serde_json::from_value(b["plan_id"].clone()).unwrap();
    let start = |plan: &shadows_core::PlanId| {
        let reason = "the API changed";
        json!({ "command_id": "one-start", "plan_id": plan, "reason": reason })
    };
    let started = ok(&external, "draft_start", start(&a)).await;
    assert_eq!(started["version"], 2);

    let before = version_count(&l.app, &b).await;
    let text = refused(&external, "draft_start", start(&b)).await;
    assert!(text.starts_with("COMMAND_CONFLICT: "), "{text}");
    assert_eq!(version_count(&l.app, &b).await, before);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_start_replays_after_its_plan_is_archived() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let start = json!({ "command_id": "archived-start", "title": "Old", "goal": "g" });
    let first = ok(&external, "draft_start", start.clone()).await;
    let plan: shadows_core::PlanId = serde_json::from_value(first["plan_id"].clone()).unwrap();
    shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .archive_plan_for_test(&ctx("archive-old", "PlanArchive"), &plan)
        .await
        .unwrap();

    assert_eq!(ok(&external, "draft_start", start).await, first);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
