//! Agents' changes to the project's files: a note records why, and a change nobody
//! explained is recorded with who wrote it, as far as that is known, and asked about
//! once by the next turn somebody starts.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use shadows_agent::policy;
use shadows_core::testing::{
    CommandContext, EventCursor, LiveHandles, ProjectDirectory, Storage, acp, create_project,
};
use shadows_core::{
    AppCore, ChangeNoter, CodebaseConfig, CoreParts, ExternalConnectionId, Grant, IndexState,
    OperationId, ProjectId, SendTurn, ThreadEntry, ThreadEntryKind, ThreadId, Threads,
};

struct World {
    core: Arc<AppCore>,
    storage: Arc<Storage>,
    project: ProjectId,
    dir: PathBuf,
    thread: ThreadId,
    _tmp: tempfile::TempDir,
}

fn ctx(id: &str, kind: &str) -> CommandContext {
    CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: id.into(),
        command_kind: kind.into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint(kind, &serde_json::json!({ "id": id })),
    }
}

/// The database lives beside the project's folder, never in it: its writes
/// would be project changes.
async fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (runtime, _report) = AppCore::runtime_for_tests(storage.clone()).await.unwrap();
    let project = create_project(
        &storage,
        &ctx("c1", "project.create"),
        "demo",
        "Demo",
        &ProjectDirectory::resolve(&dir).unwrap(),
        &policy::default_modes(),
    )
    .await
    .unwrap();
    let thread = Threads::create_planning_thread_for_test(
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
    let secrets = shadows_core::testing::secrets(storage.clone(), None);
    let config = shadows_core::testing::SessionsConfig {
        secrets: Some(secrets.clone()),
        ..acp::test_config()
    };
    let sessions = AppCore::harness_for_tests(acp::fake_adapter(), storage.clone(), config);
    let core = AppCore::assemble(CoreParts {
        operations: AppCore::operations_for_tests(storage.clone()),
        secrets,
        storage: storage.clone(),
        runtime: Arc::new(runtime),
        sessions,
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(256).0,
        ui: tokio::sync::broadcast::channel(64).0,
        mcp_url: acp::MCP_URL.into(),
    });
    core.codebase()
        .start(CodebaseConfig {
            rescan_every: Duration::from_secs(60),
            debounce: Duration::from_millis(100),
        })
        .await
        .unwrap();
    World {
        core,
        storage,
        project: project.id,
        dir,
        thread,
        _tmp: tmp,
    }
}

impl World {
    /// A turn that runs until it is stopped, once the project's watcher watches.
    async fn running(&self, command: &str) -> OperationId {
        let op = self.send(command, "hang").await;
        self.watched().await;
        op
    }

    fn message(&self, command: &str, prompt: &str) -> SendTurn {
        SendTurn {
            command_id: command.into(),
            prompt: prompt.into(),
            attachments: Vec::new(),
            model: "fake-large".into(),
            mode: "acceptEdits".into(),
            effort: Some("high".into()),
            focus: None,
            plan: None,
            client_tab: None,
        }
    }

    async fn send(&self, command: &str, prompt: &str) -> OperationId {
        let turn = self.message(command, prompt);
        let turns = self.core.turns();
        turns.send(self.thread.clone(), turn).await.unwrap()
    }

