//! What each tool on `/mcp` does with plans: the reach of
//! a thread grant and a project grant, revision conflicts, replays, draft
//! command ids, and text that survives the trip unchanged. The transport itself is
//! `mcp_server.rs`.

use serde_json::json;
use shadows_agent::policy;
use shadows_core::ThreadId;
use shadows_core::WorkflowId;
use shadows_core::testing::CommandContext;

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/plan.rs"]
mod plan;

use app::{App, ctx, other_project, start_settled};
use listening::{call, listening_app, ok, project_client, refused, thread_client};
use plan::{add, approved_v1, draft, draft_on, events_of, task};

#[tokio::test]
async fn structure_writing_is_not_an_mcp_tool() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let (_, external) = project_client(&l).await;
    for tools in [
        planner.list_all_tools().await.unwrap(),
        external.list_all_tools().await.unwrap(),
    ] {
        assert!(tools.iter().all(|tool| !tool.name.contains("structure")));
    }

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A turn of the app's thread that hangs, once `LiveHandles` sees it running.
async fn turn_running(app: &App) {
    let op = start_settled(app, "hang").await;
    for _ in 0..200 {
        if app.handles.running_for(&app.thread).await.as_ref() == Some(&op) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
}

async fn second_thread(app: &App) -> ThreadId {
    shadows_core::Threads::create_planning_thread_for_test(
        &app.storage,
        &ctx("second-thread", "thread.create"),
        &app.project,
        "Second",
        policy::CLAUDE_CODE,
        None,
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn a_thread_grant_reaches_every_plan_in_its_project() {
    let l = listening_app().await;
    let own = draft(&l.app).await.workflow_id;
    let other_thread = second_thread(&l.app).await;
    let other = draft_on(&l.app, &other_thread, "start-other")
        .await
        .workflow_id;
    let planner = thread_client(&l, &l.app.thread).await;

    let read = ok(&planner, "workflow_get", json!({ "workflow_id": other })).await;
    assert_eq!(read["id"], other.as_str());
    let edit = json!({ "workflow_id": other, "expected_revision": 0, "ops": [add(1)] });
    assert_eq!(ok(&planner, "plan_edit", edit).await["revision"], 1);
    assert_eq!(plan::revision(&l.app, &other).await, 1);

    // A version is named even when it is the Planner's own plan.
    let outcome = ok(
        &planner,
        "plan_edit",
        json!({
            "workflow_id": own, "expected_revision": 0, "ops": [add(1)]
        }),
    )
    .await;
    assert_eq!(outcome["workflow_id"], json!(own));
    assert_eq!(outcome["revision"], 1);
    let events = events_of(&l.app, &l.app.thread, "WorkflowEdited").await;
    let edited: Vec<_> = events
        .iter()
        .filter_map(|event| event["workflow_id"].as_str())
        .collect();
    assert_eq!(edited.len(), 2);
    assert!(edited.contains(&other.as_str()));
    assert!(edited.contains(&own.as_str()));

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_project_grant_cannot_reach_another_project() {
    let l = listening_app().await;
    let (_, their_thread) = other_project(&l.app).await;
    let theirs = draft_on(&l.app, &their_thread, "start-theirs")
        .await
        .workflow_id;
    let (_, external) = project_client(&l).await;

    for (tool, args) in [
        ("workflow_get", json!({ "workflow_id": theirs })),
        ("task_get", json!({ "workflow_id": theirs, "number": 1 })),
        (
            "plan_edit",
            json!({ "workflow_id": theirs, "expected_revision": 0, "ops": [add(1)] }),
        ),
    ] {
        let text = refused(&external, tool, args).await;
        assert!(text.starts_with("GRANT_SCOPE: "), "{tool}: {text}");
    }
    let listed = ok(&external, "workflow_list", json!({})).await;
    assert_eq!(listed, json!([]));
    assert_eq!(plan::revision(&l.app, &theirs).await, 0);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_project_grant_must_name_a_plan_to_read_or_edit() {
    let l = listening_app().await;
    draft(&l.app).await;
    let (_, external) = project_client(&l).await;
    for (tool, args) in [
        ("workflow_get", json!({})),
        (
            "workflow_get",
            json!({ "workflow_id": WorkflowId::generate() }),
        ),
        ("task_get", json!({ "number": 1 })),
        (
            "plan_edit",
            json!({ "expected_revision": 0, "ops": [add(1)] }),
        ),
    ] {
        let text = refused(&external, tool, args).await;
        assert!(text.starts_with("GRANT_SCOPE: "), "{tool}: {text}");
    }

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn parallel_edits_on_one_revision_conflict_and_the_loser_can_retry() {
    let l = listening_app().await;
    let workflow = draft(&l.app).await.workflow_id;
    let planner = thread_client(&l, &l.app.thread).await;
    let first = json!({ "workflow_id": workflow, "expected_revision": 0, "ops": [add(1)] });
    let second = json!({ "workflow_id": workflow, "expected_revision": 0, "ops": [add(2)] });

    let (a, b) = tokio::join!(
        call(&planner, "plan_edit", first.clone()),
        call(&planner, "plan_edit", second.clone())
    );
    let (loser, text) = match (a, b) {
        ((false, _), (true, text)) => (second, text),
        ((true, text), (false, _)) => (first, text),
        other => panic!("expected exactly one conflict: {other:?}"),
    };
    assert!(
        text.starts_with("REVISION_CONFLICT: the plan changed; current revision is 1: "),
        "{text}"
    );
    assert!(text.ends_with("Read it with workflow_get, then rebuild your edit."));

    let mut retry = loser;
    retry["expected_revision"] = json!(1);
    let outcome = ok(&planner, "plan_edit", retry).await;
    assert_eq!(outcome["revision"], 2);
    let plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&workflow)
        .await
        .unwrap();
    let numbers: Vec<u32> = plan.tasks.iter().map(|t| t.content.number).collect();
    assert_eq!(numbers, [1, 2]);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_repeated_edit_returns_the_first_result() {
    let l = listening_app().await;
    let workflow = draft(&l.app).await.workflow_id;
    let planner = thread_client(&l, &l.app.thread).await;
    let edit = json!({ "workflow_id": workflow, "expected_revision": 0, "ops": [add(1)] });
    let first = ok(&planner, "plan_edit", edit.clone()).await;
    let again = ok(&planner, "plan_edit", edit).await;
    assert_eq!(first, again);
    assert_eq!(first["revision"], 1);
    let events = events_of(&l.app, &l.app.thread, "WorkflowEdited").await;
    assert_eq!(events.len(), 1);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn editing_a_frozen_plan_is_refused() {
    let l = listening_app().await;
    let v1 = approved_v1(&l.app).await;
    let planner = thread_client(&l, &l.app.thread).await;
    let edit = json!({ "workflow_id": v1, "expected_revision": 1, "ops": [add(3)] });
    let text = refused(&planner, "plan_edit", edit).await;
    assert!(text.starts_with("WORKFLOW_FROZEN_IMMUTABLE: "), "{text}");
    assert!(
        text.ends_with("Start a new version with draft_start."),
        "{text}"
    );
    assert_eq!(plan::revision(&l.app, &v1).await, 1);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_command_id_replays_a_new_version_of_a_frozen_plan() {
    let l = listening_app().await;
    let v1 = approved_v1(&l.app).await;
    let (_, external) = project_client(&l).await;
    let command_id = json!(uuid::Uuid::new_v4().to_string());
    let plan_id = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap()
        .plan_id;
    let start =
        json!({ "command_id": command_id, "plan_id": plan_id, "reason": "the API changed" });

    let v2 = ok(&external, "draft_start", start.clone()).await;
    assert_eq!(v2["version"], 2);
    let plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap()
        .plan_id;
    assert_eq!(v2["plan_id"], json!(plan));
    let edit = json!({ "workflow_id": v2["workflow_id"], "expected_revision": 0, "ops": [add(3)] });
    assert_eq!(ok(&external, "plan_edit", edit).await["revision"], 1);

    let again = ok(&external, "draft_start", start).await;
    assert_eq!(again, v2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_external_start_answers_an_existing_plan_draft() {
    let l = listening_app().await;
    let v1 = approved_v1(&l.app).await;
    let plan_id = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap()
        .plan_id;
    let (_, external) = project_client(&l).await;
    let r1 = json!(uuid::Uuid::new_v4().to_string());
    let v2 = ok(
        &external,
        "draft_start",
        json!({ "command_id": r1, "plan_id": plan_id, "reason": "the API changed" }),
    )
    .await;

    // A frozen source's plan already has a Draft, so a new id answers it.
    let second_ref = json!(uuid::Uuid::new_v4().to_string());
    let again = ok(
        &external,
        "draft_start",
        json!({ "command_id": second_ref, "plan_id": plan_id }),
    )
    .await;
    assert_eq!(again, v2);

    let next_ref = json!(uuid::Uuid::new_v4().to_string());
    let answered = ok(
        &external,
        "draft_start",
        json!({ "command_id": next_ref, "plan_id": plan_id }),
    )
    .await;
    assert_eq!(answered, v2, "an existing Draft is answered unchanged");
    assert_eq!(
        shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
            .thread_plan_for_test(&l.app.thread)
            .await
            .unwrap(),
        Some(serde_json::from_value(v2["workflow_id"].clone()).unwrap())
    );

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

async fn count(app: &App, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
        .fetch_one(app.storage.reader())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_command_id_replays_a_start_from_scratch_and_a_next_version() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;

    // From scratch: a plan and its v1, with no thread.
    let r1 = json!(uuid::Uuid::new_v4().to_string());
    let scratch = json!({ "command_id": r1, "title": "Search", "goal": "find things" });
    let first = ok(&external, "draft_start", scratch.clone()).await;
    let (threads, plans) = (
        count(&l.app, "planning_thread").await,
        count(&l.app, "workflow").await,
    );
    assert_eq!(ok(&external, "draft_start", scratch).await, first);

    // From a frozen plan: its next version.
    let v1 = approved_v1(&l.app).await;
    let r2 = json!(uuid::Uuid::new_v4().to_string());
    let v1_plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap()
        .plan_id;
    let next = json!({
        "command_id": r2,
        "plan_id": v1_plan,
        "reason": "the API changed",
    });
    let v2 = ok(&external, "draft_start", next.clone()).await;
    let plans_with_v2 = count(&l.app, "workflow").await;
    assert_eq!(plans_with_v2, plans + 2, "v1 and v2");
    assert_eq!(ok(&external, "draft_start", next).await, v2);
    assert_eq!(count(&l.app, "planning_thread").await, threads);
    assert_eq!(count(&l.app, "workflow").await, plans_with_v2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn command_ids_replay_and_distinct_ids_make_distinct_plans() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let r1 = json!(uuid::Uuid::new_v4().to_string());
    let payments = json!({ "command_id": r1, "title": "Payments", "goal": "take payments" });
    let a = ok(&external, "draft_start", payments.clone()).await;
    let b = ok(&external, "draft_start", payments).await;
    assert_eq!(a, b);

    let r2 = json!(uuid::Uuid::new_v4().to_string());
    assert_ne!(r1, r2);
    let again = json!({ "command_id": r2, "title": "Payments", "goal": "take payments" });
    let c = ok(&external, "draft_start", again).await;
    assert_ne!(c["workflow_id"], a["workflow_id"]);
    assert_ne!(c["plan_id"], a["plan_id"]);

    let changed = json!({ "command_id": r1, "title": "Payments", "goal": "refund payments" });
    let text = refused(&external, "draft_start", changed).await;
    assert!(text.starts_with("COMMAND_CONFLICT: "), "{text}");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn arabic_plan_round_trips_through_mcp() {
    let l = listening_app().await;
    let workflow = draft(&l.app).await.workflow_id;
    let planner = thread_client(&l, &l.app.thread).await;
    let title = "خطة الدفع";
    let goal = "يستطيع الناس الدفع بالبطاقة";
    let mut first = task(1, "تسجيل الدخول");
    first.goal = "يدخل المستخدم بكلمة المرور".into();
    first.acceptance[0].text = "تظهر رسالة خطأ واضحة".into();
    let second = task(2, "الدفع");
    let label = "رمز الجلسة";
    let ops = json!([
        { "op": "plan_put", "title": title, "goal": goal },
        { "op": "task_add", "task": first },
        { "op": "task_add", "task": second },
        { "op": "link_put", "link": { "task": 2, "after": 1, "kind": "needs", "label": label } }
    ]);
    ok(
        &planner,
        "plan_edit",
        json!({ "workflow_id": workflow, "expected_revision": 0, "ops": ops }),
    )
    .await;

    let plan = ok(&planner, "workflow_get", json!({ "workflow_id": workflow })).await;
    assert_eq!(plan["id"], json!(workflow));
    assert_eq!(plan["title"], title);
    assert_eq!(plan["goal"], goal);
    assert_eq!(plan["tasks"][0]["title"], "تسجيل الدخول");
    assert_eq!(plan["tasks"][0]["goal"], "يدخل المستخدم بكلمة المرور");
    assert_eq!(
        plan["tasks"][0]["acceptance"][0]["text"],
        "تظهر رسالة خطأ واضحة"
    );
    assert_eq!(plan["links"][0]["label"], label);
    let one = ok(
        &planner,
        "task_get",
        json!({ "workflow_id": workflow, "number": 1 }),
    )
    .await;
    assert_eq!(one["title"], "تسجيل الدخول");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_thread_grant_starts_a_draft_only_inside_a_turn() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let start = json!({ "title": "Login", "goal": "people can log in" });
    let text = refused(&planner, "draft_start", start.clone()).await;
    assert!(
        text.ends_with("no turn is running for this conversation"),
        "{text}"
    );

    turn_running(&l.app).await;
    let started = ok(&planner, "draft_start", start.clone()).await;
    assert_eq!(started["version"], 1);
    assert!(started["plan_id"].is_string());
    // The same call in the same turn is a replay.
    assert_eq!(ok(&planner, "draft_start", start).await, started);
    let events = events_of(&l.app, &l.app.thread, "WorkflowDraftStarted").await;
    assert_eq!(events.len(), 1);
    let id: WorkflowId = serde_json::from_value(started["workflow_id"].clone()).unwrap();
    assert_eq!(
        shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
            .thread_plan_for_test(&l.app.thread)
            .await
            .unwrap(),
        Some(id)
    );

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A Planner's plan_id and reason are part of its DraftStart identity.
#[tokio::test]
async fn a_planner_draft_start_names_a_project_plan() {
    let l = listening_app().await;
    let v1 = approved_v1(&l.app).await;
    let plan_id = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap()
        .plan_id;
    let planner = thread_client(&l, &l.app.thread).await;
    turn_running(&l.app).await;
    let start = json!({ "plan_id": plan_id, "reason": "the API changed" });
    let v2 = ok(&planner, "draft_start", start.clone()).await;
    assert_eq!(v2["version"], 2);
    assert_eq!(ok(&planner, "draft_start", start).await, v2);

    let recorded: Vec<String> = sqlx::query_scalar(
        "SELECT request_fingerprint FROM command_record
          WHERE command_kind = 'DraftStart' AND command_id LIKE 'op:%'",
    )
    .fetch_all(l.app.storage.reader())
    .await
    .unwrap();
    let params = json!({
        "project": l.app.project,
        "plan_id": plan_id,
        "title": null,
        "goal": null,
        "reason": "the API changed",
    });
    assert_eq!(
        recorded,
        [CommandContext::fingerprint("DraftStart", &params)]
    );
    let events = events_of(&l.app, &l.app.thread, "WorkflowDraftStarted").await;
    assert_eq!(events.len(), 2, "v1 and v2 only");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A Planner edits only the latest version of a named Active plan.
#[tokio::test]
async fn a_planner_edits_only_the_plan_latest_version() {
    let l = listening_app().await;
    let v1 = approved_v1(&l.app).await;
    let v2 = draft_on(&l.app, &l.app.thread, "start-2").await.workflow_id;
    shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .approve_plan_for_test(&ctx("approve-2", "PlanApprove"), &v2, 0)
        .await
        .unwrap();
    let planner = thread_client(&l, &l.app.thread).await;
    turn_running(&l.app).await;
    let v1_plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap();
    let v2_plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v2)
        .await
        .unwrap();
    assert_eq!(v1_plan.plan_id, v2_plan.plan_id);
    let stale = refused(
        &planner,
        "plan_edit",
        json!({ "workflow_id": v1, "expected_revision": 1, "ops": [] }),
    )
    .await;
    assert!(stale.starts_with("GRANT_SCOPE: "), "{stale}");

    let next = json!({ "plan_id": v1_plan.plan_id, "reason": "the API changed" });
    let v3 = ok(&planner, "draft_start", next).await;
    assert_eq!(v3["version"], 3);
    let stale = refused(
        &planner,
        "plan_edit",
        json!({ "workflow_id": v2, "expected_revision": 0, "ops": [] }),
    )
    .await;
    assert!(stale.starts_with("GRANT_SCOPE: "), "{stale}");
    let started = events_of(&l.app, &l.app.thread, "WorkflowDraftStarted").await;
    assert_eq!(started.len(), 3, "v1, v2 and v3 only");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn both_grants_read_approved_task_context_without_execution_authority() {
    let l = listening_app().await;
    let workflow = approved_v1(&l.app).await;
    let planner = thread_client(&l, &l.app.thread).await;
    let (_, external) = project_client(&l).await;
    for client in [&planner, &external] {
        let tools = client.list_all_tools().await.unwrap();
        let tool = tools.iter().find(|t| t.name == "task_context").unwrap();
        assert!(
            tool.description
                .as_deref()
                .unwrap()
                .contains("no permission to execute")
        );
        let context = ok(
            client,
            "task_context",
            json!({
                "workflow_id": workflow, "task_number": 1,
            }),
        )
        .await;
        assert_eq!(context["plan"]["workflow_id"], json!(workflow));
        assert_eq!(context["task"]["number"], 1);
        assert!(context["standards"]["base"].as_i64().unwrap() >= 3);
        assert!(context.get("execute").is_none());
        assert_eq!(context["ownership"]["writes"][0]["path"], "src/t1.rs");
        assert_eq!(context["outcomes"][0]["title"], "Delivery fixture outcome");
        let plan = ok(client, "workflow_get", json!({ "workflow_id": workflow })).await;
        assert_eq!(plan["delivery"]["outcomes"], context["outcomes"]);
        assert!(
            refused(
                client,
                "task_context",
                json!({
                    "workflow_id": workflow, "task_number": 99,
                })
            )
            .await
            .contains("T99")
        );
    }
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn the_planner_edits_phases_and_reads_selected_phase_context() {
    let l = listening_app().await;
    let workflow = draft(&l.app).await.workflow_id;
    let planner = thread_client(&l, &l.app.thread).await;
    ok(
        &planner,
        "plan_edit",
        json!({"workflow_id":workflow,"expected_revision":0,
        "ops":[add(1)]}),
    )
    .await;
    ok(
        &planner,
        "plan_edit",
        json!({"workflow_id":workflow,"expected_revision":1,
        "ops":[{"op":"phases_set","task":1,"phases":[{
            "title":"Build","goal":"Deliver","acceptance":[1],"waits_for":[]
        }]}]}),
    )
    .await;
    let read = ok(&planner, "workflow_get", json!({"workflow_id":workflow})).await;
    let id = read["tasks"][0]["phases"][0]["id"].clone();
    plan::tie_to_part(&l.app, &workflow).await;
    l.app
        .core
        .plans()
        .approve("phase-approve".into(), &workflow, 2)
        .await
        .unwrap();
    let context = ok(
        &planner,
        "task_context",
        json!({
            "workflow_id":workflow,"task_number":1,"phase_id":id,
        }),
    )
    .await;
    assert_eq!(context["phase"]["id"], id);
    assert_eq!(
        context["task"]["acceptance"],
        read["tasks"][0]["acceptance"]
    );
    assert!(
        refused(
            &planner,
            "task_context",
            json!({
                "workflow_id":workflow,"task_number":1,"phase_id":"missing",
            })
        )
        .await
        .contains("phase")
    );
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// An executor's grant, as Harness issues it when its session opens: through
/// the real `/mcp`, it lists only the executor's tools, reads only its task,
/// and has no plan-writing tool to call.
#[tokio::test]
async fn an_executor_grant_lists_its_tools_and_reads_only_its_task() {
    let l = listening_app().await;
    let workflow = approved_v1(&l.app).await;
    let (project, thread) = (l.app.project.clone(), l.app.thread.clone());
    let scope = shadows_core::testing::TaskScope {
        workflow: workflow.as_str().to_string(),
        version: 1,
        task: 1,
    };
    let (_, token) = l
        .app
        .storage
        .write_txn(move |conn| {
            Box::pin(async move {
                shadows_core::Grants::issue_executor_grant_in(conn, &project, &thread, scope).await
            })
        })
        .await
        .unwrap();
    let executor = listening::mcp_client(&l.base, token.as_str()).await;
    let tools = executor.list_all_tools().await.unwrap();
    let report = tools
        .iter()
        .find(|tool| tool.name == "task_report")
        .unwrap();
    assert!(
        report
            .description
            .as_deref()
            .unwrap()
            .contains("changes at least one file"),
        "task_report must require a nonempty commit"
    );
    let mut names: Vec<String> = tools
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "code_lsp",
            "task_brief",
            "task_conflict",
            "task_mockup_file",
            "task_question",
            "task_report"
        ]
    );
    // The grant holds no attempt, so it has no brief of its own to read and
    // nothing of its own to report.
    refused(&executor, "task_brief", json!({})).await;
    let report = json!({ "commit": "abc1234", "report": "x" });
    refused(&executor, "task_report", report).await;
    // A fresh task_context is not an executor's: it reads only its brief.
    let own = json!({ "workflow_id": workflow, "task_number": 1 });
    let params = rmcp::model::CallToolRequestParams::new("task_context")
        .with_arguments(own.as_object().unwrap().clone());
    let fresh = executor.call_tool(params).await;
    assert!(format!("{fresh:?}").contains("tool not found"), "{fresh:?}");
    let edit = json!({ "workflow_id": workflow, "expected_revision": 1, "ops": [add(3)] });
    let params = rmcp::model::CallToolRequestParams::new("plan_edit")
        .with_arguments(edit.as_object().unwrap().clone());
    let unknown = executor.call_tool(params).await;
    let answer = format!("{unknown:?}");
    assert!(unknown.is_err(), "plan_edit reached an executor: {answer}");
    assert!(answer.contains("tool not found"), "{answer}");
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_contract_written_over_mcp_is_read_the_same_over_http() {
    let l = listening_app().await;
    let workflow = draft(&l.app).await.workflow_id;
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    let describes = |name: &str, text: &str| {
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        assert!(
            tool.description.as_deref().unwrap().contains(text),
            "{name}"
        );
    };
    describes("plan_edit", "A task may carry contract");
    describes("task_context", "the contracts of the outputs it uses");
    let finder = json!({
        "number": 1, "title": "Finder", "goal": "Find a customer", "reads": [],
        "writes": ["app/**"], "acceptance": [{ "number": 1, "text": "A known email is found" }],
        "contract": {
            "files": [{ "path": "app/Services/CustomerFinder.php", "action": "create",
                        "purpose": "Looks customers up" }],
            "symbols": [{ "id": "s1", "path": "app/Services/CustomerFinder.php", "kind": "method",
                "name": "findCustomer",
                "inputs": [{ "name": "email", "type_name": "string", "meaning": "The address" }],
                "returns": { "type_name": "?Customer", "meaning": "The match, or null" },
                "behavior": ["Returns the customer whose email matches"] }],
            "produces": [{ "id": "o1", "symbol_id": "s1", "acceptance": [1] }]
        }
    });
    let redis = json!({
        "number": 2, "title": "Redis", "goal": "Configure Redis", "reads": [],
        "writes": ["docker/**"], "acceptance": [{ "number": 1, "text": "Redis starts" }],
        "contract": {
            "files": [{ "path": "docker/redis/redis.conf", "action": "create",
                        "purpose": "Redis settings" }],
            "uses": [{ "source": { "kind": "task", "target": { "kind": "local", "task": 1 },
                                   "output": "o1" }, "purpose": "Caches lookups" }]
        }
    });
    let ops = json!([
        { "op": "task_add", "task": finder }, { "op": "task_add", "task": redis },
        { "op": "task_add", "task": task(3, "legacy") },
        { "op": "link_put", "link": { "task": 2, "after": 1, "kind": "needs", "label": "finder" } }
    ]);
    let edit = json!({ "workflow_id": workflow, "expected_revision": 0, "ops": ops });
    ok(&planner, "plan_edit", edit).await;
    let mcp = ok(&planner, "workflow_get", json!({ "workflow_id": workflow })).await;
    let (status, http) =
        app::call(&l.app, "GET", &format!("/api/workflows/{workflow}"), None).await;
    assert_eq!(status, 200);
    assert_eq!(http["tasks"][0]["contract"], mcp["tasks"][0]["contract"]);
    assert_eq!(
        http["tasks"][0]["contract"]["symbols"][0]["name"],
        "findCustomer"
    );
    // A file task needs no function, and a legacy task has no contract key.
    assert_eq!(http["tasks"][1]["contract"]["symbols"], json!([]));
    assert!(http["tasks"][2].get("contract").is_none());
    assert_eq!(http["blockers"], json!([]));
    // A broken contract is refused with the plan's own code and the rule's words.
    let mut bad = finder.clone();
    bad["number"] = json!(4);
    bad["contract"]["files"][0]["path"] = json!("../x.php");
    let edit = json!({ "workflow_id": workflow, "expected_revision": 1,
                       "ops": [{ "op": "task_add", "task": bad }] });
    let refusal = refused(&planner, "plan_edit", edit).await;
    assert!(
        refusal.starts_with("WORKFLOW_VALIDATION_FAILED"),
        "{refusal}"
    );
    assert!(
        refusal.contains("T4 contract: `../x.php` is not an exact path"),
        "{refusal}"
    );
    // Approved, the consumer reads its producer's contract.
    plan::tie_to_part(&l.app, &workflow).await;
    l.app
        .core
        .plans()
        .approve("contract-approve".into(), &workflow, 1)
        .await
        .unwrap();
    let args = json!({ "workflow_id": workflow, "task_number": 2 });
    let context = ok(&planner, "task_context", args).await;
    assert_eq!(context["contracts"][0]["symbol"]["name"], "findCustomer");
    assert_eq!(context["contracts"][0]["producer_title"], "Finder");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[test]
fn the_planner_is_told_what_a_contract_holds() {
    let prompt = shadows_core::testing::PROMPT;
    for text in [
        "it says what to build, never how",
        "Do not write function bodies or finished code in it",
        "inputs (name, type_name, meaning)",
        "do not invent a function for it",
        "Never copy a producer's signature",
        "A task_update sent without the task's contract leaves the task with none.",
        "its path (the file it lives in)",
        "plan_edit's description ends with one complete, valid edit; copy its shape.",
    ] {
        assert!(prompt.contains(text), "{text}");
    }
}

#[tokio::test]
async fn the_plan_edit_example_parses_as_the_ops_it_shows() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    let edit = tools.iter().find(|t| t.name == "plan_edit").unwrap();
    let description = edit.description.as_deref().unwrap();
    let (_, example) = description
        .split_once("Example ops, valid as written: ")
        .unwrap();
    // The deserializer `plan_edit` applies to its `ops` argument.
    let ops: Vec<shadows_core::PlanOp> = serde_json::from_str(example).unwrap();
    assert!(matches!(
        ops.as_slice(),
        [
            shadows_core::PlanOp::TaskAdd { .. },
            shadows_core::PlanOp::LinkPut { .. }
        ]
    ));
    let raw: serde_json::Value = serde_json::from_str(example).unwrap();
    let task = &raw[0]["task"];
    assert!(task["acceptance"][0]["text"].is_string());
    for part in ["files", "symbols", "produces", "uses"] {
        assert_eq!(
            task["contract"][part].as_array().unwrap().len(),
            1,
            "{part}"
        );
    }
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn the_planner_is_told_an_indexing_listing_is_not_complete() {
    let unfinished = "indexing means the listing is not complete yet: ask again, \
                      never conclude the folder is empty";
    assert!(shadows_core::testing::PROMPT.contains(unfinished), "prompt");
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    let files = tools.iter().find(|t| t.name == "project_files").unwrap();
    let description = files.description.as_deref().unwrap();
    for state in ["ready", "incomplete", "missing", unfinished] {
        assert!(description.contains(state), "{state}");
    }
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[test]
fn the_planner_is_told_how_a_contract_pins_elements() {
    let prompt = shadows_core::testing::PROMPT;
    assert!(prompt.contains("Pin the element's latest revision."));
    assert!(prompt.contains("a delete pin names the revision design_element_delete wrote"));
    assert!(prompt.contains("Shadows gives the executor the pinned revision"));
}

#[test]
fn the_executor_is_told_to_build_its_elements_as_pinned() {
    let prompt = include_str!("../../core-harness/src/executor.md");
    assert!(prompt.contains("each at its pinned revision"));
    assert!(prompt.contains("build its columns, keys, route and links as written there"));
}

#[test]
fn the_planner_is_told_to_write_tables_and_screens() {
    let prompt = shadows_core::testing::PROMPT;
    let expected = concat!(
        "- design_element_put, design_element_delete, design_elements: the project's ",
        "tables and screens live in Shadows' design, not in a task. Before a task ",
        "builds a table or a screen, write it with design_element_put: a table in a ",
        "database part, a screen in a frontend part, each serving the roadmap ",
        "outcomes it is for. A table has its columns with their types, primary key ",
        "and the column each foreign key refers to; a screen has its route and the ",
        "screens it leads to, and when. A change is a new revision of the same id, ",
        "never a second element with the same name. Read them with design_elements ",
        "before you write one."
    );
    assert!(prompt.lines().any(|line| line == expected));
}

#[test]
fn the_planner_is_told_to_read_the_project_state() {
    let prompt = shadows_core::testing::PROMPT;
    let expected = concat!(
        "- project_state: read it before you plan a change to a project that has plans: ",
        "what each part holds, which tasks are done, and which tables and screens exist, ",
        "are planned, or have a gap. Pin an existing table or screen by its id; never ",
        "write a second one with the same name."
    );
    assert!(prompt.lines().any(|line| line == expected));
}

#[test]
fn the_planner_is_told_to_choose_a_version_or_a_new_plan() {
    let prompt = shadows_core::testing::PROMPT;
    let expected = concat!(
        "The project's plans are shared by every conversation. When the person names a plan, ",
        "find it with workflow_list, read it with workflow_get, and carry it on. Before ",
        "draft_start, when the outcome the work serves is known, read its plans (the anchor's ",
        "linked plans, or project_state with its outcome_id); a changed way of reaching the ",
        "same plan goal is that plan's next version; a feature with acceptance of its own is a ",
        "new plan under the outcome it serves, or under a new outcome proposed with the roadmap ",
        "flow; while the outcome is unknown, explore in a draft and ask the person for the link ",
        "before approval; never link a plan to an outcome it does not serve to pass approval. ",
        "An archived plan is read only; a person must unarchive it. A new version needs its ",
        "reason: say what changed the plan, as the person and conversation settled it, not as a ",
        "summary of the edit. Name the plan version with workflow_id on every call to ",
        "workflow_get, task_get, plan_edit, and plan_show."
    );
    assert!(prompt.lines().any(|line| line == expected));
}

#[test]
fn the_planner_is_told_to_ask_code_where_first() {
    let prompt = shadows_core::testing::PROMPT;
    let tool = concat!(
        "- code_where: before a contract names a file, a symbol, a table or a screen, ask ",
        "code_where one short thing at a time: a name, a path or a symbol. It answers from ",
        "Shadows' record first and ",
        "the language servers confirm it. Use its paths, names and element ids as they are; a ",
        "gap means the code no longer holds what a done task promised; a file not in the ",
        "record has no contract behind it, so read it before you change it."
    );
    let job = concat!(
        "- Know the project before you plan. Shadows sends its code record with your ",
        "planning context: what done tasks built, by part and layer, each file with its ",
        "purpose and each symbol with its inputs and returns. Plan from it and from ",
        "project_state for its parts, plans and tasks. Ask code_where for a symbol's ",
        "line now, its uses, or what the block cut, one short thing per call. Read the ",
        "code yourself only for what neither gives, as \"Look before you write a path\" ",
        "says: on Claude Code with Read, Grep and Glob; on Codex with shell commands in ",
        "the project's folder, such as git ls-files, git grep, git show HEAD:<path>, ",
        "rg, and Get-Content or cat. Shadows' tools are your only way to write the ",
        "plan.",
    );
    let ask = concat!(
        "- The code record in your planning context is what Shadows knows of the code: ",
        "each file done tasks built, by part and layer, with its purpose, each symbol ",
        "with its inputs and returns, and the elements with a gap. Plan from it. Before ",
        "a task names a file, a function, a class, a table or a screen, ask code_where ",
        "for its line now and who uses it, or for what the block cut (\"[cut: ...]\"), ",
        "one short thing per call: a name the person used, a path, a symbol, or an ",
        "element id or name, in one to three words. Make several calls rather than one ",
        "with a sentence. Its answer adds the plans and tasks that made each file and ",
        "its symbols' behavior.",
    );
    let empty = concat!(
        "- An empty answer to a long topic is not \"nothing there\": every word of a topic must ",
        "meet in one file or one symbol. Ask again with each thing alone before you read a file."
    );
    let read = concat!(
        "- Read a file only for what neither the code record nor code_where gives: a ",
        "file not in the record, a file with a gap or an unchecked symbol, or a project ",
        "whose record is empty. Read the manifest (composer.json, package.json, go.mod, ",
        "Cargo.toml) or the composition root (its AppCore, main, bootstrap or service ",
        "container) only when the task changes it, and then whole. List what you read ",
        "with project_files.",
    );
    let name = concat!(
        "- A task names what the executor will write and where each layer's part of it goes, ",
        "as the project already does it; name a function only after code_where or your ",
        "reading showed where it is or will be and what is beside it. A plan written from ",
        "file names alone is not ready."
    );
    assert!(prompt.lines().any(|line| line == tool));
    assert!(prompt.lines().any(|line| line == job));
    let lines: Vec<&str> = prompt.lines().collect();
    let look = lines
        .iter()
        .position(|line| *line == "Look before you write a path")
        .unwrap();
    assert_eq!(lines[look + 1..look + 5], [ask, empty, read, name]);
    assert!(!prompt.contains("Read the code, search, and think before you plan"));
    assert!(!prompt.contains("Otherwise, before a task names a file"));
}

#[tokio::test]
async fn code_where_says_to_ask_before_reading() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    let tool = tools.iter().find(|t| t.name == "code_where").unwrap();
    let description = tool.description.as_deref().unwrap();
    let first = "Ask it before you read a file yourself; read only what it does not answer.";
    assert!(description.ends_with(first), "{description}");
    let short = "Ask one short thing per call, one to three words";
    assert!(description.contains(short), "{description}");
    let empty = "an empty answer to a long topic is not \"nothing there\"; ask again with each \
                 thing alone.";
    assert!(description.contains(empty), "{description}");
    let budget = format!(
        "Within {} asks and {} seconds;",
        shadows_core::CodeRecord::WHERE_MAX_ASKS,
        shadows_core::CodeRecord::WHERE_LIVE_SECS
    );
    assert!(description.contains(&budget), "{description}");
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[test]
fn the_planner_sets_the_project_up_first() {
    let prompt = shadows_core::testing::PROMPT;
    let texts: &[&str] = &[
        "set the project up before you plan anything in detail",
        "Every setup task writes files.",
        "git status shows nothing left uncommitted",
        "look at the files that appeared as \"Look before you write a path\" says",
        "Only a task of the plan titled \"Setup\" (in any case) may commit binary files",
    ];
    for text in texts {
        assert!(prompt.contains(text), "{text}");
    }
    assert!(!prompt.contains("Agent Mode"));
}

#[test]
fn the_planner_is_told_how_to_run_and_judge_tasks() {
    let prompt = shadows_core::testing::PROMPT;
    let texts: &[&str] = &[
        "project_git_init: when Start is refused",
        "leaving out secret and dependency files, which stay in the folder untracked",
        "start every task task_done names in next at once with task_start, \
         without waiting for the person",
        "call task_ready and start every task of its group with task_start at once",
        "When the person asks for one named task, start only that task.",
        "never start the same list again",
        "review that outcome first; then you may ask task_ready again",
        "Never start a task that already ran again on your own",
        "In each task's instructions say which task runs which shared build or test",
        "A check an executor reports as not run is neither a pass nor a reason to ask it",
        "judge command checks by the confirmation from Shadows",
        "first read task_checks, then what it changed with task_diff",
        "never ask the executor for file contents",
        "After an addition, task_diff shows only that attempt's change",
        "otherwise send task_amend with what is missing or must be extended.",
        "A task takes at most three additions after its Start",
        "call task_lessons once",
        "An addition asks for a change to the task's files",
        "or why it failed and the executor's last message",
        "project_recheck: rerun the checks of every done task of the project when the person \
         asks for it",
        "A done mark that completes a plan already starts one",
    ];
    for text in texts {
        assert!(prompt.contains(text), "{text}");
    }
}

#[tokio::test]
async fn the_planner_reads_a_commit_with_its_own_tools() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    for (name, text) in [
        ("task_diff", "never ask the executor for file contents"),
        ("task_file", "inside the task's writes"),
        ("task_ready", "It reserves nothing"),
    ] {
        let tool = tools.iter().find(|t| t.name == name).unwrap();
        assert!(
            tool.description.as_deref().unwrap().contains(text),
            "{name}"
        );
    }
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn task_start_status_matches_the_task_read() {
    let l = listening_app().await;
    let core = &l.app.core;
    let planner = thread_client(&l, &l.app.thread).await;
    let workflow = approved_v1(&l.app).await;
    let project = core.projects().get(&l.app.project).await.unwrap();
    let root = std::path::PathBuf::from(project.directory.unwrap());
    let init = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(init.status.success(), "git init: {:?}", init.stderr);

    let runs = core.runs();
    runs.choose_executor_for_test(&workflow, 1, "claude-code", "fake-small", Some("high"))
        .await
        .unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let edited = root.join("src/t1.rs");
    std::fs::write(&edited, "personal change\n").unwrap();
    let args = json!({ "workflow_id": &workflow, "task_number": 1 });
    let blocked = ok(&planner, "task_start_status", args.clone()).await;
    let task = runs.task(&workflow, 1, 1).await.unwrap();
    assert_eq!(blocked, serde_json::to_value(task.start).unwrap());
    assert_eq!(blocked["allowed"], false);
    assert_eq!(blocked["code"], "dirty_scope");

    std::fs::remove_file(&edited).unwrap();
    runs.set_first_prompt_for_tests("wait-for-release");
    let first = runs
        .start("fixture-start".into(), &workflow, 1, 1)
        .await
        .unwrap();
    std::fs::write(edited, "unfinished attempt\n").unwrap();
    std::fs::write(root.join("release"), "").unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let attempt = runs.attempt(&first.id).await.unwrap();
            let task = runs.task(&workflow, 1, 1).await.unwrap();
            if attempt.state == shadows_core::AttemptState::Failed && task.start.allowed {
                assert!(attempt.commit.is_none());
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the failed attempt releases its scope");

    let task = runs.task(&workflow, 1, 1).await.unwrap();
    let expected = serde_json::to_value(task.start).unwrap();
    assert_eq!(
        expected,
        json!({"allowed": true, "code": null, "reason": null, "clash": []})
    );
    for _ in 0..2 {
        assert_eq!(
            ok(&planner, "task_start_status", args.clone()).await,
            expected
        );
    }
    assert_eq!(runs.attempts(&workflow, 1, 1).await.unwrap().len(), 1);
    core.shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[test]
fn the_planner_reads_the_code_before_it_plans() {
    let prompt = shadows_core::testing::PROMPT;
    assert!(!prompt.contains("you cannot run commands"));
    for text in [
        "on Codex with shell commands in the project's folder",
        "Your shell is for installing tools and preparing the environment",
        "call project_change_note with the paths and why",
        "or the composition root (its AppCore, main, bootstrap or service container)",
        "only when the task changes it, and then whole",
        "A plan written from file names alone is not ready.",
    ] {
        assert!(prompt.contains(text), "{text}");
    }
}

#[tokio::test]
async fn the_planner_has_bash_and_project_change_note() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    let note = tools
        .iter()
        .find(|t| t.name == "project_change_note")
        .expect("the Planner notes its changes");
    assert!(
        note.description
            .as_deref()
            .unwrap()
            .contains("asked about when its turn ends")
    );
    assert!(
        !shadows_core::Grants::tools_for(shadows_core::GrantKind::Executor)
            .contains(&"project_change_note")
    );
    let prompt = shadows_core::testing::PROMPT;
    assert!(prompt.contains("Your shell is for installing tools"));
    assert!(prompt.contains("ask the person with person_ask whether you install it"));
    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn write_tools_point_to_project_state() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    let (_, external) = project_client(&l).await;
    let pointer = "Then read `project_state`: its `next` says the step after this one.";
    let writes = [
        "vision_propose",
        "map_propose",
        "roadmap_propose",
        "draft_start",
        "plan_edit",
        "task_start",
    ];
    for client in [&planner, &external] {
        let tools = client.list_all_tools().await.unwrap();
        for name in writes {
            let tool = tools.iter().find(|t| t.name == name).unwrap();
            let description = tool.description.as_deref().unwrap();
            assert!(description.contains(pointer), "{name}: {description}");
        }
    }

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// The description `tools` gives `name`.
fn description(tools: &[rmcp::model::Tool], name: &str) -> String {
    tools
        .iter()
        .find(|tool| tool.name == name)
        .unwrap_or_else(|| panic!("{name} is not listed"))
        .description
        .as_deref()
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn an_external_connection_lists_the_approve_tools() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let tools = external.list_all_tools().await.unwrap();
    for name in [
        "vision_approve",
        "map_approve",
        "roadmap_approve",
        "decision_accept",
    ] {
        assert!(tools.iter().any(|tool| tool.name == name), "{name}");
    }
    assert!(description(&tools, "decision_propose").contains("AskUserQuestion"));
    let planner = thread_client(&l, &l.app.thread).await;
    let tools = planner.list_all_tools().await.unwrap();
    assert!(tools.iter().all(|tool| tool.name != "decision_accept"));
    assert!(!description(&tools, "vision_propose").contains("AskUserQuestion"));
    app::shut_down_app(l.app).await;
}

#[tokio::test]
async fn an_external_decision_accept_over_mcp() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let proposed = ok(
        &external,
        "decision_propose",
        json!({
            "command_id": "propose-d", "title": "Use SQLite",
            "decision": "One SQLite file", "rationale": "Local first",
        }),
    )
    .await;
    assert_eq!(proposed["state"], "proposed", "{proposed}");
    let accepted = ok(
        &external,
        "decision_accept",
        json!({
            "decision_id": proposed["id"], "version": proposed["version"],
            "command_id": "accept-d",
        }),
    )
    .await;
    assert_eq!(accepted["state"], "accepted", "{accepted}");
    assert!(
        accepted["approved_by"]["agent"]
            .as_str()
            .is_some_and(|agent| agent.starts_with("external:")),
        "{accepted}"
    );
    app::shut_down_app(l.app).await;
}

#[tokio::test]
async fn an_external_approve_needs_a_command_id() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let tools = external.list_all_tools().await.unwrap();
    for name in ["vision_approve", "map_approve", "roadmap_approve"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        assert!(
            tool.input_schema["required"]
                .as_array()
                .is_some_and(|keys| keys.contains(&json!("command_id"))),
            "{name}: {:?}",
            tool.input_schema
        );
    }
    assert!(!description(&tools, "decision_propose").contains("you never accept it"));
    app::shut_down_app(l.app).await;
}

#[tokio::test]
async fn the_planner_withdraws_its_card_over_mcp() {
    let l = listening_app().await;
    let planner = thread_client(&l, &l.app.thread).await;
    turn_running(&l.app).await;
    let card = ok(
        &planner,
        "vision_propose",
        json!({"action": "add", "field": "goals", "text": "Sell books"}),
    )
    .await;
    let withdrawn = ok(
        &planner,
        "proposal_withdraw",
        json!({"kind": "vision", "id": card["id"]}),
    )
    .await;
    assert_eq!(withdrawn["kind"], "vision");
    let waiting = l.app.core.design().waiting(&l.app.project).await.unwrap();
    let waiting = serde_json::to_value(waiting).unwrap();
    assert_eq!(waiting["items"], json!([]));
    assert_eq!(waiting["answered"][0]["outcome"], "withdrawn");
    assert_eq!(waiting["answered"][0]["item"]["id"], card["id"]);
    let text = refused(
        &planner,
        "proposal_withdraw",
        json!({"kind": "decision", "id": "D1"}),
    )
    .await;
    assert!(text.contains("names the version"), "{text}");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_external_withdraw_needs_a_command_id() {
    let l = listening_app().await;
    let (_, external) = project_client(&l).await;
    let tools = external.list_all_tools().await.unwrap();
    let tool = tools
        .iter()
        .find(|tool| tool.name == "proposal_withdraw")
        .unwrap();
    let required = tool.input_schema["required"].as_array().unwrap();
    assert!(required.contains(&json!("command_id")), "{required:?}");
    let card = ok(
        &external,
        "vision_propose",
        json!({"project_id": l.app.project, "action": "add", "field": "goals",
            "text": "Sell books", "command_id": "card"}),
    )
    .await;
    let text = refused(
        &external,
        "proposal_withdraw",
        json!({"project_id": l.app.project, "kind": "vision", "id": card["id"]}),
    )
    .await;
    assert!(text.contains("command_id"), "{text}");
    let withdrawn = ok(
        &external,
        "proposal_withdraw",
        json!({"project_id": l.app.project, "kind": "vision", "id": card["id"],
            "command_id": "w1"}),
    )
    .await;
    assert_eq!(withdrawn["id"], card["id"]);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
