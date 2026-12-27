//! The Planner on the real Claude adapter, against MiniMax or the person's
//! signed-in Claude Code subscription, reaching Shadows' `/mcp` on a real port.
//! CI skips these; run one with `API_KEY_MINIMAX` set (or signed in, for a
//! `subscription` test) and `-- --ignored --test-threads=1`.

use shadows_core::ThreadEntryKind;

use crate::app;
use crate::listening;
use crate::live;
use crate::plan;

/// The Planner lists the project's real files with `project_files` and
/// names the PHP files the folder holds.
#[tokio::test]
#[ignore = "live: needs API_KEY_MINIMAX"]
async fn live_the_planner_lists_the_real_files() {
    lists_files(live::live_adapter(), live::PICKED).await;
}

#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn subscription_lists_the_real_files() {
    lists_files(live::subscription_adapter(), live::SUBSCRIPTION_MODEL).await;
}

async fn lists_files(live: live::LiveAdapter, model: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on(tmp.path(), live.adapter.clone()).await;
    let project = l.app.core.projects().get(&l.app.project).await.unwrap();
    let root = std::path::PathBuf::from(project.directory.unwrap());
    std::fs::write(root.join("composer.json"), r#"{"name":"acme/shop"}"#).unwrap();
    std::fs::create_dir_all(root.join("app/Models")).unwrap();
    std::fs::create_dir_all(root.join("routes")).unwrap();
    std::fs::write(root.join("app/Models/Customer.php"), "<?php").unwrap();
    std::fs::write(root.join("routes/web.php"), "<?php").unwrap();
    // This fixture creates files after the project opens and runs without
    // the daemon's watcher. Wait for a real scan before asking for paths.
    let path = format!("/api/projects/{}/code/refresh", l.app.project);
    let (status, scan) = app::call(&l.app, "POST", &path, None).await;
    assert_eq!(
        (status, scan["state"].as_str()),
        (200, Some("ready")),
        "{scan}"
    );
    let done = live::planner_turn_on(
        &l.app,
        "live-files",
        "List this project's files with project_files, entering the folders it shows, \
         and answer with the paths of its PHP files only.",
        model,
    )
    .await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    let entries = app::entries(&l.app).await;
    let called = entries
        .iter()
        .any(|e| e.kind == ThreadEntryKind::ToolCall && format!("{e:?}").contains("project_files"));
    assert!(called, "project_files was not called: {entries:?}");
    let reply = app::last_agent_entry(&l.app).await.body;
    println!("live files reply: {reply}");
    assert!(reply.contains("app/Models/Customer.php"), "{reply}");
    assert!(reply.contains("routes/web.php"), "{reply}");
}

/// A conversation whose recorded Claude session Claude Code does not hold
/// (it deletes old transcripts) opens a new session in its place instead of
/// failing, records it as the thread's session, journals the forget, and its
/// next turn completes on the new session with the planning context heard.
#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn live_an_expired_claude_session_is_replaced_by_a_new_one() {
    let live = live::subscription_adapter();
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on(tmp.path(), live.adapter.clone()).await;
    let app = &l.app;
    // A well-formed id no Claude Code install has a transcript for.
    let gone = "5c0e8f2a-9d41-4b7e-8a63-0d2f1e7b9c44";
    shadows_core::Threads::record_harness_session_for_test(&app.storage, &app.thread, gone)
        .await
        .unwrap();
    let recorded = || async {
        shadows_core::Threads::turn_context_for_test(&app.storage, &app.thread)
            .await
            .unwrap()
            .harness_session_id
            .unwrap()
    };
    app.core.harness().open_session(&app.thread).await.unwrap();
    let renewed = recorded().await;
    assert_ne!(renewed, gone);
    let done = live::planner_turn_on(
        app,
        "live-renewed",
        "Answer with the single word: ready.",
        live::SUBSCRIPTION_MODEL,
    )
    .await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    assert_eq!(recorded().await, renewed);
    let listed = serde_json::to_value(&done).unwrap();
    assert_eq!(
        listed["invocation"]["planning_context"], "heard",
        "{listed}"
    );
    let mut sub = app::subscribe_from(app, &app.thread, 0).await;
    let frames = app::frames_until(&mut sub, |event, _| event == "caught-up").await;
    let forgot = format!("{frames:?}");
    assert!(
        forgot.contains("PlannerContextForgotten") && forgot.contains("session_expired"),
        "{forgot}"
    );
}

/// The Planner writes a task's contract with plan_edit: the file, the
/// function's inputs and return type, and its behavior as sentences, not code.
#[tokio::test]
#[ignore = "live: needs API_KEY_MINIMAX"]
async fn live_the_planner_writes_a_contract_without_a_function_body() {
    writes_contract(live::live_adapter(), live::PICKED).await;
}

#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn subscription_writes_a_contract_without_a_function_body() {
    writes_contract(live::subscription_adapter(), live::SUBSCRIPTION_MODEL).await;
}

async fn writes_contract(live: live::LiveAdapter, model: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on(tmp.path(), live.adapter.clone()).await;
    let workflow = plan::draft(&l.app).await.workflow_id;
    let prompt = format!(
        "Edit the draft plan {workflow} (it is at revision 0). Add task T1, 'Cart total': it \
         creates src/cart.rs with one function, cart_total_cents, which takes the item prices in \
         cents and returns their sum. Its one acceptance item: an empty cart totals 0. Write it \
         with plan_edit, with its contract."
    );
    let done = live::planner_turn_on(&l.app, "live-contract", &prompt, model).await;
    assert_eq!(done.status_kind, "Completed", "{done:?}");
    let (_, read) = app::call(&l.app, "GET", &format!("/api/workflows/{workflow}"), None).await;
    let contract = &read["tasks"][0]["contract"];
    println!("live contract: {contract}");
    assert_eq!(contract["files"][0]["path"], "src/cart.rs", "{read}");
    let symbol = &contract["symbols"][0];
    assert_eq!(symbol["name"], "cart_total_cents");
    assert!(!symbol["inputs"].as_array().unwrap().is_empty());
    assert!(
        symbol["returns"]["type_name"]
            .as_str()
            .is_some_and(|t| !t.is_empty())
    );
    let behavior = symbol["behavior"].as_array().unwrap();
    assert!(!behavior.is_empty());
    // Sentences, not code.
    assert!(
        behavior
            .iter()
            .all(|line| !line.as_str().unwrap().contains('{')),
        "{behavior:?}"
    );
}
