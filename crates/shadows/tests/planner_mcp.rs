//! The Planner's session opens with Shadows: Shadows' MCP
//! server behind a grant per adapter, Shadows' instructions with the
//! project's appended to Claude Code's prompt, and Shadows' tools
//! pre-approved. What changes after a session was created reaches it once,
//! as a context block after the person's text. `fake_acp` reports what its
//! session opened with and calls `/mcp` as Claude would.

use std::time::Duration;

use serde_json::{Value, json};
use shadows_core::testing::SessionsConfig;
use shadows_core::testing::Storage;
use shadows_core::{PlanId, ThreadId, WorkflowId, WrittenBy};

use shadows_core::testing::acp;
#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/plan.rs"]
mod plan;
#[path = "fixtures/serve.rs"]
mod serve;

use app::{
    App, call, default_settings, last_agent_entry, last_agent_entry_on, post, shut_down_app,
    start_and_finish, start_and_finish_on, start_settled, wait_terminal,
};
use listening::{listening_app, listening_at, listening_with};
use plan::{add, events, issue_grant, tie_to_part};
use serve::serve;

const PROMPT: &str = shadows_core::testing::PROMPT;
const CHANGED: &str = "[Shadows] The project's Planner instructions changed.";
const OURS: &str = "[Shadows] Shadows' instructions for you:";
const STAGE_IDEA: &str = "[Shadows] Stage: idea.";

#[tokio::test]
async fn message_agent_tool_listed() {
    let l = listening_app().await;
    let client = listening::thread_client(&l, &l.app.thread).await;
    let tools = client.list_tools(None).await.unwrap().tools;
    assert!(tools.iter().any(|tool| tool.name == "message_agent"));
    let error = listening::refused(
        &client,
        "message_agent",
        json!({
            "workflow_id":"missing", "task_number":1, "message":"Why?"
        }),
    )
    .await;
    assert!(error.contains("not found"), "{error}");
    shut_down_app(l.app).await;
}

#[tokio::test]
async fn task_checks_reads_latest_commit() {
    let l = listening_app().await;
    let workflow = plan::approved_v1(&l.app).await;
    let project = l.app.project.clone();
    let thread = l
        .app
        .storage
        .write_txn(move |tx| {
            Box::pin(async move {
                shadows_core::Threads::create_executor_in(tx, &project, "T1".into(), "claude-code")
                    .await
            })
        })
        .await
        .unwrap();
    for (number, outcome) in [(1, "failed"), (2, "passed")] {
        let id = format!("checks-{number}");
        sqlx::query(
            "INSERT INTO run_attempts
            (id,project_id,workflow_id,version,task,number,thread_id,model,state,writes_json,
             commit_sha,started_at,ended_at,released_at,command_id,fingerprint)
            VALUES (?,?,?,1,1,?,?,'fake-small','committed','[\"src/t1.rs\"]',?,
             '2026-11-15T00:00:00Z','2026-11-15T00:00:01Z','2026-11-15T00:00:01Z',?,'fixture')",
        )
        .bind(&id)
        .bind(l.app.project.as_str())
        .bind(workflow.as_str())
        .bind(number)
        .bind(thread.as_str())
        .bind(format!("{number:040x}"))
        .bind(&id)
        .execute(l.app.storage.reader())
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO run_checks
            (attempt_id,for_task,check_id,ordinal,run_json,reported,outcome,finished_at)
            VALUES (?,1,'c1',0,'[\"git\",\"--version\"]','passed',?,'2026-11-15T00:00:01Z')",
        )
        .bind(&id)
        .bind(outcome)
        .execute(l.app.storage.reader())
        .await
        .unwrap();
    }
    let client = listening::thread_client(&l, &l.app.thread).await;
    let answer = listening::ok(
        &client,
        "task_checks",
        json!({
            "workflow_id":workflow,"task_number":1
        }),
    )
    .await;
    let checks = &answer["checks"];
    assert_eq!(checks.as_array().unwrap().len(), 1);
    assert_eq!(checks[0]["outcome"], "passed");
    assert_eq!(checks[0]["id"], "c1");
    assert_eq!(answer["confirmation"]["state"], "passed");
    shut_down_app(l.app).await;
}

