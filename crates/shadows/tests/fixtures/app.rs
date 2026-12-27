//! Shared apparatus: a whole daemon in-process — storage, runtime, sessions on
//! `fake_acp`, and the real router driven with `oneshot` — with one project and
//! one thread already created. Include beside `shadows_core::testing::acp`:
//!
//! ```ignore
//! use shadows_core::testing::acp;
//! #[path = "fixtures/app.rs"] mod app;
//! ```

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::Request;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use shadows::cli::router;
use shadows_agent::events::HarnessEvent;
use shadows_agent::policy;
use shadows_core::UiSignal;
use shadows_core::testing::CommandContext;
use shadows_core::testing::LiveHandles;
use shadows_core::testing::ProjectDirectory;
use shadows_core::testing::Runtime;
use shadows_core::testing::Storage;
use shadows_core::testing::{Harness, SessionsConfig};
use shadows_core::{AppCore, CoreParts};
use shadows_core::{Operation, OperationId};
use shadows_core::{PartId, ProjectId};
use shadows_core::{ThreadEntry, ThreadEntryKind, ThreadId};
use shadows_http::AppState;
use tower::ServiceExt;

use shadows_core::testing::acp;

pub type Bus = tokio::sync::broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>;

pub struct App {
    pub runtime: Arc<Runtime>,
    pub storage: Arc<Storage>,
    pub handles: Arc<LiveHandles>,
    pub sessions: Arc<Harness>,
    pub bus: Bus,
    /// The live-only signals `plan_show` sends.
    pub ui: tokio::sync::broadcast::Sender<UiSignal>,
    /// The application the router is built from, on the same `Arc`s as above.
    pub core: Arc<AppCore>,
    pub router: Router,
    pub project: ProjectId,
    /// The part the project's seeded roadmap answers, which plans tie to; `None` for an app made by
    /// `test_app_unseeded`.
    pub part: Option<PartId>,
    pub thread: ThreadId,
    // Held: a dropped sender reads as a stopping daemon.
    _stopping: tokio::sync::watch::Sender<bool>,
    /// `None` when the test owns the directory (`test_app_at`).
    _tmp: Option<tempfile::TempDir>,
}

pub fn ctx(id: &str, kind: &str) -> CommandContext {
    CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: id.into(),
        command_kind: kind.into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint(kind, &json!({ "id": id })),
    }
}

pub async fn test_app() -> App {
    let tmp = tempfile::tempdir().unwrap();
    test_app_at(tmp.path()).await.owning(tmp)
}

impl App {
    /// The app, keeping `tmp` (its directory) until it is dropped.
    pub fn owning(mut self, tmp: tempfile::TempDir) -> Self {
        self._tmp = Some(tmp);
        self
    }
}

/// A daemon on the database in `dir`. Called twice on one directory, the
/// second is the first one restarted: the project and thread are found again,
/// not created twice.
pub async fn test_app_at(dir: &Path) -> App {
    test_app_with(dir, acp::test_config(), acp::MCP_URL).await
}

/// As `test_app_at`, with the sessions' own configuration and the `/mcp` URL
/// the daemon reports. Its project is at the plans stage: plan work needs an
/// approved roadmap, so the roadmap is seeded with one part.
pub async fn test_app_with(dir: &Path, config: SessionsConfig, mcp_url: &str) -> App {
    assemble(dir, config, mcp_url, true).await
}

/// As `test_app`, with the project at its start: no map and no roadmap, for
/// the tests that walk the vision and map stages themselves.
pub async fn test_app_unseeded() -> App {
    let tmp = tempfile::tempdir().unwrap();
    let app = test_app_unseeded_with(tmp.path(), acp::test_config(), acp::MCP_URL).await;
    app.owning(tmp)
}

/// As `test_app_with`, with the project at its start (see `test_app_unseeded`).
pub async fn test_app_unseeded_with(dir: &Path, config: SessionsConfig, mcp_url: &str) -> App {
    assemble(dir, config, mcp_url, false).await
}

/// As `test_app_with`, its sessions on `adapter` instead of `fake_acp`: a
/// missing one, or the real adapter of a live test.
pub async fn test_app_on(
    dir: &Path,
    config: SessionsConfig,
    mcp_url: &str,
    adapter: Arc<shadows_agent::claude::ClaudeAdapter>,
) -> App {
    // Live projects must not contain daemon data or the isolated worktrees
    // created beside the database. Keep the two lifetimes independent.
    let data = tempfile::tempdir().unwrap();
    assemble_at(
        (dir, data.path()),
        config,
        mcp_url,
        true,
        adapter,
        Default::default(),
    )
    .await
    .owning(data)
}

