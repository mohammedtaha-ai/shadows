use serde_json::{Value, json};
use shadows_core::testing::acp;
use std::path::Path;

#[path = "fixtures/app.rs"]
mod app;

async fn register(app: &app::App, root: &Path) -> String {
    let (status, project) = app::call(
        app,
        "POST",
        "/api/projects",
        Some(json!({
            "command_id": "register",
            "slug": "setup",
            "name": "Setup",
            "directory": root,
        })),
    )
    .await;
    assert_eq!(status, 200, "{project}");
    format!(
        "/api/projects/{}/agent-setup",
        project["id"].as_str().unwrap()
    )
}

async fn set(app: &app::App, uri: &str, command_id: &str, action: &str) -> (u16, Value) {
    app::call(
        app,
        "PUT",
        uri,
        Some(json!({ "command_id": command_id, "action": action })),
    )
    .await
}

#[tokio::test]
async fn registration_and_skip_leave_dot_claude_untouched() {
    let daemon = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let app = app::test_app_at(daemon.path()).await;
    let uri = register(&app, root.path()).await;
    let (status, body) = app::call(&app, "GET", &uri, None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({"status":"pending","path":".claude/agents/ui-ux.md"})
    );
    assert!(!root.path().join(".claude").exists());

    let (status, body) = set(&app, &uri, "skip", "skip").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "skipped");
    assert!(!root.path().join(".claude").exists());
    app::shut_down_app(app).await;

    let reopened = app::test_app_at(daemon.path()).await;
    let (_, body) = app::call(&reopened, "GET", &uri, None).await;
    assert_eq!(body["status"], "skipped");
    let (status, body) = set(&reopened, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "installed");
    assert!(root.path().join(".claude/agents/ui-ux.md").is_file());
    app::shut_down_app(reopened).await;
}

#[tokio::test]
async fn install_replays_and_preserves_an_existing_agent() {
    let app = app::test_app().await;
    let root = tempfile::tempdir().unwrap();
    let uri = register(&app, root.path()).await;
    let agent = root.path().join(".claude/agents/ui-ux.md");
    std::fs::create_dir_all(agent.parent().unwrap()).unwrap();
    std::fs::write(&agent, "my existing agent").unwrap();
    let (status, body) = set(&app, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "conflict");
    assert_eq!(
        std::fs::read_to_string(&agent).unwrap(),
        "my existing agent"
    );
    let (status, conflict) = set(&app, &uri, "install", "skip").await;
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["code"], "COMMAND_CONFLICT");

    std::fs::remove_file(&agent).unwrap();
    assert_eq!(set(&app, &uri, "install", "install").await, (200, body));
    assert!(!agent.exists());
    let (status, body) = set(&app, &uri, "retry", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "installed");
    let installed = std::fs::read(&agent).unwrap();
    assert_eq!(set(&app, &uri, "retry", "install").await, (200, body));
    assert_eq!(std::fs::read(&agent).unwrap(), installed);
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn an_earlier_shipped_agent_is_updated_only_on_request() {
    const EARLIER: &[u8] = include_bytes!("fixtures/ui-ux-earlier.md");
    const CURRENT: &[u8] = include_bytes!("../../core-projects/assets/ui-ux.md");
    let app = app::test_app().await;
    let root = tempfile::tempdir().unwrap();
    let uri = register(&app, root.path()).await;
    let agent = root.path().join(".claude/agents/ui-ux.md");
    std::fs::create_dir_all(agent.parent().unwrap()).unwrap();
    std::fs::write(&agent, EARLIER).unwrap();

    let (status, body) = set(&app, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "update_available");
    let (_, body) = app::call(&app, "GET", &uri, None).await;
    assert_eq!(body["status"], "update_available");
    assert_eq!(std::fs::read(&agent).unwrap(), EARLIER);

    let (status, body) = set(&app, &uri, "update", "update").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "installed");
    assert_eq!(std::fs::read(&agent).unwrap(), CURRENT);
    let (_, body) = app::call(&app, "GET", &uri, None).await;
    assert_eq!(body["status"], "installed");

    std::fs::write(&agent, "my edited agent").unwrap();
    let (status, body) = set(&app, &uri, "update-edited", "update").await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(std::fs::read_to_string(&agent).unwrap(), "my edited agent");
    let (_, body) = app::call(&app, "GET", &uri, None).await;
    assert_eq!(body["status"], "conflict");
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn a_redirected_claude_directory_is_left_untouched() {
    let app = app::test_app().await;
    let root = tempfile::tempdir().unwrap();
    let redirected = tempfile::tempdir().unwrap();
    let claude = root.path().join(".claude");
    #[cfg(unix)]
    std::os::unix::fs::symlink(redirected.path(), &claude).unwrap();
    #[cfg(windows)]
    {
        let output = std::process::Command::new("cmd")
            .current_dir(root.path())
            .args(["/D", "/C", "mklink", "/J", ".claude"])
            .arg(redirected.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(claude.is_dir());
    }
    let uri = register(&app, root.path()).await;
    let (status, body) = set(&app, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "conflict");
    assert!(redirected.path().read_dir().unwrap().next().is_none());
    app::shut_down_app(app).await;
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[tokio::test]
async fn installing_the_designer_leaves_git_status_clean() {
    let app = app::test_app().await;
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "-q"]);
    let uri = register(&app, root.path()).await;
    let (status, body) = set(&app, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "installed");
    assert!(root.path().join(".claude/agents/ui-ux.md").is_file());
    assert_eq!(git(root.path(), &["status", "--porcelain"]), "");
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn a_folder_initialised_after_install_commits_no_agent_file() {
    let app = app::test_app().await;
    let root = tempfile::tempdir().unwrap();
    let uri = register(&app, root.path()).await;
    let (status, body) = set(&app, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    git(root.path(), &["init", "-q"]);
    git(root.path(), &["add", "-A"]);
    assert_eq!(git(root.path(), &["diff", "--cached", "--name-only"]), "");
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn the_persons_agents_gitignore_is_kept() {
    let app = app::test_app().await;
    let root = tempfile::tempdir().unwrap();
    let uri = register(&app, root.path()).await;
    let ignore = root.path().join(".claude/agents/.gitignore");
    std::fs::create_dir_all(ignore.parent().unwrap()).unwrap();
    std::fs::write(&ignore, "notes.md\n").unwrap();
    let (status, body) = set(&app, &uri, "install", "install").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "installed");
    assert_eq!(std::fs::read_to_string(&ignore).unwrap(), "notes.md\n");
    app::shut_down_app(app).await;
}
