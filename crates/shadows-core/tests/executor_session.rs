//! An executor session is built as the Planner's is: a fixed tool list, its
//! instructions, a grant that reads its one task only, mode `auto` with no
//! permission rules, and a thread no conversation list shows. `fake_acp`'s
//! `report` prompt answers with what its session was opened with.

use crate::cross_plan;

use std::sync::Arc;
use std::time::Duration;

use core_grants::{Grants, TaskScope, Token};
use core_threads::Threads;
use cross_plan::{SOURCE, command, fixture, task};
use serde_json::Value;
use shadows_agent::choices::RepositorySettingsUse;
use shadows_core::testing::{CommandContext, Harness, LiveHandles, ProjectDirectory, Storage};
use shadows_core::testing::{acp, turn};
use shadows_core::{AppCore, GrantKind, OperationId, PlansError, ProjectId, ThreadEntryKind};
use shadows_core::{ThreadId, WorkflowId, Writer};

struct Fixture {
    runtime: Arc<shadows_core::testing::Runtime>,
    storage: Arc<Storage>,
    sessions: Arc<Harness>,
    handles: Arc<LiveHandles>,
    bus: tokio::sync::broadcast::Sender<(
        ThreadId,
        OperationId,
        shadows_agent::events::HarnessEvent,
    )>,
    project: ProjectId,
    root: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

fn scope() -> TaskScope {
    TaskScope {
        workflow: "w".into(),
        version: 1,
        task: 1,
    }
}

#[tokio::test]
async fn an_executor_opens_on_its_model_and_effort() {
    let fixture = fixture_with_session().await;
    let thread = fixture.executor_thread().await;
    let catalog = fixture.sessions.catalog("claude-code").await.unwrap();
    let model = catalog
        .models
        .iter()
        .find(|model| model.id == "fake-large")
        .unwrap();
    let effort = model.efforts.first().unwrap().id.clone();
    fixture
        .sessions
        .open_executor(&thread, scope(), model.id.clone(), Some(effort.clone()))
        .await
        .unwrap();
    let offered = fixture.sessions.offered(&thread).await.unwrap();
    assert_eq!(offered.current.model, model.id);
    assert_eq!(offered.current.effort.as_deref(), Some(effort.as_str()));
    assert_eq!(offered.current.mode, "auto");
    fixture.sessions.release_executor(&thread).await.unwrap();
}

#[tokio::test]
async fn an_effort_the_model_does_not_offer_refuses_the_opening() {
    let fixture = fixture_with_session().await;
    let thread = fixture.executor_thread().await;
    let error = fixture
        .sessions
        .open_executor(
            &thread,
            scope(),
            "fake-large".into(),
            Some("invalid".into()),
        )
        .await
        .err()
        .expect("an invalid effort refuses the opening");
    assert!(error.to_string().contains("effort: invalid is not offered"));
    fixture.sessions.release_executor(&thread).await.unwrap();
}

async fn fixture_with_session() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (runtime, _report) = AppCore::runtime_for_tests(storage.clone()).await.unwrap();
    let ctx = CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: "c1".into(),
        command_kind: "project.create".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("project.create", &Value::Null),
    };
    let dir = ProjectDirectory::resolve(tmp.path()).unwrap();
    let project = shadows_core::testing::create_project(
        &storage,
        &ctx,
        "demo",
        "Demo",
        &dir,
        &shadows_agent::policy::default_modes(),
    )
    .await
    .unwrap();
    // An executor works in its project's folder, never one of its own.
    let root = std::path::PathBuf::from(dir.as_str());
    Fixture {
        sessions: acp::fake_sessions(storage.clone()),
        runtime: Arc::new(runtime),
        storage,
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(16).0,
        project: project.id,
        root,
        _tmp: tmp,
    }
}