#[tokio::test]
async fn the_planner_follows_the_stacks_layout() {
    let l = listening_app().await;
    let first = report(&l.app).await;
    let append = first["append"].as_str().unwrap();
    assert!(
        append.contains("follow the framework's own layout"),
        "{append}"
    );
    assert!(append.contains("Shadows writes no folders"));
    assert!(!append.contains("Create structure"));
    assert!(!append.contains("SHADOWS.md"));
    assert!(append.contains("S10 [all]"));
    assert!(append.contains("declared dependencies"));
    assert!(append.contains("read task_context before building"));
    assert!(append.contains("never mark a phase complete"));
    assert!(append.contains("phases_set"));
    shut_down_app(l.app).await;
}

#[tokio::test]
async fn the_map_tool_names_layers() {
    let l = listening_app().await;
    let client = listening::thread_client(&l, &l.app.thread).await;
    let tools = client.list_all_tools().await.unwrap();
    let tool = tools
        .iter()
        .find(|tool| tool.name == "map_propose")
        .unwrap();
    let description = tool.description.as_deref().unwrap();
    assert!(description.contains("layers"), "{description}");
    assert!(description.contains("folder"));
    assert!(!description.contains("folders"));
    client.cancel().await.unwrap();
    shut_down_app(l.app).await;
}

#[tokio::test]
async fn the_standards_text_lists_backend_layers() {
    let l = listening_app().await;
    let first = report(&l.app).await;
    let append = first["append"].as_str().unwrap();
    assert!(append.contains("domain (required)"), "{append}");
    assert!(append.contains("composition (required)"));
    assert!(append.contains("May use:"));
    assert!(!append.contains("Contract template"));
    shut_down_app(l.app).await;
}
#[path = "planner_mcp/standards.rs"]
mod standards;

/// The text of the fake's reply to `prompt`, a turn that completed.
async fn reply(app: &App, prompt: &str) -> String {
    let done = start_and_finish(app, prompt, default_settings()).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    last_agent_entry(app).await.body
}

async fn reply_on(app: &App, thread: &ThreadId, prompt: &str) -> String {
    let done = start_and_finish_on(app, thread.as_str(), prompt, default_settings()).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    last_agent_entry_on(app, thread.as_str()).await.body
}

/// The fake's `report`: what its session opened with, and this prompt's blocks.
async fn report(app: &App) -> Value {
    serde_json::from_str(&reply(app, "report").await).unwrap()
}

fn blocks(report: &Value) -> Vec<&str> {
    let list = report["blocks"].as_array().expect("blocks");
    list.iter().map(|b| b.as_str().unwrap()).collect()
}

fn assert_locked(r: &Value) {
    assert_eq!(
        r["options"]["tools"],
        json!([
            "Read",
            "Grep",
            "Glob",
            "WebSearch",
            "WebFetch",
            "ToolSearch",
            "Agent",
            "TodoWrite",
            "Bash"
        ]),
        "{r}"
    );
    assert_eq!(r["options"]["settingSources"], json!([]), "{r}");
    assert_eq!(r["options"]["strictMcpConfig"], json!(true), "{r}");
    assert_eq!(
        r["options"]["allowedTools"],
        json!(["mcp__shadows__*"]),
        "{r}"
    );
}

/// `(token_hash, revoked_at)` of every thread grant, oldest first.
async fn thread_grants(storage: &Storage) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "SELECT token_hash, revoked_at FROM mcp_grant WHERE kind = 'thread'
          ORDER BY created_at, id",
    )
    .fetch_all(storage.reader())
    .await
    .unwrap()
}

/// Whether the grant holding `hash` is still live.
async fn live(storage: &Storage, hash: &Value) -> bool {
    let hash = hash.as_str().expect("a bearer hash");
    let revoked: Option<String> =
        sqlx::query_scalar("SELECT revoked_at FROM mcp_grant WHERE token_hash = ?")
            .bind(hash)
            .fetch_one(storage.reader())
            .await
            .unwrap();
    revoked.is_none()
}

/// Saves the app's project's instructions through the route, as the settings
/// page does.
async fn save_instructions(app: &App, command: &str, body: &str) {
    let path = format!("/api/projects/{}/planner-instructions", app.project);
    let body = json!({ "command_id": command, "body": body });
    let (status, saved) = call(app, "PUT", &path, Some(body)).await;
    assert_eq!(status, 200, "{saved}");
}

async fn project_dir(app: &App) -> std::path::PathBuf {
    let context = shadows_core::Threads::turn_context_for_test(&app.storage, &app.thread)
        .await
        .unwrap();
    context.project_directory.expect("a project directory")
}

