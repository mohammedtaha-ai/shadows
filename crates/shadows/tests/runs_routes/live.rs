//! Task runs end to end over HTTP on signed-in Claude Code and Codex, with
//! the executor reaching Shadows' `/mcp` on a real port. CI skips these tests.
use super::*;
use shadows_agent::claude::ClaudeAdapter;
use shadows_agent::codex::CodexProgram;
use shadows_core::{OperationId, ThreadEntryKind, ThreadId};
use std::io::{BufRead, BufReader};
use std::sync::Arc;
use std::time::Duration;

const ADAPTER_VERSION: &str = "0.101.0";
const CLAUDE_VERSION: &str = "2.1.319";

/// The real adapter, started through a launcher that sets its environment;
/// the launcher stays in `dir`, which the test deletes.
struct LiveAdapter {
    adapter: Arc<ClaudeAdapter>,
    _dir: tempfile::TempDir,
}

/// The model picked on the subscription.
const SUBSCRIPTION_MODEL: &str = "sonnet";

#[tokio::test]
#[ignore = "live: Claude subscription"]
async fn live_a_claude_executors_usage_reads_from_its_transcript() {
    let live = subscription_adapter();
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on(tmp.path(), live.adapter.clone()).await;
    live_usage(&l.app, "claude-code", SUBSCRIPTION_MODEL).await;
    l.app
        .core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "live: Codex signed in"]