async fn assemble(dir: &Path, config: SessionsConfig, mcp_url: &str, roadmap: bool) -> App {
    assemble_on(dir, config, mcp_url, roadmap, acp::fake_adapter()).await
}

async fn assemble_on(
    dir: &Path,
    config: SessionsConfig,
    mcp_url: &str,
    roadmap: bool,
    adapter: Arc<shadows_agent::claude::ClaudeAdapter>,
) -> App {
    assemble_profiles(dir, config, mcp_url, roadmap, adapter, Default::default()).await
}

pub async fn test_app_with_native(dir: &Path, profiles: shadows_core::NativeProfiles) -> App {
    assemble_profiles(
        dir,
        acp::test_config(),
        acp::MCP_URL,
        true,
        acp::fake_adapter(),
        profiles,
    )
    .await
}

pub(super) async fn assemble_profiles(
    dir: &Path,
    config: SessionsConfig,
    mcp_url: &str,
    roadmap: bool,
    adapter: Arc<shadows_agent::claude::ClaudeAdapter>,
    profiles: shadows_core::NativeProfiles,
) -> App {
    assemble_at((dir, dir), config, mcp_url, roadmap, adapter, profiles).await
}

async fn assemble_at(
    (dir, data): (&Path, &Path),
    config: SessionsConfig,
    mcp_url: &str,
    roadmap: bool,
    adapter: Arc<shadows_agent::claude::ClaudeAdapter>,
    profiles: shadows_core::NativeProfiles,
) -> App {
    let db = data.join("s.sqlite3");
    let storage = Arc::new(Storage::open(&db).await.unwrap());
    let (runtime, _report) = shadows_core::AppCore::runtime_for_tests(storage.clone())
        .await
        .unwrap();
    let runtime = Arc::new(runtime);
    let project = shadows_core::testing::create_project(
        &storage,
        &ctx("c1", "project.create"),
        "demo",
        "Demo",
        &ProjectDirectory::resolve(dir).unwrap(),
        &policy::default_modes(),
    )
    .await
    .unwrap();
    let part = match roadmap {
        true => Some(
            shadows_core::AppCore::design_for_tests(storage.clone())
                .seed_roadmap_for_tests(&project.id)
                .await
                .unwrap(),
        ),
        false => None,
    };
    let thread = shadows_core::Threads::create_planning_thread_for_test(
        &storage,
        &ctx("c2", "thread.create"),
        &project.id,
        "T",
        policy::CLAUDE_CODE,
        None,
    )
    .await
    .unwrap()
    .id;
    let secrets = shadows_core::testing::secrets(
        storage.clone(),
        config
            .aylul
            .as_ref()
            .map(|_| shadows_core::SecretKey::from_bytes([7; 32])),
    );
    let config = SessionsConfig {
        secrets: Some(secrets.clone()),
        ..config
    };
    let sessions = shadows_core::AppCore::harness_with_native_for_tests(
        adapter,
        storage.clone(),
        config,
        profiles,
    );
    let handles = Arc::new(LiveHandles::default());
    let (bus, _) = tokio::sync::broadcast::channel(256);
    let (ui, _) = tokio::sync::broadcast::channel(64);
    let (stopping, shutdown) = tokio::sync::watch::channel(false);
    let core = AppCore::assemble(CoreParts {
        operations: shadows_core::AppCore::operations_for_tests(storage.clone()),
        secrets,
        storage: storage.clone(),
        runtime: runtime.clone(),
        sessions: sessions.clone(),
        handles: handles.clone(),
        bus: bus.clone(),
        ui: ui.clone(),
        mcp_url: mcp_url.to_string(),
    });
    let router = router(AppState {
        core: core.clone(),
        allowed_origins: Vec::new(),
        shutdown,
    });
    App {
        _tmp: None,
        runtime,
        storage,
        handles,
        sessions,
        bus,
        ui,
        core,
        router,
        project: project.id,
        part,
        thread,
        _stopping: stopping,
    }
}