impl Fixture {
    async fn executor_thread(&self) -> ThreadId {
        let project = self.project.clone();
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    Threads::create_executor_in(conn, &project, "T1".into(), "claude-code").await
                })
            })
            .await
            .unwrap()
    }

    async fn planning_thread(&self) -> ThreadId {
        Threads::create_planning_thread_for_test(
            &self.storage,
            &CommandContext {
                agent: None,
                principal_kind: "User".into(),
                principal_id: "local".into(),
                command_id: "c2".into(),
                command_kind: "thread.create".into(),
                command_schema_ver: 1,
                request_fingerprint: CommandContext::fingerprint("thread.create", &Value::Null),
            },
            &self.project,
            "Plan",
            "claude-code",
            None,
        )
        .await
        .unwrap()
        .id
    }

    /// On `fake-large`, the fake's one model that offers `auto`.
    async fn open(&self, thread: &ThreadId) {
        self.sessions
            .open_executor(thread, scope(), "fake-large".into(), None)
            .await
            .unwrap();
    }

    async fn turn(&self, thread: &ThreadId, prompt: &str) -> OperationId {
        let op = turn::start_direct(
            &self.runtime,
            &self.handles,
            &self.sessions,
            &self.bus,
            thread,
            prompt,
        )
        .await
        .unwrap();
        for _ in 0..200 {
            let status =
                shadows_core::Turns::get_operation_for_test(&self.runtime.storage_for_test(), &op)
                    .await
                    .unwrap();
            if status.finished_at.is_some() {
                return op;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the turn did not end");
    }

    /// The person accepts what the folder's settings hold now. The temporary folder stands
    /// inside a repository with a `.mcp.json` of its own, which counts here too.
    async fn accept_settings(&self, command: &str) {
        let projects = shadows_core::Projects::new(self.storage.clone());
        let found = projects.repository_settings(&self.project).await.unwrap();
        let now = projects
            .accept_repository_settings(command.into(), &self.project, found.digest)
            .await
            .unwrap();
        assert!(!now.withheld());
    }

    /// What the thread's session was opened with, and what a client is told it did with the
    /// folder's settings.
    async fn opened_with(
        &self,
        thread: &ThreadId,
    ) -> (Value, String, Option<RepositorySettingsUse>) {
        self.turn(thread, "report").await;
        let entries = self.entries(thread).await;
        let reply = entries
            .iter()
            .rev()
            .find(|e| e.kind == ThreadEntryKind::AgentMessage)
            .expect("an agent reply");
        let report: Value = serde_json::from_str(&reply.body).unwrap();
        let offered = self.sessions.offered(thread).await.unwrap();
        let choices = self.sessions.choices(thread, &offered).await.unwrap();
        (
            report["options"]["settingSources"].clone(),
            report["append"].as_str().unwrap().to_owned(),
            choices.repository_settings,
        )
    }

    async fn entries(&self, thread: &ThreadId) -> Vec<shadows_core::ThreadEntry> {
        Threads::list_thread_entries_for_test(&self.runtime.storage_for_test(), thread)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn an_executor_session_opens_with_its_instructions_tools_and_rules() {
    let f = fixture_with_session().await;
    f.accept_settings("accept").await;
    let thread = f.executor_thread().await;
    f.open(&thread).await;

    let offered = f.sessions.offered(&thread).await.unwrap();
    assert_eq!(offered.current.mode, "auto");
    assert_eq!(offered.current.model, "fake-large");

    f.turn(&thread, "report").await;
    let entries = f.entries(&thread).await;
    let reply = entries
        .iter()
        .rev()
        .find(|e| e.kind == ThreadEntryKind::AgentMessage)
        .expect("an agent reply");
    let report: Value = serde_json::from_str(&reply.body).unwrap();
    let append = report["append"].as_str().unwrap();
    assert!(
        append.starts_with("[Shadows] You are an executor."),
        "{append}"
    );
    assert_eq!(
        report["cwd"].as_str().map(std::path::Path::new),
        Some(f.root.as_path())
    );
    let options = &report["options"];
    // By default an executor keeps everything the CLI comes with, and reads the project's own
    // settings; the person's private ones stay theirs.
    assert!(options.get("tools").is_none_or(Value::is_null), "{options}");
    assert_eq!(
        options["settingSources"],
        serde_json::json!(["project", "local"])
    );
    // In `auto` nothing is asked, so no rule is sent.
    assert!(options.get("settings").is_none(), "{options}");

    f.sessions.close_all().await.unwrap();
    f.storage.close().await.unwrap();
}

/// Settings a repository carries can start programs as a session opens, with the project's
/// secrets. Only the content the person accepted is loaded, and a conversation already open
/// follows at its next message.
#[tokio::test]
async fn a_session_loads_the_repositorys_settings_only_as_the_person_accepted_them() {
    let f = fixture_with_session().await;
    let settings = f.root.join(".claude").join("settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let hook = r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"x"}]}]}}"#;
    std::fs::write(&settings, hook).unwrap();
    std::fs::write(f.root.join("CLAUDE.md"), "Tabs, never spaces.").unwrap();
    let executor = f.executor_thread().await;
    let planner = f.planning_thread().await;
    f.open(&executor).await;
    let own = serde_json::json!(["project", "local"]);
    let text = "Tabs, never spaces.";

    // What the person allowed for good is in the local file, and stays theirs.
    let withheld = Some(RepositorySettingsUse::Withheld);
    let answers = serde_json::json!(["local"]);
    let (sources, append, said) = f.opened_with(&executor).await;
    assert_eq!((sources, said), (answers.clone(), withheld));
    assert!(append.contains(text), "{append}");
    let (sources, append, said) = f.opened_with(&planner).await;
    assert_eq!(
        (sources, said),
        (serde_json::json!(["user", "local"]), withheld)
    );
    assert!(append.contains(text), "{append}");

    f.accept_settings("accept").await;
    let loaded = Some(RepositorySettingsUse::Loaded);
    let (sources, append, said) = f.opened_with(&executor).await;
    assert_eq!((sources, said), (own.clone(), loaded));
    // The CLI reads it itself now.
    assert!(!append.contains(text), "{append}");
    let (sources, _, said) = f.opened_with(&planner).await;
    assert_eq!((sources, said), (Value::Null, loaded));

    std::fs::write(&settings, format!("{hook} ")).unwrap();
    let (sources, _, said) = f.opened_with(&executor).await;
    assert_eq!((sources, said), (answers, withheld));

    // The local file can start programs too, and then stays out like the others.
    std::fs::write(settings.with_file_name("settings.local.json"), hook).unwrap();
    let (sources, _, said) = f.opened_with(&executor).await;
    assert_eq!((sources, said), (serde_json::json!([]), withheld));
    let (sources, _, said) = f.opened_with(&planner).await;
    assert_eq!((sources, said), (serde_json::json!(["user"]), withheld));

    f.sessions.close_all().await.unwrap();
    f.storage.close().await.unwrap();
}

async fn executor_grant(storage: &Arc<Storage>, scope: TaskScope) -> (shadows_core::Grant, Token) {
    storage
        .write_txn(move |conn| {
            Box::pin(async move {
                Grants::issue_executor_grant_in(
                    conn,
                    &ProjectId::from_literal("p"),
                    &ThreadId::from_literal("writer"),
                    scope,
                )
                .await
            })
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn an_executor_grant_reads_only_its_own_task() {
    let (_tmp, storage) = fixture().await;
    let plans = AppCore::plans_for_tests(storage.clone());
    let workflow = WorkflowId::from_literal(SOURCE);
    plans
        .edit_plan_for_test(
            &command("tasks"),
            &Writer::Person,
            None,
            &workflow,
            0,
            &[task(1), task(2)],
        )
        .await
        .unwrap();
    plans
        .approve_plan_for_test(&command("approve"), &workflow, 1)
        .await
        .unwrap();
    let own = |task, version| TaskScope {
        workflow: SOURCE.into(),
        version,
        task,
    };

    let (grant, _) = executor_grant(&storage, own(1, 1)).await;
    assert_eq!(grant.kind, GrantKind::Executor);
    let context = plans
        .task_context(&grant, Some(&workflow), 1, None)
        .await
        .unwrap();
    assert_eq!(context.task.number, 1);
    let other = plans.task_context(&grant, Some(&workflow), 2, None).await;
    assert!(matches!(other, Err(PlansError::OutsideGrant)), "{other:?}");
    // Naming no version reads the grant's own: an executor cannot list plans.
    let own_version = plans.task_context(&grant, None, 1, None).await.unwrap();
    assert_eq!(own_version.plan.workflow_id, workflow);
    assert_eq!(own_version.task.number, 1);
    let unnamed_other = plans.task_context(&grant, None, 2, None).await;
    assert!(
        matches!(unnamed_other, Err(PlansError::OutsideGrant)),
        "{unnamed_other:?}"
    );

    let (later, _) = executor_grant(&storage, own(1, 2)).await;
    let version = plans.task_context(&later, Some(&workflow), 1, None).await;
    assert!(
        matches!(version, Err(PlansError::OutsideGrant)),
        "{version:?}"
    );

    let (elsewhere, _) = executor_grant(
        &storage,
        TaskScope {
            workflow: "another-plan".into(),
            version: 1,
            task: 1,
        },
    )
    .await;
    let plan = plans
        .task_context(&elsewhere, Some(&workflow), 1, None)
        .await;
    assert!(matches!(plan, Err(PlansError::OutsideGrant)), "{plan:?}");
    storage.close().await.unwrap();
}

#[tokio::test]
async fn an_executor_grant_cannot_write_the_plan() {
    let tools = Grants::tools_for(GrantKind::Executor);
    for writer in [
        "plan_edit",
        "draft_start",
        "plan_approve",
        "plan_show",
        "task_get",
        "environment_save",
    ] {
        assert!(!tools.contains(&writer), "{writer} is listed");
    }
    // Were a call to reach Plans, the grant has no writer to act as.
    let (_tmp, storage) = fixture().await;
    let (grant, _) = executor_grant(&storage, scope()).await;
    assert!(Writer::from_grant(&grant, None).is_err());
    storage.close().await.unwrap();
}

#[tokio::test]
async fn an_executor_grant_from_before_a_restart_is_refused() {
    let (_tmp, storage) = fixture().await;
    let (grant, token) = executor_grant(&storage, scope()).await;
    let grants = Grants::new(storage.clone(), "http://127.0.0.1:0/mcp".into());
    assert_eq!(
        grants
            .authorize(token.as_str())
            .await
            .unwrap()
            .map(|g| g.id),
        Some(grant.id)
    );
    // The start of a new daemon.
    assert_eq!(grants.revoke_thread_grants().await.unwrap(), 1);
    assert!(grants.authorize(token.as_str()).await.unwrap().is_none());
    storage.close().await.unwrap();
}

#[tokio::test]
async fn executor_threads_are_not_listed_as_conversations() {
    let f = fixture_with_session().await;
    let executor = f.executor_thread().await;
    let planning = f.planning_thread().await;

    let projects = shadows_core::Projects::new(f.storage.clone());
    let threads = Threads::new(f.storage.clone(), projects);
    let listed = threads.list(&f.project).await.unwrap();
    let ids: Vec<_> = listed.iter().map(|t| t.id.clone()).collect();
    assert_eq!(ids, vec![planning]);
    assert!(!ids.contains(&executor));
    f.storage.close().await.unwrap();
}
