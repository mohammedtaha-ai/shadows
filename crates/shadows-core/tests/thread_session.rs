//! A thread remembers its harness session: the first
//! turn's session is recorded once that turn ends, a thread whose adapter was
//! closed resumes it at its next opening, and another thread has its own.
//! `fake_acp`'s `report` prompt answers with the session it runs in and how
//! that session was opened.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use shadows_agent::events::HarnessEvent;
use shadows_core::Actor;
use shadows_core::OperationId;
use shadows_core::testing::CommandContext;
use shadows_core::testing::Harness;
use shadows_core::testing::ProjectDirectory;
use shadows_core::testing::Runtime;
use shadows_core::testing::Storage;
use shadows_core::testing::{LiveHandles, PlannerTurn, StopOutcome};
use shadows_core::{ThreadEntryKind, ThreadId};

use shadows_core::testing::acp;
use shadows_core::testing::turn;

struct Fixture {
    runtime: Arc<Runtime>,
    handles: Arc<LiveHandles>,
    sessions: Arc<Harness>,
    bus: tokio::sync::broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    _tmp: tempfile::TempDir,
}

async fn fixture() -> (Fixture, ThreadId, ThreadId) {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (runtime, _report) = shadows_core::AppCore::runtime_for_tests(storage.clone())
        .await
        .unwrap();
    let ctx = |id: &str, kind: &str| CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: id.into(),
        command_kind: kind.into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint(kind, &serde_json::json!({ "id": id })),
    };
    let dir = ProjectDirectory::resolve(tmp.path()).unwrap();
    let project = shadows_core::testing::create_project(
        &storage,
        &ctx("c1", "project.create"),
        "demo",
        "Demo",
        &dir,
        &shadows_agent::policy::default_modes(),
    )
    .await
    .unwrap();
    let mut threads = Vec::new();
    for id in ["c2", "c3"] {
        let thread = shadows_core::Threads::create_planning_thread_for_test(
            &storage,
            &ctx(id, "thread.create"),
            &project.id,
            id,
            "claude-code",
            None,
        )
        .await
        .unwrap();
        threads.push(thread.id);
    }
    let sessions = acp::fake_sessions(storage.clone());
    let fixture = Fixture {
        _tmp: tmp,
        runtime: Arc::new(runtime),
        handles: Arc::new(LiveHandles::default()),
        sessions,
        bus: tokio::sync::broadcast::channel(16).0,
    };
    let second = threads.pop().unwrap();
    (fixture, threads.pop().unwrap(), second)
}

impl Fixture {
    async fn start(&self, thread: &ThreadId, prompt: &str) -> OperationId {
        turn::start_direct(
            &self.runtime,
            &self.handles,
            &self.sessions,
            &self.bus,
            thread,
            prompt,
        )
        .await
        .unwrap()
    }

    async fn wait_for_terminal(&self, op: &OperationId) -> String {
        for _ in 0..200 {
            let status =
                shadows_core::Turns::get_operation_for_test(&self.runtime.storage_for_test(), op)
                    .await
                    .unwrap();
            if status.finished_at.is_some() {
                return status.status_kind;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("operation did not reach a terminal state in time");
    }

    /// Runs one `report` turn to completion and returns how its session was
    /// opened and which session it was.
    async fn session_of_a_turn(&self, thread: &ThreadId) -> (String, String) {
        let op = self.start(thread, "report").await;
        assert_eq!(self.wait_for_terminal(&op).await, "Completed");
        let entries = shadows_core::Threads::list_thread_entries_for_test(
            &self.runtime.storage_for_test(),
            thread,
        )
        .await
        .unwrap();
        let reply = entries
            .iter()
            .rev()
            .find(|e| e.kind == ThreadEntryKind::AgentMessage)
            .expect("an agent reply");
        let reported: Value = serde_json::from_str(&reply.body).unwrap();
        (
            reported["how"].as_str().unwrap().to_string(),
            reported["session"].as_str().unwrap().to_string(),
        )
    }

    async fn last_reply(&self, thread: &ThreadId) -> String {
        shadows_core::Threads::list_thread_entries_for_test(
            &self.runtime.storage_for_test(),
            thread,
        )
        .await
        .unwrap()
        .into_iter()
        .rfind(|entry| entry.kind == ThreadEntryKind::AgentMessage)
        .expect("an agent reply")
        .body
    }

    async fn recorded(&self, thread: &ThreadId) -> Option<String> {
        shadows_core::Threads::turn_context_for_test(&self.runtime.storage_for_test(), thread)
            .await
            .unwrap()
            .harness_session_id
    }
}

#[tokio::test]
async fn a_closed_adapter_resumes_the_session_the_first_turn_started() {
    let (f, thread, other) = fixture().await;

    let (how, session) = f.session_of_a_turn(&thread).await;
    assert_eq!(how, "new");
    assert_eq!(f.recorded(&thread).await.as_deref(), Some(session.as_str()));

    // The adapter is still open: the next turn runs in the same session.
    assert_eq!(
        f.session_of_a_turn(&thread).await,
        ("new".into(), session.clone())
    );

    f.sessions.terminate(&thread).await.unwrap();
    assert_eq!(
        f.session_of_a_turn(&thread).await,
        ("resume".into(), session.clone())
    );

    let (how, own) = f.session_of_a_turn(&other).await;
    assert_eq!(how, "new");
    assert_ne!(own, session, "two threads share one session");

    f.sessions.close_all().await.unwrap();
    f.runtime.storage_for_test().close().await.unwrap();
}

/// A first turn whose adapter had to be terminated never ended, so its
/// session is not recorded: the next turn opens a new one rather than
/// resuming an id the harness may never have stored.
#[tokio::test]
async fn a_first_turn_stopped_by_termination_records_no_session() {
    let (f, thread, _) = fixture().await;

    let hung = f.start(&thread, "ignore-cancel").await;
    let outcome = PlannerTurn::stop(
        f.runtime.storage_for_test(),
        f.handles.clone(),
        f.sessions.clone(),
        &hung,
        Actor::user("local"),
    )
    .await
    .unwrap();
    assert_eq!(outcome, StopOutcome::Cancelled);
    assert_eq!(f.wait_for_terminal(&hung).await, "Cancelled");
    assert_eq!(f.recorded(&thread).await, None);

    let (how, _) = f.session_of_a_turn(&thread).await;
    assert_eq!(how, "new");
    // The new session never heard the first message, so its turn carries it.
    let reply = f.last_reply(&thread).await;
    assert!(reply.contains("The person: ignore-cancel"), "{reply}");
    // Told once: the next turn is in a session that knows.
    f.session_of_a_turn(&thread).await;
    let reply = f.last_reply(&thread).await;
    assert!(!reply.contains("The person: ignore-cancel"), "{reply}");

    f.sessions.close_all().await.unwrap();
    f.runtime.storage_for_test().close().await.unwrap();
}