#[tokio::test]
async fn a_session_opens_with_shadows_mcp_instructions_and_the_pre_approval() {
    let l = listening_app().await;
    let r = report(&l.app).await;
    assert_locked(&r);

    assert_eq!(
        r["mcp"],
        json!({ "name": "shadows", "url": format!("{}/mcp", l.base) })
    );
    let grants = thread_grants(&l.app.storage).await;
    assert_eq!(grants.len(), 1, "one grant for the one adapter: {grants:?}");
    assert_eq!(
        r["bearer_hash"], grants[0].0,
        "the bearer is the live grant's"
    );
    assert_eq!(grants[0].1, None);
    let first_line = PROMPT.lines().next().unwrap();
    assert!(r["append"].as_str().unwrap().contains(first_line), "{r}");
    assert!(r["append"].as_str().unwrap().contains("vision_propose"));
    assert!(r["append"].as_str().unwrap().contains("map_propose"));
    assert!(r["append"].as_str().unwrap().contains("roadmap_propose"));
    assert!(r["append"].as_str().unwrap().contains("roadmap_approve"));
    assert!(
        r["append"]
            .as_str()
            .unwrap()
            .contains("Each part has exactly one folder")
    );
    assert!(!r["append"].as_str().unwrap().contains("contract.yaml"));
    assert!(
        r["append"]
            .as_str()
            .unwrap()
            .contains("Write only what the person's message asks for")
    );
    assert!(
        r["append"]
            .as_str()
            .unwrap()
            .contains("Write everything you store in Shadows in English")
    );
    assert_eq!(r["allowed"], json!(["mcp__shadows__*"]));

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_turn_edits_the_plan_through_mcp() {
    let l = listening_app().await;
    let started = reply(&l.app, r#"mcp draft_start {"title":"Login","goal":"g"}"#).await;
    let started: Value = serde_json::from_str(&started).expect(&started);
    let workflow = WorkflowId::from_literal(started["workflow_id"].as_str().unwrap());

    let edit = json!({ "workflow_id": workflow, "expected_revision": 0, "ops": [add(1)] });
    let edited = reply(&l.app, &format!("mcp plan_edit {edit}")).await;
    let edited: Value = serde_json::from_str(&edited).expect(&edited);
    assert_eq!(edited["revision"], 1);

    let plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&workflow)
        .await
        .unwrap();
    assert_eq!(plan.title, "Login");
    let numbers: Vec<u32> = plan.tasks.iter().map(|t| t.content.number).collect();
    assert_eq!(numbers, [1]);
    let edits: Vec<_> = events(&l.app, &l.app.thread)
        .await
        .into_iter()
        .filter(|e| e.0 == "WorkflowEdited")
        .collect();
    assert_eq!(edits.len(), 1);
    assert_eq!(
        (edits[0].1.as_str(), edits[0].2.as_str()),
        ("Thread", l.app.thread.as_str())
    );

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// Conversation B carries on a plan conversation A wrote, with its
/// reason; the versions name their own conversations.
#[tokio::test]
async fn a_second_conversation_carries_the_plan_on() {
    let l = listening_app().await;
    let started = reply(&l.app, r#"mcp draft_start {"title":"Login","goal":"g"}"#).await;
    let started: Value = serde_json::from_str(&started).expect(&started);
    let v1 = WorkflowId::from_literal(started["workflow_id"].as_str().unwrap());

    let edit = json!({ "workflow_id": v1, "expected_revision": 0, "ops": [add(1)] });
    let edited = reply(&l.app, &format!("mcp plan_edit {edit}")).await;
    let edited: Value = serde_json::from_str(&edited).expect(&edited);
    tie_to_part(&l.app, &v1).await;
    l.app
        .core
        .plans()
        .approve(
            "approve-a".into(),
            &v1,
            edited["revision"].as_i64().unwrap(),
        )
        .await
        .unwrap();

    let thread_b = shadows_core::Threads::create_planning_thread_for_test(
        &l.app.storage,
        &app::ctx("thread-b", "thread.create"),
        &l.app.project,
        "B",
        "claude-code",
        None,
    )
    .await
    .unwrap()
    .id;
    let listing = reply_on(&l.app, &thread_b, "mcp workflow_list {}").await;
    let listing: Value = serde_json::from_str(&listing).expect(&listing);
    assert_eq!(listing.as_array().unwrap().len(), 1, "{listing}");
    let plan_id = PlanId::from_literal(listing[0]["plan_id"].as_str().unwrap());

    let missing_reason = reply_on(
        &l.app,
        &thread_b,
        &format!("mcp draft_start {{\"plan_id\":\"{plan_id}\"}}"),
    )
    .await;
    assert!(
        missing_reason.to_lowercase().contains("reason"),
        "{missing_reason}"
    );

    let next = reply_on(
        &l.app,
        &thread_b,
        &format!("mcp draft_start {{\"plan_id\":\"{plan_id}\",\"reason\":\"split T1\"}}"),
    )
    .await;
    let next: Value = serde_json::from_str(&next).expect(&next);
    let v2 = WorkflowId::from_literal(next["workflow_id"].as_str().unwrap());
    let plan_b = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v2)
        .await
        .unwrap();
    assert!(matches!(
        &plan_b.written_by,
        WrittenBy::Planner { thread_id, model: Some(_), .. } if thread_id == &thread_b
    ));
    let plan_a = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&v1)
        .await
        .unwrap();
    assert!(matches!(
        &plan_a.written_by,
        WrittenBy::Planner { thread_id, .. } if thread_id == &l.app.thread
    ));

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A call missing workflow_id is told which plan identity to supply.
#[tokio::test]
async fn a_planner_without_a_workflow_id_is_told_to_list() {
    let l = listening_app().await;
    let response = reply(&l.app, "mcp workflow_get {}").await;
    assert!(response.contains("workflow_list"), "{response}");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn reopening_after_idle_issues_a_new_grant_and_revokes_the_old() {
    let l = listening_with(SessionsConfig {
        idle_after: Duration::from_millis(300),
        ..acp::test_config()
    })
    .await;
    let first = report(&l.app).await;
    let started = reply(&l.app, r#"mcp draft_start {"title":"Login","goal":"g"}"#).await;
    assert!(started.contains("workflow_id"), "{started}");

    for _ in 0..200 {
        if l.app.sessions.live_count().await == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(l.app.sessions.live_count().await, 0, "the idle close ran");
    assert!(
        !live(&l.app.storage, &first["bearer_hash"]).await,
        "the closed adapter's grant is revoked"
    );

    let second = report(&l.app).await;
    assert_eq!(second["how"], "resume");
    assert_locked(&second);
    assert_ne!(second["bearer_hash"], first["bearer_hash"]);
    assert!(live(&l.app.storage, &second["bearer_hash"]).await);
    let started: Value = serde_json::from_str(&started).expect(&started);
    let read = reply(
        &l.app,
        &format!(
            "mcp workflow_get {{\"workflow_id\":\"{}\"}}",
            started["workflow_id"].as_str().unwrap()
        ),
    )
    .await;
    let read: Value = serde_json::from_str(&read).expect(&read);
    assert_eq!(read["title"], "Login");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn restart_revokes_every_internal_grant() {
    let dir = tempfile::tempdir().unwrap();
    let l = listening_at(dir.path(), acp::test_config()).await;
    let held = report(&l.app).await["bearer_hash"].clone();
    let (project_grant, _) = issue_grant(&l.app, "project", &l.app.project, None).await;
    // A grant whose adapter died with its daemon: nothing closes it.
    issue_grant(&l.app, "thread", &l.app.project, Some(&l.app.thread)).await;

    shut_down_app(l.app).await;
    let storage = std::sync::Arc::new(Storage::open(&dir.path().join("s.sqlite3")).await.unwrap());
    assert!(
        !live(&storage, &held).await,
        "stopping closes every adapter"
    );
    let left: Vec<_> = thread_grants(&storage).await;
    assert_eq!(left.iter().filter(|g| g.1.is_none()).count(), 1, "{left:?}");

    drop(serve(
        &dir.path().join("s.sqlite3"),
        shadows_core::testing::tree_probe_path().to_str().unwrap(),
    ));
    let thread: Vec<_> = thread_grants(&storage).await;
    assert_eq!(thread.len(), 2);
    assert!(thread.iter().all(|g| g.1.is_some()), "{thread:?}");
    let revoked: Option<String> =
        sqlx::query_scalar("SELECT revoked_at FROM mcp_grant WHERE id = ?")
            .bind(project_grant.as_str())
            .fetch_one(storage.reader())
            .await
            .unwrap();
    assert_eq!(revoked, None, "a project grant is the person's");

    storage.close().await.unwrap();
}

/// `serve` (not the in-process app) wires the address it bound into every
/// session it opens: a turn on the real daemon calls its own `/mcp`.
#[tokio::test]
async fn the_daemon_opens_sessions_with_its_own_mcp_address() {
    let tmp = tempfile::tempdir().unwrap();
    let project_dir = tmp.path().join("project");
    std::fs::create_dir(&project_dir).unwrap();
    let daemon = serve(
        &tmp.path().join("s.sqlite3"),
        shadows_core::testing::fake_acp_path().to_str().unwrap(),
    );
    let http = reqwest::Client::new();
    let post = async |path: &str, body: Value| -> Value {
        let url = format!("{}{path}", daemon.base);
        let response = http.post(url).json(&body).send().await.unwrap();
        assert!(
            response.status().is_success(),
            "{path}: {}",
            response.status()
        );
        response.json().await.unwrap()
    };
    let dir = project_dir.to_string_lossy();
    let project = post(
        "/api/projects",
        json!({ "command_id": "p1", "slug": "demo", "name": "Demo", "directory": dir }),
    )
    .await;
    // Plan work needs an approved roadmap: seeded beside the daemon.
    let seeded = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let id = shadows_core::ProjectId::from_literal(project["id"].as_str().unwrap());
    shadows_core::AppCore::design_for_tests(seeded.clone())
        .seed_roadmap_for_tests(&id)
        .await
        .unwrap();
    let path = format!("/api/projects/{}/threads", project["id"].as_str().unwrap());
    let thread = post(&path, json!({ "command_id": "t1", "title": "T" })).await;
    let turns = format!("/api/threads/{}/turns", thread["id"].as_str().unwrap());
    let entries = format!(
        "{}/api/threads/{}/entries",
        daemon.base,
        thread["id"].as_str().unwrap()
    );
    let operations = format!(
        "{}/api/threads/{}/operations",
        daemon.base,
        thread["id"].as_str().unwrap()
    );
    let mut replies = Vec::new();
    for (n, prompt) in ["report", r#"mcp draft_start {"title":"Login","goal":"g"}"#]
        .iter()
        .enumerate()
    {
        let mut body = default_settings();
        body["command_id"] = json!(format!("c{n}"));
        body["prompt"] = json!(prompt);
        post(&turns, body).await;
        let reply = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let list: Vec<Value> = http
                    .get(&entries)
                    .send()
                    .await
                    .unwrap()
                    .json()
                    .await
                    .unwrap();
                let agent: Vec<&Value> = list
                    .iter()
                    .filter(|e| e["kind"] == "AgentMessage")
                    .collect();
                if agent.len() > n {
                    break agent[n]["body"].as_str().unwrap().to_string();
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("daemon turn did not produce an AgentMessage");
        replies.push(reply);
        // The reply is recorded before the turn's terminal transition, and
        // the next start is THREAD_BUSY until that transition commits: wait
        // for it, or under load the second POST races the first turn's end.
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let ops: Vec<Value> = http
                    .get(&operations)
                    .send()
                    .await
                    .unwrap()
                    .json()
                    .await
                    .unwrap();
                if ops
                    .iter()
                    .all(|op| !matches!(op["status_kind"].as_str(), Some("Pending" | "Running")))
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("daemon turn did not end");
    }
    let r: Value = serde_json::from_str(&replies[0]).unwrap();
    assert_eq!(r["mcp"]["url"], format!("{}/mcp", daemon.base));
    assert!(replies[1].contains("workflow_id"), "{}", replies[1]);

    seeded.close().await.unwrap();
}

#[tokio::test]
async fn changed_instructions_reach_the_next_turn_once_as_a_context_block() {
    let l = listening_app().await;
    let running = start_settled(&l.app, "wait-for-release").await;
    for _ in 0..200 {
        let op = shadows_core::Turns::get_operation_for_test(&l.app.storage, &running)
            .await
            .unwrap();
        if op.status_kind == "Running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let body = "Name every task in Arabic.";
    save_instructions(&l.app, "i1", body).await;
    std::fs::write(project_dir(&l.app).await.join("release"), "").unwrap();
    assert_eq!(
        wait_terminal(&l.app, &running).await.status_kind,
        "Completed"
    );

    let next = report(&l.app).await;
    let sent = blocks(&next);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert_eq!(sent[0], "report", "the person's text is first");
    assert!(sent[1].starts_with(CHANGED), "{}", sent[1]);
    assert!(sent[1].ends_with(&format!("\n\n{body}")), "{}", sent[1]);

    let after = report(&l.app).await;
    assert_eq!(blocks(&after).len(), 2, "sent once");
    assert!(blocks(&after)[1].starts_with(STAGE_IDEA));
    assert_eq!(after["bearer_hash"], next["bearer_hash"], "the grant stays");
    assert_eq!(
        (&next["resumes"], &after["resumes"]),
        (&json!(0), &json!(0)),
        "a change never resumes the session"
    );
    assert_eq!(thread_grants(&l.app.storage).await.len(), 1);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_thread_from_before_this_milestone_gets_shadows_instructions_once() {
    let l = listening_app().await;
    report(&l.app).await;
    // A turn record without versions, with a session created
    // without Shadows' instructions.
    sqlx::query(
        "UPDATE agent_invocation SET prompt_version = NULL,
            planner_instructions_version_id = NULL, standards_version = NULL",
    )
    .execute(l.app.storage.reader())
    .await
    .unwrap();
    l.app.sessions.terminate(&l.app.thread).await.unwrap();

    let next = report(&l.app).await;
    assert_eq!(next["how"], "resume");
    let sent = blocks(&next);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert_eq!(sent[0], "report");
    assert!(sent[1].starts_with(OURS), "{}", sent[1]);
    assert!(sent[1].contains(PROMPT.trim_end()));
    assert!(
        !sent[1].contains(CHANGED),
        "the project has no instructions"
    );

    assert_eq!(blocks(&report(&l.app).await).len(), 2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_new_threads_first_turn_has_planning_context_and_stage() {
    let l = listening_app().await;
    let body = "  Keep every task under a day.  ";
    save_instructions(&l.app, "i1", body).await;

    let first = report(&l.app).await;
    assert_eq!(blocks(&first).len(), 3);
    assert!(blocks(&first)[1].contains("Seeded part"));
    assert!(blocks(&first)[2].starts_with(STAGE_IDEA));
    let append = first["append"].as_str().unwrap();
    assert!(append.starts_with(PROMPT.trim_end()), "{append}");
    assert!(
        append.ends_with(&format!("\n\n## Project instructions\n\n{body}")),
        "{append}"
    );

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn instructions_saved_after_the_session_opened_reach_its_first_turn() {
    let l = listening_app().await;
    let path = format!("/api/threads/{}/session", l.app.thread);
    let (status, opened) = post(&l.app, &path, json!({})).await;
    assert_eq!(status, 200, "{opened}");
    let body = "Keep every task under a day.";
    save_instructions(&l.app, "i1", body).await;

    let first = report(&l.app).await;
    assert!(!first["append"].as_str().unwrap().contains(body));
    let sent = blocks(&first);
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert!(
        sent[1].starts_with(CHANGED) && sent[1].ends_with(body),
        "{sent:?}"
    );
    assert_eq!(blocks(&report(&l.app).await).len(), 2);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_forks_first_turn_gets_instruction_and_continue_plan_blocks() {
    let l = listening_app().await;
    let body = "Keep every task under a day.";
    save_instructions(&l.app, "i1", body).await;
    report(&l.app).await;
    let created = reply(&l.app, r#"mcp draft_start {"title":"Login","goal":"g"}"#).await;
    let created: Value = serde_json::from_str(&created).expect(&created);
    let workflow = WorkflowId::from_literal(created["workflow_id"].as_str().unwrap());
    let plan = shadows_core::AppCore::plans_for_tests(l.app.storage.clone())
        .get_plan_for_test(&workflow)
        .await
        .unwrap();
    let last = app::entries(&l.app).await.last().unwrap().id.to_string();
    let path = format!("/api/threads/{}/fork", l.app.thread);
    let (status, fork) = post(
        &l.app,
        &path,
        json!({ "command_id": "f1", "at_entry_id": last }),
    )
    .await;
    assert_eq!(status, 201, "{fork}");
    let fork = fork["id"].as_str().unwrap();

    let mut settings = default_settings();
    settings["plan"] = json!(plan.plan_id);
    let op = app::start_on(&l.app, fork, "report", settings).await;
    let done = wait_terminal(&l.app, &op).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    let first: Value = serde_json::from_str(&last_agent_entry_on(&l.app, fork).await.body).unwrap();
    assert_eq!(first["how"], "fork");
    assert_locked(&first);
    let sent = blocks(&first);
    assert_eq!(sent.len(), 5, "{sent:?}");
    assert!(
        sent[1].starts_with(OURS),
        "Shadows' instructions come first"
    );
    assert!(
        sent[1].contains(CHANGED) && sent[1].contains(body),
        "{}",
        sent[1]
    );
    assert_eq!(
        sent[3],
        format!(
            "[Shadows] The person opened this conversation to continue the plan \
             \"{}\" (plan_id {}, latest version workflow_id {}). Read it with \
             workflow_get before you plan.",
            plan.title, plan.plan_id, plan.id
        )
    );
    assert!(sent[2].contains("Seeded part"));
    assert!(sent[4].starts_with(STAGE_IDEA));

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_invocation_records_the_prompt_and_instructions_versions() {
    let l = listening_app().await;
    save_instructions(&l.app, "i1", "Plan small.").await;
    let current = l
        .app
        .core
        .instructions()
        .current(&l.app.project)
        .await
        .unwrap()
        .unwrap();
    report(&l.app).await;

    let recorded: (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT prompt_version, planner_instructions_version_id FROM agent_invocation",
    )
    .fetch_one(l.app.storage.reader())
    .await
    .unwrap();
    assert_eq!(
        recorded,
        (
            Some(shadows_core::testing::Harness::prompt_version().to_string()),
            Some(current.id)
        )
    );
    assert_eq!(shadows_core::testing::Harness::prompt_version().len(), 16);
    let versions =
        shadows_core::Turns::latest_invocation_versions_for_test(&l.app.storage, &l.app.thread)
            .await
            .unwrap()
            .unwrap();
    assert_eq!((versions.prompt, versions.instructions), recorded);
    assert_eq!(versions.standards, Some(3));
    assert_eq!(versions.additions, None);

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn context_skipped_by_a_command_reaches_the_next_turn() {
    let l = listening_app().await;
    report(&l.app).await;
    let body = "Name every task in Arabic.";
    save_instructions(&l.app, "i1", body).await;

    // The command goes alone, so the change it would have carried waits.
    let done = start_and_finish(&l.app, "/context", default_settings()).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");

    let next = report(&l.app).await;
    let sent = blocks(&next);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent[1].starts_with(CHANGED), "{}", sent[1]);
    assert!(sent[1].ends_with(&format!("\n\n{body}")), "{}", sent[1]);
    assert_eq!(blocks(&report(&l.app).await).len(), 2, "sent once");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn changes_skipped_by_two_commands_reach_the_next_turn_once_and_current() {
    let l = listening_app().await;
    report(&l.app).await;
    save_instructions(&l.app, "i1", "Name every task in Arabic.").await;
    let done = start_and_finish(&l.app, "/context", default_settings()).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    let body = "Name every task in French.";
    save_instructions(&l.app, "i2", body).await;
    let done = start_and_finish(&l.app, " /context", default_settings()).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");

    let next = report(&l.app).await;
    let sent = blocks(&next);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent[1].starts_with(CHANGED), "{}", sent[1]);
    assert_eq!(sent[1].matches(CHANGED).count(), 1, "{}", sent[1]);
    assert!(sent[1].ends_with(&format!("\n\n{body}")), "{}", sent[1]);
    assert!(!sent[1].contains("Arabic"), "the stale text: {}", sent[1]);
    assert_eq!(blocks(&report(&l.app).await).len(), 2, "sent once");

    l.app
        .core
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn workflow_get_summary_lists_tasks_without_their_content() {
    let l = listening_app().await;
    let workflow = plan::approved_v1(&l.app).await;
    let client = listening::thread_client(&l, &l.app.thread).await;
    let summary = listening::ok(
        &client,
        "workflow_get",
        json!({"workflow_id": workflow, "summary": true}),
    )
    .await;
    let tasks = summary["tasks"].as_array().unwrap();
    assert!(!tasks.is_empty(), "{summary}");
    for task in tasks {
        for key in ["contract", "steps", "goal", "phases"] {
            assert!(task.get(key).is_none(), "{key} in {task}");
        }
        assert!(task["acceptance"].is_u64(), "{task}");
        assert!(task["reads"].is_u64() && task["writes"].is_u64(), "{task}");
    }
    assert_eq!(summary["id"], json!(workflow));
    let full = listening::ok(&client, "workflow_get", json!({"workflow_id": workflow})).await;
    assert!(full["tasks"][0]["acceptance"].is_array(), "{full}");
    client.cancel().await.unwrap();
    shut_down_app(l.app).await;
}

/// T1 reads `reads` and writes `src/t1.rs`, added to a fresh draft over MCP: the edit's answer.
async fn edit_with_reads(
    l: &listening::Listening,
    reads: Value,
    also: Option<Value>,
) -> (Value, Value) {
    let draft = plan::draft(&l.app).await.workflow_id;
    let root = project_dir(&l.app).await;
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/here.md"), "here\n").unwrap();
    l.app
        .core
        .codebase()
        .refresh_inventory(shadows_core::Asker::Person(&l.app.project))
        .await
        .unwrap();
    let client = listening::thread_client(l, &l.app.thread).await;
    let mut ops = vec![json!({"op": "task_add", "task": {
        "number": 1, "title": "Reader", "goal": "Reads", "reads": reads,
        "writes": ["src/t1.rs"], "acceptance": [{"number": 1, "text": "It reads"}],
    }})];
    ops.extend(also);
    let args = json!({"workflow_id": draft, "expected_revision": 0, "ops": ops});
    let answer = listening::ok(&client, "plan_edit", args.clone()).await;
    client.cancel().await.unwrap();
    (args, answer)
}

#[tokio::test]
async fn a_missing_exact_read_warns_and_a_pattern_does_not() {
    let l = listening_app().await;
    let (args, answer) = edit_with_reads(
        &l,
        json!(["docs/missing.md", "docs/here.md", "docs/*.md"]),
        None,
    )
    .await;
    assert_eq!(
        answer["warnings"],
        json!([
            "T1 reads `docs/missing.md`, which is not in the project and no task of this plan \
             writes it"
        ]),
        "{answer}"
    );
    std::fs::write(project_dir(&l.app).await.join("docs/missing.md"), "added\n").unwrap();
    l.app
        .core
        .codebase()
        .refresh_inventory(shadows_core::Asker::Person(&l.app.project))
        .await
        .unwrap();
    let client = listening::thread_client(&l, &l.app.thread).await;
    let replay = listening::ok(&client, "plan_edit", args).await;
    assert_eq!(
        replay, answer,
        "a replay returns the warnings recorded at edit time"
    );
    client.cancel().await.unwrap();
    shut_down_app(l.app).await;
}

#[tokio::test]
async fn a_read_another_task_writes_does_not_warn() {
    let l = listening_app().await;
    let writer = json!({"op": "task_add", "task": {
        "number": 2, "title": "Writer", "goal": "Writes", "reads": [],
        "writes": ["gen/*.json"], "acceptance": [{"number": 1, "text": "It writes"}],
    }});
    let (_, answer) = edit_with_reads(&l, json!(["gen/out.json"]), Some(writer)).await;
    assert!(answer.get("warnings").is_none(), "{answer}");
    assert_eq!(answer["revision"], 1, "{answer}");
    shut_down_app(l.app).await;
}

fn executor_set(command: &str, workflow: &WorkflowId, tasks: Value, effort: &str) -> Value {
    json!({
        "command_id": command, "workflow_id": workflow, "task_numbers": tasks,
        "harness": "claude-code", "model": "fake-large", "effort": effort,
    })
}

#[tokio::test]
async fn task_executor_set_replays_by_command_id() {
    let l = listening_app().await;
    let workflow = plan::approved_v1(&l.app).await;
    let client = listening::thread_client(&l, &l.app.thread).await;
    let call = executor_set("choose-both", &workflow, json!([1, 2]), "low");
    let first = listening::ok(&client, "task_executor_set", call.clone()).await;
    let again = listening::ok(&client, "task_executor_set", call).await;
    assert_eq!(first.as_array().unwrap().len(), 2, "{first}");
    assert_eq!(again, first);
    let saves: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM run_executor_saves")
        .fetch_one(l.app.storage.reader())
        .await
        .unwrap();
    assert_eq!(saves, 1, "one saved set");
    client.cancel().await.unwrap();
    shut_down_app(l.app).await;
}

#[tokio::test]
async fn task_executor_set_with_another_choice_conflicts() {
    let l = listening_app().await;
    let workflow = plan::approved_v1(&l.app).await;
    let client = listening::thread_client(&l, &l.app.thread).await;
    listening::ok(
        &client,
        "task_executor_set",
        executor_set("choose", &workflow, json!([1, 2]), "low"),
    )
    .await;
    let refused = listening::refused(
        &client,
        "task_executor_set",
        executor_set("choose", &workflow, json!([1, 2]), "max"),
    )
    .await;
    assert!(refused.contains("command id"), "{refused}");
    client.cancel().await.unwrap();
    shut_down_app(l.app).await;
}
