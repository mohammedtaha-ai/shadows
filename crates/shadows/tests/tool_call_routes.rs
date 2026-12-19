//! Reading one tool call from its CLI transcript, through the real router, for
//! a planning thread and for an attempt. The transcript is a Codex rollout
//! fixture under the daemon's own Codex home.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use shadows_core::testing::acp;

#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/plan.rs"]
mod plan;

use app::{App, call, post};

const SESSION: &str = "f13d7034-6585-4438-a15f-4969497e6752";
const ROLLOUT: &str = include_str!("../../shadows-agent/tests/fixtures/tool_call/codex.jsonl");

fn git(root: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// An app on a Codex home holding one rollout, in a git project, with no
/// adapter to open.
async fn tool_app() -> App {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("codex-home");
    let day = home.join("sessions/2026/12/13");
    std::fs::create_dir_all(&day).unwrap();
    std::fs::write(
        day.join(format!("rollout-2026-12-13-{SESSION}.jsonl")),
        ROLLOUT,
    )
    .unwrap();
    let mut config = acp::test_config();
    config.codex = Some(Arc::new(shadows_agent::codex::CodexProgram::new(
        "unused".into(),
        home,
    )));
    let missing = acp::adapter_at(PathBuf::from("no-such-adapter"));
    app::test_app_on(tmp.path(), config, acp::MCP_URL, missing)
        .await
        .owning(tmp)
}

async fn on_codex_session(app: &App, thread: &str) {
    sqlx::query("UPDATE planning_thread SET harness_kind='codex',harness_session_id=? WHERE id=?")
        .bind(SESSION)
        .bind(thread)
        .execute(app.storage.reader())
        .await
        .unwrap();
}

fn mcp_detail() -> Value {
    let input =
        serde_json::to_string_pretty(&json!({"workflow_id": "wf-1", "summary": true})).unwrap();
    json!({
        "available": true,
        "input": input,
        "output": "{\"id\":\"wf-1\"}\nsecond part",
        "input_truncated": false,
        "output_truncated": false,
    })
}

fn unavailable() -> Value {
    json!({
        "available": false,
        "input": null,
        "output": null,
        "input_truncated": false,
        "output_truncated": false,
    })
}

#[tokio::test]
async fn a_threads_tool_call_is_read_from_its_transcript() {
    let app = tool_app().await;
    let thread = app.thread.to_string();
    let path = format!("/api/threads/{thread}/tools/exec-mcp");
    let (status, before) = call(&app, "GET", &path, None).await;
    assert_eq!((status, before), (200, unavailable()), "no session yet");

    on_codex_session(&app, &thread).await;
    let (status, read) = call(&app, "GET", &path, None).await;
    assert_eq!((status, read), (200, mcp_detail()));
    let (status, missing) = call(
        &app,
        "GET",
        &format!("/api/threads/{thread}/tools/exec-none"),
        None,
    )
    .await;
    assert_eq!((status, missing), (200, unavailable()));
    let (status, _) = call(&app, "GET", "/api/threads/nope/tools/exec-mcp", None).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn an_attempts_tool_call_is_read_from_its_executors_transcript() {
    let app = tool_app().await;
    let project = app.core.projects().get(&app.project).await.unwrap();
    let root = PathBuf::from(project.directory.unwrap());
    git(&root, &["init", "-q"]);
    git(&root, &["config", "user.email", "routes@example.invalid"]);
    git(&root, &["config", "user.name", "Routes"]);
    std::fs::write(root.join(".gitignore"), "*.sqlite3*\n").unwrap();
    git(&root, &["add", ".gitignore"]);
    git(&root, &["commit", "-q", "-m", "start"]);
    let v1 = plan::approved_v1(&app).await;
    app.core
        .runs()
        .choose_executor_for_test(&v1, 1, "claude-code", "fake-small", Some("high"))
        .await
        .unwrap();
    let path = format!("/api/workflows/{v1}/versions/1/tasks/1/attempts");
    let (status, attempt) = post(&app, &path, json!({ "command_id": "s1" })).await;
    assert_eq!(status, 201, "{attempt}");
    let id = attempt["id"].as_str().unwrap();
    let path = format!("/api/attempts/{id}/tools/exec-command");
    let (status, before) = call(&app, "GET", &path, None).await;
    assert_eq!((status, before), (200, unavailable()), "no session yet");

    on_codex_session(&app, attempt["thread_id"].as_str().unwrap()).await;
    sqlx::query("UPDATE run_attempts SET harness='codex' WHERE id=?")
        .bind(id)
        .execute(app.storage.reader())
        .await
        .unwrap();
    let (status, read) = call(&app, "GET", &path, None).await;
    assert_eq!(
        (status, read),
        (
            200,
            json!({
                "available": true,
                "input": "docker compose config --quiet",
                "output": "unknown flag: --env-file\n",
                "input_truncated": false,
                "output_truncated": false,
            })
        )
    );
    let (status, _) = call(&app, "GET", "/api/attempts/nope/tools/exec-command", None).await;
    assert_eq!(status, 404);
}
