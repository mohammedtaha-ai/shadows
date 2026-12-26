//! The person's routes over works with folders of their own, and over where agents write. What a
//! command does to a repository is `core-workspaces`' to test.

use std::path::Path;

use serde_json::{Value, json};
use shadows_core::ProjectId;
use shadows_core::testing::EventCursor;
use shadows_core::workspaces::{WorkOwner, Workspace};

use crate::app;

use app::{App, call, fresh_command, shut_down_app, test_app_at};

fn git(folder: &Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Routes",
            "-c",
            "user.email=routes@example.invalid",
        ])
        .args(["-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

/// A project of its own beside the app's, whose folder also holds the daemon's data.
async fn repository(app: &App, folder: &Path) -> ProjectId {
    git(folder, &["init", "-q", "-b", "main"]);
    std::fs::write(folder.join("a.txt"), "one\n").unwrap();
    git(folder, &["add", "-A"]);
    git(folder, &["commit", "-q", "-m", "first"]);
    let projects = app.core.projects();
    let made = projects.create(fresh_command(), "repo", "Repo", folder.to_str().unwrap());
    made.await.unwrap().id
}

/// A finished work on `on`, which wrote `path`.
async fn work(app: &App, project: &ProjectId, path: &str, on: &[&Workspace]) -> Workspace {
    let works = app.core.workspaces();
    let (status, thread) = app::post(
        app,
        &format!("/api/projects/{project}/threads"),
        json!({"command_id": fresh_command(), "title": format!("Edit {path}")}),
    )
    .await;
    assert_eq!(status, 200, "{thread}");
    let thread_id = thread["id"].as_str().unwrap().to_owned();
    let on: Vec<_> = on.iter().map(|work| work.id.clone()).collect();
    let owner = WorkOwner::Thread { thread_id };
    let opened = works.open(project, &owner, &on);
    let work = opened.await.unwrap().workspace;
    let folder = Path::new(&work.folder);
    std::fs::write(folder.join(path), "written\n").unwrap();
    let made = works.keep_agent_work(&work.id, "Codex").await.unwrap();
    works.send_ready(&work.id, &made.unwrap()).await.unwrap()
}

/// Whether an open page of the project hears `kind`.
async fn told(app: &App, project: &ProjectId, kind: &str) -> bool {
    let events = app.core.events();
    let read = events.read_project_events_after(EventCursor(0), project, 100);
    read.await.unwrap().iter().any(|event| event.kind == kind)
}

/// Runs the production web bundle against our own transient server and Git repository.
#[tokio::test]
#[ignore = "browser acceptance: npm ci in web and Chrome (or ELON_BROWSER_CHANNEL=msedge)"]
async fn browser_reviews_files_and_takes_them_back_out() {
    let data = tempfile::tempdir().unwrap();
    let app = test_app_at(data.path()).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let port = 41497;
    let (_stop, shutdown) = tokio::sync::watch::channel(false);
    let router = shadows::cli::router(shadows_http::AppState {
        core: app.core.clone(),
        allowed_origins: vec![format!("http://127.0.0.1:{port}")],
        shutdown,
    });
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let workflow = crate::plan::approved_v1(&app).await;
    let folder = tempfile::tempdir().unwrap();
    let project = repository(&app, folder.path()).await;
    let ready = work(&app, &project, "b.txt", &[]).await;
    let fixture = json!({
        "origin":origin, "port":port, "project":app.project, "workflow":workflow,
        "repo":project, "work":ready.id, "folder":folder.path(),
    });
    let status = tokio::process::Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web"))
        .arg("scripts/acceptance.mjs")
        .env("SHADOWS_TEST_FIXTURE", fixture.to_string())
        .kill_on_drop(true)
        .status()
        .await
        .unwrap();
    assert!(status.success(), "browser acceptance failed: {status}");
    assert_eq!(
        std::fs::read(folder.path().join("a.txt")).unwrap(),
        b"one\n"
    );
    assert!(!folder.path().join("b.txt").exists());
    shut_down_app(app).await;
}

#[tokio::test]
async fn the_person_reviews_a_work_and_a_refusal_names_what_stands_on_it() {
    let (data, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let app = test_app_at(data.path()).await;
    let project = repository(&app, folder.path()).await;
    let one = work(&app, &project, "b.txt", &[]).await;
    let two = work(&app, &project, "c.txt", &[&one]).await;

    let (status, listed) = call(&app, "GET", &format!("/api/projects/{project}/works"), None).await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(listed[0]["id"], one.id.as_str());
    assert_eq!(listed[1]["stands_on"], json!([one.id]));
    let at = |rest: &str| format!("/api/works/{}{rest}", one.id);
    let (_, changes) = call(&app, "GET", &at("/changes"), None).await;
    let writers = json!([{ "kind": "agent", "name": "Codex" }]);
    assert_eq!(changes["files"][0]["path"], "b.txt", "{changes}");
    assert_eq!(changes["files"][0]["writers"], writers);
    let (_, differs) = call(&app, "GET", &at("/difference?path=b.txt"), None).await;
    assert_eq!(
        differs["hunks"][0]["lines"][0]["text"], "written",
        "{differs}"
    );
    assert_eq!(
        call(&app, "GET", &at("/difference?path=../x"), None)
            .await
            .0,
        422
    );

    let prepare = format!("/api/projects/{project}/works/prepare");
    let body = json!({ "works": [two.id] });
    let (status, prepared) = call(&app, "POST", &prepare, Some(body)).await;
    assert_eq!((status, prepared["kind"].as_str()), (200, Some("ready")));
    assert_eq!(prepared["prepared"]["takes"], json!([one.id, two.id]));
    let discard = format!(
        "/api/works/prepared/{}",
        prepared["prepared"]["id"].as_str().unwrap()
    );
    assert_eq!(call(&app, "DELETE", &discard, None).await.0, 204);

    let alone = json!({ "command_id": fresh_command() });
    let (status, refused) = call(&app, "POST", &at("/reject"), Some(alone)).await;
    assert_eq!(status, 409, "{refused}");
    assert_eq!(refused["code"], "stood_on");
    assert_eq!(refused["works"], json!([two.id]));
    let both = json!({ "command_id": fresh_command(), "include_dependents": true });
    let (status, rejected) = call(&app, "POST", &at("/reject"), Some(both)).await;
    assert_eq!(
        (status, &rejected["works"]),
        (200, &json!([one.id, two.id]))
    );

    let end = format!("/api/works/{}?command_id={}", two.id, fresh_command());
    let (status, deleted) = call(&app, "DELETE", &end, None).await;
    assert_eq!(
        (status, deleted["commits"].as_i64()),
        (200, Some(1)),
        "{deleted}"
    );
    assert!(told(&app, &project, "WorkspaceChanged").await);
    let nobody = "/api/works/00000000-0000-4000-8000-000000000000";
    assert_eq!(call(&app, "GET", nobody, None).await.0, 404);
    shut_down_app(app).await;
}

#[tokio::test]
async fn the_person_sets_where_agents_write_and_direct_only_for_one_work() {
    let folder = tempfile::tempdir().unwrap();
    let app = test_app_at(folder.path()).await;
    let at = |rest: &str| format!("/api/projects/{}/{rest}", app.project);
    let put = async |rest: &str, mut body: Value| {
        body["command_id"] = fresh_command().into();
        call(&app, "PUT", &at(rest), Some(body)).await
    };
    let (status, modes) = call(&app, "GET", &at("work-modes"), None).await;
    assert_eq!(status, 200, "{modes}");
    assert_eq!(modes["in_force"]["mode"], "isolated");
    assert_eq!(modes["set"], Value::Null);

    let limits = json!({ "max_files": 5, "max_lines": 100, "sensitive": ["infra/**"] });
    let (status, body) = put("work-policy", json!({ "policy": limits })).await;
    assert_eq!((status, &body["policy"]["kind"]), (200, &json!("set")));
    let (status, body) = put("work-copies", json!({ "copies": [".env"] })).await;
    assert_eq!((status, &body["copies"]), (200, &json!([".env"])));
    assert_eq!(
        put("work-copies", json!({ "copies": ["../.env"] })).await.0,
        422
    );
    let role = json!({ "role": "executor", "mode": "autonomous" });
    let (status, body) = put("work-modes", role).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["in_force"]["mode"], "isolated");
    assert_eq!(body["roles"][0]["in_force"]["mode"], "autonomous");
    let (status, body) = put("work-modes", json!({ "role": null, "mode": "direct" })).await;
    assert_eq!((status, &body["code"]), (409, &json!("direct_is_per_work")));

    let owner = json!({ "kind": "thread", "thread_id": "one" });
    let grant = json!({
        "command_id": fresh_command(), "owner": owner, "agent": "Codex",
        "paths": ["src/**"], "ends_at": null,
    });
    let (status, granted) = call(&app, "POST", &at("direct-grants"), Some(grant)).await;
    assert_eq!(status, 200, "{granted}");
    let (_, modes) = call(&app, "GET", &at("work-modes"), None).await;
    assert_eq!(modes["direct"], json!([granted]));
    let id = granted["id"].as_str().unwrap();
    let end = format!("/api/direct-grants/{id}?command_id={}", fresh_command());
    let (status, ended) = call(&app, "DELETE", &end, None).await;
    assert_eq!(status, 200, "{ended}");
    assert!(ended["ended_at"].is_string());
    let (_, modes) = call(&app, "GET", &at("work-modes"), None).await;
    assert_eq!(modes["direct"], json!([]));
    assert!(told(&app, &app.project, "WorkSettingsChanged").await);
    shut_down_app(app).await;
}