async fn live_a_codex_executors_usage_reads_from_its_rollout() {
    let home = PathBuf::from(
        std::env::var_os("SHADOWS_LIVE_CODEX_HOME")
            .expect("set SHADOWS_LIVE_CODEX_HOME to the dedicated, signed-in Codex home"),
    );
    let executable = std::env::var_os("SHADOWS_LIVE_CODEX_EXE")
        .expect("set SHADOWS_LIVE_CODEX_EXE to the installed Codex executable");
    let model = std::env::var("SHADOWS_LIVE_CODEX_MODEL")
        .expect("set SHADOWS_LIVE_CODEX_MODEL to an offered Codex model");
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on_with(
        tmp.path(),
        acp::fake_adapter(),
        shadows_core::testing::SessionsConfig {
            codex: Some(Arc::new(CodexProgram::new(executable.into(), home.clone()))),
            // A cold catalog refresh can outlast the default fixture timeout.
            setup_wait: Duration::from_secs(120),
            ..acp::test_config()
        },
    )
    .await;
    let (usage, thread) = live_usage(&l.app, "codex", &model).await;
    assert_eq!(
        l.app.core.turns().operations(&thread).await.unwrap().len(),
        1
    );
    let session = l
        .app
        .core
        .threads()
        .harness_session_id(&thread)
        .await
        .unwrap()
        .unwrap();
    let tokens = &usage["spent"]["tokens"];
    let spent = ["input", "cache_read", "output"]
        .into_iter()
        .map(|key| tokens[key].as_u64().unwrap())
        .sum::<u64>();
    let (expected, calls) = tokio::task::spawn_blocking(move || rollout_usage(&home, &session))
        .await
        .unwrap();
    assert_eq!(spent, expected);
    assert!(calls > 0);
    assert_eq!(usage["spent"]["tool_calls"], calls);
    l.app
        .core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

async fn live_usage(app: &App, harness: &str, model: &str) -> (Value, ThreadId) {
    repository(&folder(app).await);
    let workflow = approved_task(app, harness).await;
    app.core
        .runs()
        .choose_executor_for_test(&workflow, 1, harness, model, None)
        .await
        .unwrap();
    let (status, attempt) = post(
        app,
        &format!("{}/1/attempts", tasks(&workflow)),
        json!({"command_id":"live-usage"}),
    )
    .await;
    assert_eq!(status, 201, "{attempt}");
    assert_eq!(attempt["state"], "running", "{attempt}");
    let thread: ThreadId = serde_json::from_value(attempt["thread_id"].clone()).unwrap();
    let operation: OperationId = serde_json::from_value(attempt["operation_id"].clone()).unwrap();
    let path = format!("/api/workflows/{workflow}/versions/1/usage");
    let mut saw_partial = false;
    let result = tokio::time::timeout(Duration::from_secs(180), async {
        loop {
            let recorded = app
                .core
                .threads()
                .harness_session_id(&thread)
                .await
                .unwrap();
            let (status, usage) = call(app, "GET", &path, None).await;
            assert_eq!(status, 200, "{usage}");
            let read = &usage["tasks"][0]["attempts"][0];
            if recorded.is_none()
                && read["partial"] == true
                && read["spent"]["tokens"]["output"]
                    .as_u64()
                    .is_some_and(|v| v > 0)
            {
                saw_partial = true;
            }
            if recorded.is_some() && read["work_seconds"].is_u64() && read["partial"] == false {
                break read.clone();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the executor turn never finished");
    assert!(
        saw_partial,
        "no token spend was visible during the first turn"
    );
    assert!(
        result["spent"]["tokens"]["output"]
            .as_u64()
            .is_some_and(|v| v > 0),
        "{result}"
    );
    let tools = app
        .core
        .threads()
        .entries(&thread)
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| {
            entry.kind == ThreadEntryKind::ToolCall
                && entry.operation_id.as_deref() == Some(operation.as_str())
        })
        .count();
    assert!(tools > 0);
    // Codex can discover tools locally without creating a visible command
    // card, or run several commands in one exec. Check its rollout above.
    if harness == "claude-code" {
        assert_eq!(result["spent"]["tool_calls"], tools);
    }
    (result, thread)
}

fn rollout_usage(home: &Path, session: &str) -> (u64, usize) {
    let dirs = |root: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect()
    };
    let suffix = format!("-{session}.jsonl");
    let file = dirs(&home.join("sessions"))
        .iter()
        .flat_map(|year| dirs(year))
        .flat_map(|month| dirs(&month))
        .flat_map(|day| std::fs::read_dir(day).unwrap())
        .filter_map(Result::ok)
        .find(|entry| entry.file_name().to_string_lossy().ends_with(&suffix))
        .unwrap();
    let mut last = None;
    let mut calls = std::collections::HashSet::new();
    for line in BufReader::new(std::fs::File::open(file.path()).unwrap()).lines() {
        let value: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if value["type"] == "response_item"
            && matches!(
                value["payload"]["type"].as_str(),
                Some("function_call" | "custom_tool_call" | "tool_search_call")
            )
        {
            let id = value["payload"]["call_id"].as_str().expect("tool call id");
            calls.insert(id.to_owned());
        }
        let total = &value["payload"]["info"]["total_token_usage"];
        if let (Some(input), Some(output)) = (
            total["input_tokens"].as_u64(),
            total["output_tokens"].as_u64(),
        ) {
            last = Some(input + output);
        }
    }
    (
        last.expect("the only turn has a final token count"),
        calls.len(),
    )
}

/// The real adapter on the person's signed-in Claude Code, with no provider
/// override: `auto`'s safety check runs on Anthropic's server, which MiniMax
/// does not pass through, so there `auto` refuses every `Bash` call. The
/// launcher hands the adapter this process's environment, without any
/// `ANTHROPIC_` name or `CLAUDE_CONFIG_DIR`, so Claude Code reads its own
/// sign-in from the user's home.
fn subscription_adapter() -> LiveAdapter {
    let env = std::env::vars()
        .filter(|(name, _)| {
            !name.starts_with("ANTHROPIC_")
                && !name.starts_with("API_KEY_")
                && name != "CLAUDE_CONFIG_DIR"
        })
        .collect();
    launched(tempfile::tempdir().unwrap(), env)
}

/// The pinned adapter run by a launcher in `dir` that first sets `env`.
fn launched(dir: tempfile::TempDir, env: Vec<(String, String)>) -> LiveAdapter {
    let env: serde_json::Map<String, Value> = env
        .into_iter()
        .map(|(name, value)| (name, Value::from(value)))
        .collect();
    std::fs::write(dir.path().join("env.json"), Value::Object(env).to_string()).unwrap();
    let pinned = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../harness/claude/node_modules/@agentclientprotocol")
        .join("claude-agent-acp/dist/index.js");
    let pinned = std::fs::canonicalize(pinned).unwrap();
    let launcher = dir.path().join("launch.mjs");
    std::fs::write(
        &launcher,
        format!(
            "import {{ readFileSync }} from 'node:fs';\n\
             import {{ pathToFileURL }} from 'node:url';\n\
             const env = JSON.parse(readFileSync(new URL('./env.json', import.meta.url)));\n\
             Object.assign(process.env, env);\n\
             await import(pathToFileURL({}).href);\n",
            Value::from(pinned.to_string_lossy().into_owned())
        ),
    )
    .unwrap();
    let adapter = ClaudeAdapter::new(
        std::env::var_os("SHADOWS_NODE_PATH")
            .expect("set SHADOWS_NODE_PATH for live tests")
            .into(),
        launcher,
        std::env::var_os("SHADOWS_HARNESS_PATH")
            .expect("set SHADOWS_HARNESS_PATH for live tests")
            .into(),
        ADAPTER_VERSION.into(),
        CLAUDE_VERSION.into(),
    );
    LiveAdapter {
        adapter: Arc::new(adapter),
        _dir: dir,
    }
}

/// An approved v1 whose one task says what to do. Only `task_context` carries
/// it to the executor: the first prompt is the production one, naming T1 alone.
async fn approved_task(app: &App, harness: &str) -> WorkflowId {
    let v1 = plan::draft(app).await.workflow_id;
    let mut t1 = plan::task(1, "Add t1");
    t1.reads.clear(); // The empty fixture contains no docs/t1.md.
    t1.goal = "Create src/t1.rs containing `pub fn t1() {}` with an available edit tool. \
               Nothing else is part of this task."
        .into();
    plan::edit(app, &v1, 0, &[shadows_core::PlanOp::TaskAdd { task: t1 }]).await;
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .approve_plan_for_test(&app::ctx("approve-1", "PlanApprove"), &v1, 1)
        .await
        .unwrap();
    shadows_core::testing::allow_direct_for(
        &app.core,
        &app.project,
        (&v1, 1, 1),
        harness,
        "src/t1.rs",
    )
    .await;
    v1
}

/// Start over HTTP with the production first prompt and instructions; the
/// executor reads its task through `task_context` naming no plan version,
/// writes, commits its own file with git, and reports the commit through
/// `task_report` over the real `/mcp`. The accepted attempt holds the sha and
/// the report; the commit holds only the task's path, and the person's file
/// outside it stays untracked. The Diff route reads it.
#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn live_an_executor_commits_its_own_work_and_reports_it() {
    let live = subscription_adapter();
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on(tmp.path(), live.adapter.clone()).await;
    let app = &l.app;
    let root = folder(app).await;
    repository(&root);
    let v1 = approved_task(app, "claude-code").await;
    app.core
        .runs()
        .choose_executor_for_test(&v1, 1, "claude-code", SUBSCRIPTION_MODEL, None)
        .await
        .unwrap();
    // The person's own change outside the task's writes.
    std::fs::write(root.join("notes.txt"), "x\n").unwrap();
    let path = format!("{}/1/attempts", tasks(&v1));
    let (status, attempt) = post(app, &path, json!({ "command_id": "live-1" })).await;
    assert_eq!(status, 201, "{attempt}");
    assert_eq!(attempt["state"], "running", "{attempt}");
    let id = attempt["id"].as_str().unwrap().to_string();
    let mut last = Value::Null;
    for _ in 0..1800 {
        let (_, t1) = call(app, "GET", &format!("{}/1", tasks(&v1)), None).await;
        last = t1["latest"].clone();
        if last["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("live attempt: {last}");
    assert_eq!(last["state"], "committed", "{last}");
    let commit = last["commit"].as_str().unwrap();
    let names = git(&root, &["show", "--name-only", "--format=", commit]);
    assert_eq!(names.trim(), "src/t1.rs", "{names}");
    // Only the task, read through task_context, named this content.
    let written = git(&root, &["show", &format!("{commit}:src/t1.rs")]);
    assert!(written.contains("pub fn t1"), "{written}");
    let report = last["report"].as_str().unwrap_or_default();
    assert!(!report.trim().is_empty(), "{last}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]).trim(), commit);
    let status = git(&root, &["status", "--porcelain", "-uall"]);
    println!("git status: {status:?}");
    assert!(status.contains("?? notes.txt"), "{status}");
    assert!(!status.contains("src/t1.rs"), "{status}");
    let (code, diff) = call(app, "GET", &format!("/api/attempts/{id}/diff"), None).await;
    assert_eq!(code, 200);
    assert_eq!(diff[0]["path"], "src/t1.rs", "{diff}");
    assert_eq!(diff[0]["added"], 1, "{diff}");
    app.core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A task whose goal names no function, and whose contract does: the executor
/// reads the contract through `task_context` and builds the function it names,
/// with its signature, committing only that file.
#[tokio::test]
#[ignore = "live: needs the signed-in Claude Code subscription"]
async fn live_an_executor_builds_the_function_its_contract_names() {
    let live = subscription_adapter();
    let tmp = tempfile::tempdir().unwrap();
    let l = listening::listening_on(tmp.path(), live.adapter.clone()).await;
    let app = &l.app;
    let root = folder(app).await;
    repository(&root);
    let v1 = plan::draft(app).await.workflow_id;
    let mut t1 = plan::task(1, "Cart total");
    t1.goal = "Add the cart total.".into();
    t1.writes = vec!["src/**".into()];
    t1.contract = Some(
        serde_json::from_value(json!({
            "files": [{ "path": "src/cart.rs", "action": "create", "purpose": "The cart's total" }],
            "symbols": [{ "id": "s1", "path": "src/cart.rs", "kind": "function",
                "name": "cart_total_cents",
                "inputs": [{ "name": "prices", "type_name": "&[u32]",
                             "meaning": "Item prices in cents" }],
                "returns": { "type_name": "u32", "meaning": "Their sum" },
                "behavior": ["Returns the sum of prices", "Returns 0 for an empty slice"] }]
        }))
        .unwrap(),
    );
    plan::edit(app, &v1, 0, &[shadows_core::PlanOp::TaskAdd { task: t1 }]).await;
    shadows_core::AppCore::plans_for_tests(app.storage.clone())
        .approve_plan_for_test(&app::ctx("approve-cart", "PlanApprove"), &v1, 1)
        .await
        .unwrap();
    shadows_core::testing::allow_direct(&app.core, &app.project, (&v1, 1, 1)).await;
    app.core
        .runs()
        .choose_executor_for_test(&v1, 1, "claude-code", SUBSCRIPTION_MODEL, None)
        .await
        .unwrap();
    let path = format!("{}/1/attempts", tasks(&v1));
    let (status, attempt) = post(app, &path, json!({ "command_id": "live-cart" })).await;
    assert_eq!(status, 201, "{attempt}");
    let mut last = Value::Null;
    for _ in 0..1800 {
        let (_, t1) = call(app, "GET", &format!("{}/1", tasks(&v1)), None).await;
        last = t1["latest"].clone();
        if last["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("live attempt: {last}");
    assert_eq!(last["state"], "committed", "{last}");
    let commit = last["commit"].as_str().unwrap();
    let names = git(&root, &["show", "--name-only", "--format=", commit]);
    assert_eq!(names.trim(), "src/cart.rs", "{names}");
    // The goal names no function: only the contract, read through task_context, did.
    let written = git(&root, &["show", &format!("{commit}:src/cart.rs")]);
    assert!(written.contains("fn cart_total_cents"), "{written}");
    assert!(
        written.contains("&[u32]") && written.contains("u32"),
        "{written}"
    );
    app.core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