/// Moves the project into a repository of its own beside Shadows' data, as a person's is, with
/// one commit in it. For an app that has opened nothing of the project yet.
pub async fn repository_beside_the_data(app: &App) {
    let project = app.core.projects().get(&app.project).await.unwrap();
    let root = Path::new(&project.directory.unwrap()).join("project");
    std::fs::create_dir(&root).unwrap();
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "person@example.invalid"],
        &["config", "user.name", "Person"],
        &["config", "core.autocrlf", "false"],
        &["commit", "-q", "--allow-empty", "-m", "start"],
    ] {
        let out = std::process::Command::new("git")
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }
    sqlx::query("UPDATE project SET directory=? WHERE id=?")
        .bind(root.to_str().unwrap())
        .bind(app.project.as_str())
        .execute(app.storage.reader())
        .await
        .unwrap();
}

/// Stops the daemon as `serve` does on a signal, so the directory can be
/// opened again by `test_app_at`.
pub async fn shut_down_app(app: App) {
    app.core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

pub async fn call(app: &App, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    let request = Request::builder().method(method).uri(path);
    let request = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

pub async fn post(app: &App, path: &str, body: Value) -> (u16, Value) {
    call(app, "POST", path, Some(body)).await
}

pub async fn patch(app: &App, path: &str, body: Value) -> (u16, Value) {
    call(app, "PATCH", path, Some(body)).await
}

/// The person accepts what the settings above the project's folder would start: a test's folder
/// stands inside a repository that has a `.mcp.json` of its own.
pub async fn accept_repository_settings(app: &App) {
    let path = format!("/api/projects/{}/repository-settings", app.project);
    let found: Value = get_json(app, &path).await;
    let body = json!({ "command_id": fresh_command(), "digest": found["digest"] });
    let (status, now) = call(app, "PUT", &path, Some(body)).await;
    assert_eq!(status, 200, "{now}");
    assert_eq!(now["digest"], found["digest"]);
    assert_eq!(now["accepted"], !now["digest"].is_null());
}

pub async fn get_json<T: DeserializeOwned>(app: &App, path: &str) -> T {
    let (status, body) = call(app, "GET", path, None).await;
    assert_eq!(status, 200, "GET {path}: {body}");
    serde_json::from_value(body).unwrap()
}

/// A second project, on the system's temp directory, with one thread of its
/// own: what a test needs to show something stays inside its own project.
pub async fn other_project(app: &App) -> (ProjectId, ThreadId) {
    let project = shadows_core::testing::create_project(
        &app.storage,
        &ctx("other-project", "project.create"),
        "other",
        "Other",
        &ProjectDirectory::resolve(&std::env::temp_dir()).unwrap(),
        &policy::default_modes(),
    )
    .await
    .unwrap()
    .id;
    let thread = shadows_core::Threads::create_planning_thread_for_test(
        &app.storage,
        &ctx("other-thread", "thread.create"),
        &project,
        "Other",
        policy::CLAUDE_CODE,
        None,
    )
    .await
    .unwrap()
    .id;
    (project, thread)
}

/// Creates a thread in the app's project over HTTP; answers its JSON.
pub async fn create_thread(app: &App, body: Value) -> Value {
    let (status, thread) = post(app, &format!("/api/projects/{}/threads", app.project), body).await;
    assert_eq!(status, 200, "{thread}");
    thread
}

pub fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect()
}

/// The fake's own default settings, which every turn can run with.
pub fn default_settings() -> Value {
    json!({ "model": "fake-large", "mode": "acceptEdits", "effort": "high" })
}

static NEXT_COMMAND: AtomicUsize = AtomicUsize::new(1);

/// A command id no other request in this test binary has used.
pub fn fresh_command() -> String {
    format!("cmd-{}", NEXT_COMMAND.fetch_add(1, Ordering::SeqCst))
}

/// `POST /api/threads/{thread}/turns` with `body` as given.
pub async fn http_start(app: &App, thread: &str, body: Value) -> (u16, Value) {
    post(app, &format!("/api/threads/{thread}/turns"), body).await
}

/// Starts `prompt` on `thread` with `settings` and a fresh command id;
/// answers the operation, asserting it was accepted.
pub async fn start_on(app: &App, thread: &str, prompt: &str, settings: Value) -> OperationId {
    let mut body = settings;
    body["command_id"] = json!(fresh_command());
    body["prompt"] = json!(prompt);
    let (status, answer) = http_start(app, thread, body).await;
    assert_eq!(status, 202, "{answer}");
    OperationId::from_literal(answer["operation_id"].as_str().unwrap())
}

/// Starts `prompt` on the app's thread with the fake's default settings.
pub async fn start_settled(app: &App, prompt: &str) -> OperationId {
    start_on(app, app.thread.as_str(), prompt, default_settings()).await
}

pub async fn start_and_finish_on(
    app: &App,
    thread: &str,
    prompt: &str,
    settings: Value,
) -> Operation {
    let op = start_on(app, thread, prompt, settings).await;
    wait_terminal(app, &op).await
}

pub async fn start_and_finish(app: &App, prompt: &str, settings: Value) -> Operation {
    start_and_finish_on(app, app.thread.as_str(), prompt, settings).await
}

pub async fn wait_terminal(app: &App, op: &OperationId) -> Operation {
    for _ in 0..200 {
        let loaded = shadows_core::Turns::get_operation_for_test(&app.storage, op)
            .await
            .unwrap();
        if loaded.finished_at.is_some() {
            return loaded;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("operation did not reach a terminal state in time");
}

pub async fn entries_on(app: &App, thread: &ThreadId) -> Vec<ThreadEntry> {
    shadows_core::Threads::list_thread_entries_for_test(&app.storage, thread)
        .await
        .unwrap()
}

pub async fn entries(app: &App) -> Vec<ThreadEntry> {
    entries_on(app, &app.thread).await
}

pub async fn last_agent_entry_on(app: &App, thread: &str) -> ThreadEntry {
    entries_on(app, &ThreadId::from_literal(thread))
        .await
        .into_iter()
        .rev()
        .find(|e| e.kind == ThreadEntryKind::AgentMessage)
        .expect("an agent reply")
}

pub async fn last_agent_entry(app: &App) -> ThreadEntry {
    last_agent_entry_on(app, app.thread.as_str()).await
}

/// A live `/api/subscribe` stream, read frame by frame.
pub struct Subscription {
    body: axum::body::BodyDataStream,
    buffer: String,
}

/// Subscribes to `thread` from its start and waits until the replay is over,
/// so what the next frames carry happened after this call.
pub async fn subscribe(app: &App, thread: &ThreadId) -> Subscription {
    let mut sub = subscribe_from(app, thread, 0).await;
    next_frame_named(&mut sub, "caught-up").await;
    sub
}

/// Subscribes to `thread` after `after`, reading nothing yet: the replay's
/// frames are still to come.
pub async fn subscribe_from(app: &App, thread: &ThreadId, after: i64) -> Subscription {
    let response = app
        .router
        .clone()
        .oneshot(
            Request::get(format!("/api/subscribe?thread_id={thread}&after={after}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    Subscription {
        body: response.into_body().into_data_stream(),
        buffer: String::new(),
    }
}

/// Every frame as `(event, data)`, up to and including the first for which
/// `last` holds.
pub async fn frames_until(
    sub: &mut Subscription,
    last: impl Fn(&str, &Value) -> bool,
) -> Vec<(String, Value)> {
    let mut frames = Vec::new();
    loop {
        let (event, data) = next_frame(sub).await;
        let done = last(&event, &data);
        frames.push((event, data));
        if done {
            return frames;
        }
    }
}

/// The next frame's `event:` and data, whatever it is.
async fn next_frame(sub: &mut Subscription) -> (String, Value) {
    use tokio_stream::StreamExt;
    loop {
        if let Some(end) = sub.buffer.find("\n\n") {
            let frame: String = sub.buffer.drain(..end + 2).collect();
            let event = frame.lines().find_map(|l| l.strip_prefix("event: "));
            let data = frame.lines().find_map(|l| l.strip_prefix("data: "));
            let data = serde_json::from_str(data.unwrap_or("null")).unwrap_or(Value::Null);
            return (event.unwrap_or_default().to_string(), data);
        }
        let chunk = tokio::time::timeout(Duration::from_secs(10), sub.body.next())
            .await
            .unwrap_or_else(|_| panic!("no frame in time: {}", sub.buffer))
            .expect("the stream ended")
            .unwrap();
        sub.buffer.push_str(std::str::from_utf8(&chunk).unwrap());
    }
}

/// The data of the next frame whose `event:` is `name`, skipping others.
pub async fn next_frame_named(sub: &mut Subscription, name: &str) -> Value {
    loop {
        let (event, data) = next_frame(sub).await;
        if event == name {
            return data;
        }
    }
}

/// The turn settings the queue tests send and queue under.
pub fn settings() -> shadows_agent::TurnSettings {
    shadows_agent::TurnSettings {
        model: "fake-small".into(),
        mode: "acceptEdits".into(),
        effort: Some("high".into()),
    }
}