    /// The project's watcher watches.
    async fn watched(&self) {
        for _ in 0..200 {
            let status = self.core.codebase().status(&self.project).await.unwrap();
            if status.state == IndexState::Ready {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the project's watcher did not start");
    }

    async fn until(&self, true_now: impl Fn() -> bool) {
        for _ in 0..200 {
            if true_now() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("it never came true");
    }

    async fn ended(&self, op: &OperationId) {
        for _ in 0..400 {
            let loaded = shadows_core::Turns::get_operation_for_test(&self.storage, op)
                .await
                .unwrap();
            if loaded.finished_at.is_some() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("operation did not settle");
    }

    /// A turn that ended by itself.
    async fn turn(&self, command: &str, prompt: &str) -> OperationId {
        let op = self.send(command, prompt).await;
        self.ended(&op).await;
        op
    }

    /// What the agent was sent with an ordinary message, block by block.
    async fn said_to_the_agent(&self, command: &str) -> String {
        let op = self.turn(command, "report").await;
        let entries = self.core.threads().entries(&self.thread).await.unwrap();
        let answer = entries
            .iter()
            .find(|e| {
                e.kind == ThreadEntryKind::AgentMessage
                    && e.operation_id.as_deref() == Some(op.as_str())
            })
            .expect("the agent answered");
        let report: serde_json::Value = serde_json::from_str(&answer.body).unwrap();
        report["blocks"].to_string()
    }

    /// Stops the turn once the watcher had time to see what was written.
    async fn settle(&self, op: &OperationId) {
        tokio::time::sleep(Duration::from_millis(700)).await;
        self.core.turns().stop(op).await.unwrap();
        self.ended(op).await;
    }

    /// An external connection to the project, and the project grant its
    /// requests authenticate as.
    async fn external(&self) -> (ExternalConnectionId, Grant) {
        let issued = self
            .core
            .grants()
            .issue_external(
                "x1".into(),
                Some("Claude Code".into()),
                vec![self.project.clone()],
            )
            .await
            .unwrap();
        let id = issued.connection.id;
        let grant = self
            .core
            .grants()
            .external_project(&id, &self.project)
            .await
            .unwrap();
        (id, grant)
    }

    async fn noted_events(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM durable_event WHERE kind = 'ProjectChangeNoted'")
            .fetch_one(self.storage.reader())
            .await
            .unwrap()
    }

    async fn changes(&self) -> Vec<ThreadEntry> {
        let entries = self.core.threads().entries(&self.thread).await.unwrap();
        entries
            .into_iter()
            .filter(|e| e.kind == ThreadEntryKind::ProjectChange)
            .collect()
    }

    async fn close(self) {
        self.core
            .shut_down(Duration::from_secs(5), std::future::pending())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn a_noted_change_is_recorded_with_its_reason() {
    let w = world().await;
    let op = w.running("t1").await;
    std::fs::write(w.dir.join("notes.txt"), "installed gopls\n").unwrap();
    w.core
        .turns()
        .note_change(
            ChangeNoter::Planner(w.thread.clone()),
            vec!["./notes.txt".into()],
            "a record of the install".into(),
        )
        .await
        .unwrap();
    let outside = w
        .core
        .turns()
        .note_change(
            ChangeNoter::Planner(w.thread.clone()),
            vec!["../s.sqlite3".into()],
            "no".into(),
        )
        .await;
    assert!(outside.is_err(), "a path outside the project is refused");
    w.settle(&op).await;
    let changes = w.changes().await;
    let [entry] = changes.as_slice() else {
        panic!("one noted change: {changes:?}");
    };
    assert_eq!(entry.body, "a record of the install");
    assert_eq!(entry.author.kind, "Agent");
    assert_eq!(entry.operation_id.as_deref(), Some(op.as_str()));
    assert_eq!(
        entry.card.clone().unwrap(),
        serde_json::json!({
            "paths": ["notes.txt"], "reason": "a record of the install", "noted": true
        })
    );
    assert!(w.core.turns().queued(&w.thread).await.unwrap().is_empty());
    w.close().await;
}

#[tokio::test]
async fn a_change_with_no_reason_starts_no_turn_and_is_asked_about_once_by_the_next() {
    let w = world().await;
    let op = w.turn("t1", "edits setup.sh").await;
    let changes = w.changes().await;
    let [entry] = changes.as_slice() else {
        panic!("one change with no reason: {changes:?}");
    };
    assert_eq!(entry.author.kind, "Shadows");
    assert_eq!(entry.operation_id.as_deref(), Some(op.as_str()));
    let card = entry.card.clone().unwrap();
    assert_eq!(card["paths"], serde_json::json!(["setup.sh"]), "{card}");
    assert!(card["reason"].is_null());
    assert_eq!(card["by"], "agent");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let turns = w.core.turns().operations(&w.thread).await.unwrap();
    assert_eq!(turns.len(), 1, "Shadows started a turn by itself");
    assert!(w.core.turns().queued(&w.thread).await.unwrap().is_empty());
    // A command goes to the agent alone, so what is owed waits for the message after it.
    w.turn("t2", "/context").await;
    let told = w.said_to_the_agent("t3").await;
    assert!(told.contains("setup.sh"), "{told}");
    let again = w.said_to_the_agent("t4").await;
    assert!(!again.contains("setup.sh"), "asked twice: {again}");
    w.close().await;
}

#[tokio::test]
async fn a_change_the_agent_explained_is_not_asked_about() {
    let w = world().await;
    std::fs::write(w.dir.join("stay"), "").unwrap();
    let op = w.send("t1", "edits Setup.sh").await;
    w.until(|| w.dir.join("Setup.sh").exists()).await;
    // Windows has one file under both spellings.
    let spelled = if cfg!(windows) {
        "setup.SH"
    } else {
        "Setup.sh"
    };
    w.core
        .turns()
        .note_change(
            ChangeNoter::Planner(w.thread.clone()),
            vec![spelled.into()],
            "the setup".into(),
        )
        .await
        .unwrap();
    std::fs::remove_file(w.dir.join("stay")).unwrap();
    w.ended(&op).await;
    let changes = w.changes().await;
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert_eq!(changes[0].body, "the setup");
    w.close().await;
}

#[tokio::test]
async fn what_the_person_changes_meanwhile_is_not_the_agents() {
    let w = world().await;
    std::fs::write(w.dir.join("stay"), "").unwrap();
    let op = w.send("t1", "edits agent.txt").await;
    w.until(|| w.dir.join("agent.txt").exists()).await;
    w.watched().await;
    std::fs::write(w.dir.join("person.txt"), "mine\n").unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    std::fs::remove_file(w.dir.join("stay")).unwrap();
    w.ended(&op).await;
    let changes = w.changes().await;
    let [entry] = changes.as_slice() else {
        panic!("the agent's own change only: {changes:?}");
    };
    assert_eq!(
        entry.card.clone().unwrap()["paths"],
        serde_json::json!(["agent.txt"])
    );
    w.close().await;
}

/// Its files are not the project's, even where the person has one of the same name.
#[tokio::test]
async fn work_in_a_folder_of_its_own_changes_nothing_of_the_project() {
    let w = world().await;
    let own = w._tmp.path().join("own");
    std::fs::create_dir(&own).unwrap();
    let (thread, folder) = (w.thread.clone(), own.clone());
    w.storage
        .write_txn(move |conn| {
            Box::pin(async move { Threads::set_folder_in(conn, &thread, &folder).await })
        })
        .await
        .unwrap();
    std::fs::write(own.join("stay"), "").unwrap();
    let _watching = w.core.codebase().hold(&w.project).await;
    w.watched().await;
    let op = w.send("t1", "edits same.txt").await;
    w.until(|| own.join("same.txt").exists()).await;
    std::fs::write(w.dir.join("same.txt"), "mine\n").unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    std::fs::remove_file(own.join("stay")).unwrap();
    w.ended(&op).await;
    assert!(w.changes().await.is_empty());
    let entries = w.core.threads().entries(&w.thread).await.unwrap();
    let call = entries.iter().find(|e| e.kind == ThreadEntryKind::ToolCall);
    let card = call.unwrap().card.as_ref().unwrap();
    assert_eq!(card["wrote"], serde_json::json!(["same.txt"]));
    w.close().await;
}

#[tokio::test]
async fn a_file_a_command_may_have_written_has_no_known_writer() {
    let w = world().await;
    let _watching = w.core.codebase().hold(&w.project).await;
    w.watched().await;
    w.turn("t1", "runs made.txt").await;
    let changes = w.changes().await;
    let [entry] = changes.as_slice() else {
        panic!("one change: {changes:?}");
    };
    let card = entry.card.clone().unwrap();
    assert_eq!(card["paths"], serde_json::json!(["made.txt"]));
    assert_eq!(card["by"], "unknown");
    w.close().await;
}

/// Before, Shadows asked by a message of its own in the queue, which the person cannot remove.
#[tokio::test]
async fn a_question_left_waiting_by_an_earlier_version_ends_without_a_turn() {
    let w = world().await;
    let op = w.running("t1").await;
    let (thread, operation) = (w.thread.clone(), op.clone());
    w.storage
        .write_txn(move |conn| {
            Box::pin(async move {
                sqlx::query(
                    "INSERT INTO thread_entry (id, thread_id, ordinal, kind, author_kind, author_id,
                                               body, operation_id, created_at, card_json)
                     VALUES ('old', ?, 900, 'ProjectChange', 'Shadows', 'shadows', 'old', ?, ?,
                             '{\"paths\":[\"old.sh\"],\"reason\":null,\"noted\":false}')",
                )
                .bind(thread.as_str())
                .bind(operation.as_str())
                .bind(Storage::now())
                .execute(conn)
                .await?;
                Ok(())
            })
        })
        .await
        .unwrap();
    let notice = shadows_core::Notice {
        executor: None,
        card: serde_json::json!({ "kind": "project_change", "paths": ["old.sh"] }),
        waits: false,
    };
    let asked = w.message("project_change:1", "You changed these project files");
    w.core
        .turns()
        .queue_notice(w.thread.clone(), asked, notice)
        .await
        .unwrap();
    w.settle(&op).await;
    assert_eq!(w.core.turns().queued(&w.thread).await.unwrap().len(), 1);

    w.core.turns().end_old_questions().await.unwrap();

    assert!(w.core.turns().queued(&w.thread).await.unwrap().is_empty());
    let turns = w.core.turns().operations(&w.thread).await.unwrap();
    assert_eq!(turns.len(), 1);
    let told = w.said_to_the_agent("t2").await;
    assert!(told.contains("old.sh"), "{told}");
    w.close().await;
}

#[tokio::test]
async fn a_turn_with_no_change_records_nothing() {
    let w = world().await;
    let op = w.running("t1").await;
    w.settle(&op).await;
    assert!(w.changes().await.is_empty());
    w.close().await;
}

#[tokio::test]
async fn an_external_agent_notes_a_change_for_the_project() {
    let w = world().await;
    std::fs::write(w.dir.join("notes.txt"), "installed gopls\n").unwrap();
    let (_, grant) = w.external().await;
    w.core
        .turns()
        .note_change(
            ChangeNoter::External(grant.clone()),
            vec!["./notes.txt".into()],
            "a record of the install".into(),
        )
        .await
        .unwrap();
    let tail = w
        .core
        .events()
        .read_project_events_after(EventCursor(0), &w.project, 1000)
        .await
        .unwrap();
    let noted: Vec<_> = tail
        .iter()
        .filter(|e| e.kind == "ProjectChangeNoted")
        .collect();
    let [event] = noted.as_slice() else {
        panic!("one ProjectChangeNoted: {tail:?}");
    };
    let payload: serde_json::Value = serde_json::from_str(&event.payload_json).unwrap();
    assert_eq!(
        payload,
        serde_json::json!({
            "project_id": w.project, "paths": ["notes.txt"], "reason": "a record of the install"
        })
    );
    let actor: (String, String) = sqlx::query_as(
        "SELECT actor_kind, actor_id FROM durable_event WHERE kind = 'ProjectChangeNoted'",
    )
    .fetch_one(w.storage.reader())
    .await
    .unwrap();
    assert_eq!(actor, ("Grant".into(), grant.id.to_string()));
    assert!(w.changes().await.is_empty(), "no thread entry");
    w.close().await;
}

#[tokio::test]
async fn an_external_note_outside_the_project_is_refused() {
    let w = world().await;
    let (_, grant) = w.external().await;
    let outside = w
        .core
        .turns()
        .note_change(
            ChangeNoter::External(grant),
            vec!["../s.sqlite3".into()],
            "no".into(),
        )
        .await;
    assert!(outside.is_err(), "a path outside the project is refused");
    assert_eq!(w.noted_events().await, 0);
    w.close().await;
}

#[tokio::test]
async fn a_revoked_external_grant_cannot_note_a_change() {
    let w = world().await;
    std::fs::write(w.dir.join("notes.txt"), "installed gopls\n").unwrap();
    let (connection, grant) = w.external().await;
    w.core
        .grants()
        .revoke_external("x2".into(), &connection)
        .await
        .unwrap();
    let revoked = w
        .core
        .turns()
        .note_change(
            ChangeNoter::External(grant),
            vec!["./notes.txt".into()],
            "after the revoke".into(),
        )
        .await;
    assert!(
        matches!(
            revoked,
            Err(shadows_core::TurnsError::Plans(
                shadows_core::PlansError::GrantInvalid
            ))
        ),
        "a revoked grant is refused: {revoked:?}"
    );
    assert_eq!(w.noted_events().await, 0);
    w.close().await;
}
