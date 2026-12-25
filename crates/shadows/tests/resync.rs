//! Durable replay, then a no-gap handoff to live, then
//! de-duplication by durable sequence.
//!
//! The first two tests own the replay half — what a cursor means and what
//! reading after one returns. The rest own the half that cannot be checked by
//! reading storage at all: that the live subscriptions exist *before* the
//! replay is read, so nothing published or committed during the replay falls
//! into the gap between the two; that a durable event committed after the
//! handoff reaches the open stream exactly once; and that a stream carries only
//! its own thread.

use std::sync::Arc;
use std::time::Duration;

use shadows_agent::events::HarnessEvent;
use shadows_core::Actor;
use shadows_core::OperationId;
use shadows_core::Project;
use shadows_core::testing::CommandContext;
use shadows_core::testing::EventCursor;
use shadows_core::testing::LiveHandles;
use shadows_core::testing::NewThreadEntry;
use shadows_core::testing::Runtime;
use shadows_core::testing::Storage;
use shadows_core::{AppCore, CoreParts};
use shadows_core::{PlanningThread, ThreadEntryKind, ThreadId};
use shadows_http::AppState;
use tokio_stream::StreamExt;
use tower::ServiceExt;

use shadows_core::testing::acp;

/// A project and a planning thread, which between them have already written
/// two durable events: `ProjectCreated` (no thread) and `PlanningThreadCreated`.
async fn seed(storage: &std::sync::Arc<Storage>) -> (Project, PlanningThread) {
    let params = serde_json::json!({ "slug": "demo" });
    let ctx = CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: "c1".into(),
        command_kind: "project.create".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("project.create", &params),
    };
    let dir = shadows_core::testing::ProjectDirectory::resolve(&std::env::temp_dir()).unwrap();
    let project = shadows_core::testing::create_project(
        storage,
        &ctx,
        "demo",
        "Demo",
        &dir,
        &shadows_agent::policy::default_modes(),
    )
    .await
    .unwrap();
    let tctx = CommandContext {
        command_id: "c2".into(),
        command_kind: "thread.create".into(),
        request_fingerprint: CommandContext::fingerprint("thread.create", &params),
        ..ctx
    };
    let thread = shadows_core::Threads::create_planning_thread_for_test(
        storage,
        &tctx,
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();
    (project, thread)
}

fn user_message(body: &str) -> NewThreadEntry<'_> {
    NewThreadEntry {
        kind: ThreadEntryKind::UserMessage,
        author: Actor::user("local"),
        body,
        refs: &[],
        card: None,
        operation_id: None,
    }
}

/// Reading after a cursor returns exactly the events the client has
/// not seen, in sequence order, with no gap and no repeat.
#[tokio::test]
async fn reading_after_a_cursor_returns_the_unseen_tail_in_order() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;

    let mid = shadows_core::Events::current_cursor_for_test(&storage)
        .await
        .unwrap();

    for body in ["one", "two", "three"] {
        shadows_core::Threads::append_thread_entry_for_test(
            &storage,
            &thread.id,
            user_message(body),
        )
        .await
        .unwrap();
    }

    let tail =
        shadows_core::Events::read_events_after_for_test(storage.clone(), mid, &thread.id, 100)
            .await
            .unwrap();
    assert_eq!(tail.len(), 3, "exactly the events after the cursor");
    let seqs: Vec<i64> = tail.iter().map(|e| e.seq).collect();
    let mut sorted = seqs.clone();
    sorted.sort();
    assert_eq!(seqs, sorted, "events arrive in sequence order");
    assert!(tail.iter().all(|e| e.kind == "ThreadEntryAppended"));

    // Re-reading from the same cursor is idempotent.
    let again =
        shadows_core::Events::read_events_after_for_test(storage.clone(), mid, &thread.id, 100)
            .await
            .unwrap();
    assert_eq!(seqs, again.iter().map(|e| e.seq).collect::<Vec<_>>());

    // Reading after the last delivered seq returns nothing.
    let after_all = EventCursor(*seqs.last().unwrap());
    assert!(
        shadows_core::Events::read_events_after_for_test(
            storage.clone(),
            after_all,
            &thread.id,
            100
        )
        .await
        .unwrap()
        .is_empty()
    );

    storage.close().await.unwrap();
}

/// A cursor from before any event returns the whole thread history.
#[tokio::test]
async fn a_zero_cursor_replays_the_whole_thread() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;
    shadows_core::Threads::append_thread_entry_for_test(&storage, &thread.id, user_message("hi"))
        .await
        .unwrap();

    let all = shadows_core::Events::read_events_after_for_test(
        storage.clone(),
        EventCursor(0),
        &thread.id,
        100,
    )
    .await
    .unwrap();
    assert_eq!(all.len(), 2, "thread creation and the entry");
    assert_eq!(all[0].kind, "PlanningThreadCreated");
    assert_eq!(all[1].kind, "ThreadEntryAppended");

    storage.close().await.unwrap();
}

/// The handoff from replay to live delivery must leave no gap.
///
/// The subscription is taken while the handler is still running, before a
/// single durable row is read. This test publishes a live item in the window
/// the replay occupies: on a `#[tokio::test]` current-thread runtime the task
/// that performs the replay cannot have been polled yet when `subscribe`
/// returns, so an implementation that subscribes after the replay has no
/// receiver at that instant and loses the item outright. Here it must both
/// accept the send and deliver it after the handoff marker.
#[tokio::test]
async fn an_event_published_during_the_replay_survives_the_handoff() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;
    for body in ["one", "two"] {
        shadows_core::Threads::append_thread_entry_for_test(
            &storage,
            &thread.id,
            user_message(body),
        )
        .await
        .unwrap();
    }
    let live = Live::start(storage.clone()).await;
    let mut stream = live.open(&thread.id).await;

    // No await between the line above and this one: the replay task has not
    // run. If the subscription were taken inside it, there would be no
    // receiver here and this send would fail.
    live.bus
        .send(delta(&thread.id, "during-replay"))
        .expect("the live subscription must exist before the replay is read");

    let text = stream.read_until("during-replay").await;

    let durable = text.find("event: durable").expect("durable replay first");
    let caught_up = text
        .find("event: caught-up")
        .expect("then the handoff marker");
    let live_at = text.find("during-replay").unwrap();
    assert!(
        durable < caught_up && caught_up < live_at,
        "replay, then handoff, then live: {text}"
    );
    assert_eq!(
        text.matches("event: durable").count(),
        3,
        "thread creation and both entries replay exactly once: {text}"
    );

    storage.close().await.unwrap();
}

/// Live publication after commit, seen from the stream: a durable
/// event committed after the handoff reaches a connected client, with its
/// `seq`, without reconnecting.
#[tokio::test]
async fn a_durable_event_committed_after_the_handoff_arrives_live() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;
    let live = Live::start(storage.clone()).await;
    let mut stream = live.open(&thread.id).await;
    stream.read_until("event: caught-up").await;

    shadows_core::Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        user_message("after the handoff"),
    )
    .await
    .unwrap();
    let seq = shadows_core::Events::current_cursor_for_test(&storage)
        .await
        .unwrap()
        .0;

    let text = stream.read_until(&format!("\"seq\":{seq}")).await;
    assert_eq!(durable_seqs(&text).last(), Some(&seq), "{text}");

    storage.close().await.unwrap();
}

/// The handoff for durable events leaves no gap. The entry is committed
/// after both live subscriptions exist and before the replay task has run, so
/// it is reachable from both the replay and the live phase's re-read. It must
/// arrive exactly once: not lost between them, and not repeated by both.
#[tokio::test]
async fn a_durable_event_committed_during_the_replay_arrives_exactly_once() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;
    let live = Live::start(storage.clone()).await;
    let mut stream = live.open(&thread.id).await;

    shadows_core::Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        user_message("during the replay"),
    )
    .await
    .unwrap();
    let seq = shadows_core::Events::current_cursor_for_test(&storage)
        .await
        .unwrap()
        .0;

    // A marker committed after the handoff: once it is read, the replay, the
    // handoff and the live re-read triggered by the first commit have all had
    // their turn, so any repeat would already be on the stream.
    stream.read_until("event: caught-up").await;
    shadows_core::Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        user_message("marker"),
    )
    .await
    .unwrap();
    let marker = shadows_core::Events::current_cursor_for_test(&storage)
        .await
        .unwrap()
        .0;
    let text = stream.read_until(&format!("\"seq\":{marker}")).await;

    let seqs = durable_seqs(&text);
    assert_eq!(
        seqs.iter().filter(|s| **s == seq).count(),
        1,
        "the entry is delivered once: {text}"
    );
    let mut deduped = seqs.clone();
    deduped.dedup();
    assert_eq!(seqs, deduped, "no durable event is repeated: {text}");

    storage.close().await.unwrap();
}

/// A client that reconnects with the last `seq` it applied
/// resumes exactly there. It is sent every durable event after that `seq`,
/// in order, and none it already had; `caught-up` then names the last.
#[tokio::test]
async fn a_reconnect_with_after_resumes_exactly_where_the_client_stopped() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;
    shadows_core::Threads::append_thread_entry_for_test(
        &storage,
        &thread.id,
        user_message("before"),
    )
    .await
    .unwrap();
    let live = Live::start(storage.clone()).await;

    let mut first = live.open(&thread.id).await;
    let seen = durable_seqs(&first.read_until("event: caught-up").await);
    let stopped_at = *seen.last().expect("the replay sent the thread's events");
    drop(first);

    for body in ["while away", "and again"] {
        shadows_core::Threads::append_thread_entry_for_test(
            &storage,
            &thread.id,
            user_message(body),
        )
        .await
        .unwrap();
    }
    let missed: Vec<i64> = shadows_core::Events::read_events_after_for_test(
        storage.clone(),
        EventCursor(stopped_at),
        &thread.id,
        100,
    )
    .await
    .unwrap()
    .iter()
    .map(|e| e.seq)
    .collect();
    assert_eq!(missed.len(), 2, "two events happened while away");

    let mut again = live.open_after(&thread.id, stopped_at).await;
    let text = again.read_until("event: caught-up").await;
    assert_eq!(
        durable_seqs(&text),
        missed,
        "exactly the missed events, in order: {text}"
    );
    let caught_up = text
        .split("\n\n")
        .find(|frame| frame.lines().any(|l| l == "event: caught-up"))
        .and_then(|frame| frame.lines().find_map(|l| l.strip_prefix("data: ")))
        .map(|data| serde_json::from_str::<serde_json::Value>(data).unwrap())
        .unwrap();
    assert_eq!(caught_up["seq"], *missed.last().unwrap(), "{text}");

    storage.close().await.unwrap();
}

/// A subscription names one thread. Another thread's transient items are not
/// delivered to it, while its own are.
#[tokio::test]
async fn a_subscriber_receives_only_its_own_threads_live_items() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (project, thread_a) = seed(&storage).await;
    let thread_b = shadows_core::Threads::create_planning_thread_for_test(
        &storage,
        &thread_ctx("c3"),
        &project.id,
        "B",
        "claude-code",
        None,
    )
    .await
    .unwrap();
    let live = Live::start(storage.clone()).await;
    let mut stream = live.open(&thread_a.id).await;
    stream.read_until("event: caught-up").await;

    // Sent in this order on one broadcast channel, so B's item would be read
    // first if it were forwarded at all.
    live.bus.send(delta(&thread_b.id, "for-thread-b")).unwrap();
    live.bus.send(delta(&thread_a.id, "for-thread-a")).unwrap();

    let text = stream.read_until("for-thread-a").await;
    assert!(
        !text.contains("for-thread-b"),
        "thread B's item reached thread A: {text}"
    );

    storage.close().await.unwrap();
}

/// Event scope, seen from the client: an operation's
/// transitions reach its thread's stream as `durable` events — the start in the
/// replay, the terminal transition live.
#[tokio::test]
async fn operation_transitions_reach_their_threads_stream() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let (_project, thread) = seed(&storage).await;
    let live = Live::start(storage.clone()).await;
    let runtime = live.runtime.instance_id();
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread.id, runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, runtime)
        .await
        .unwrap();

    let mut stream = live.open(&thread.id).await;
    let replayed = stream.read_until("event: caught-up").await;
    assert!(
        durable_kinds(&replayed).contains(&"OperationStarted".to_string()),
        "the start replays on the thread's stream: {replayed}"
    );

    shadows_core::Turns::mark_operation_completed_for_test(
        &storage,
        &op,
        serde_json::json!({}),
        &Default::default(),
    )
    .await
    .unwrap();
    let text = stream.read_until("OperationCompleted").await;
    assert_eq!(
        durable_kinds(&text).last().map(String::as_str),
        Some("OperationCompleted"),
        "the terminal transition arrives live as a durable event: {text}"
    );

    storage.close().await.unwrap();
}

/// Every `durable` event's `kind`, in the order the stream delivered them.
fn durable_kinds(text: &str) -> Vec<String> {
    text.split("\n\n")
        .filter(|frame| frame.lines().any(|l| l == "event: durable"))
        .filter_map(|frame| frame.lines().find_map(|l| l.strip_prefix("data: ")))
        .map(|data| {
            let event: serde_json::Value = serde_json::from_str(data).unwrap();
            event["kind"].as_str().unwrap().to_string()
        })
        .collect()
}

/// The daemon's state as `subscribe` sees it, with a bus the test publishes on.
struct Live {
    state: AppState,
    runtime: Arc<Runtime>,
    bus: tokio::sync::broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    // Held for the whole test: a dropped sender reads as a stopping daemon,
    // which ends the live phase the test is waiting on.
    _stopping: tokio::sync::watch::Sender<bool>,
}

impl Live {
    async fn start(storage: Arc<Storage>) -> Self {
        let (runtime, _report) = shadows_core::AppCore::runtime_for_tests(storage.clone())
            .await
            .unwrap();
        let runtime = Arc::new(runtime);
        let (bus, _) = tokio::sync::broadcast::channel(64);
        let (stopping, shutdown) = tokio::sync::watch::channel(false);
        let state = AppState {
            core: AppCore::assemble(CoreParts {
                operations: shadows_core::AppCore::operations_for_tests(storage.clone()),
                secrets: shadows_core::testing::secrets(storage.clone(), None),
                sessions: acp::fake_sessions(storage.clone()),
                storage,
                runtime: runtime.clone(),
                handles: Arc::new(LiveHandles::default()),
                bus: bus.clone(),
                ui: tokio::sync::broadcast::channel(16).0,
                mcp_url: acp::MCP_URL.to_string(),
            }),
            allowed_origins: Vec::new(),
            shutdown,
        };
        Live {
            state,
            runtime,
            bus,
            _stopping: stopping,
        }
    }

    /// Subscribes from the beginning of the thread. The replay task has not
    /// run when this returns.
    async fn open(&self, thread_id: &ThreadId) -> Stream {
        self.open_after(thread_id, 0).await
    }

    /// Subscribes as a client that has already applied every event up to
    /// `after`, as one reconnecting does.
    async fn open_after(&self, thread_id: &ThreadId, after: i64) -> Stream {
        let response = shadows_http::router(
            self.state.clone(),
            axum::Router::new(),
            shadows_http::DeadlinePool::new(),
        )
        .oneshot(
            axum::http::Request::builder()
                .uri(format!(
                    "/api/subscribe?thread_id={thread_id}&after={after}"
                ))
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        Stream {
            body: response.into_body().into_data_stream(),
            text: String::new(),
        }
    }
}

struct Stream {
    body: axum::body::BodyDataStream,
    text: String,
}

impl Stream {
    /// Reads until `needle` has arrived; returns everything read so far.
    async fn read_until(&mut self, needle: &str) -> String {
        while !self.text.contains(needle) {
            let chunk = tokio::time::timeout(Duration::from_secs(10), self.body.next())
                .await
                .unwrap_or_else(|_| panic!("stalled before {needle:?}: {}", self.text))
                .expect("the stream ended early")
                .unwrap();
            self.text.push_str(std::str::from_utf8(&chunk).unwrap());
        }
        self.text.clone()
    }
}

fn delta(thread_id: &ThreadId, text: &str) -> (ThreadId, OperationId, HarnessEvent) {
    (
        thread_id.clone(),
        OperationId::from_literal("op-live"),
        HarnessEvent::Chunk {
            message_id: None,
            text: text.into(),
            said: 0,
        },
    )
}

fn thread_ctx(command_id: &str) -> CommandContext {
    let params = serde_json::json!({ "title": command_id });
    CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: command_id.into(),
        command_kind: "thread.create".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("thread.create", &params),
    }
}

/// Every `durable` event's `seq`, in the order the stream delivered them.
fn durable_seqs(text: &str) -> Vec<i64> {
    text.split("\n\n")
        .filter(|frame| frame.lines().any(|l| l == "event: durable"))
        .filter_map(|frame| frame.lines().find_map(|l| l.strip_prefix("data: ")))
        .map(|data| {
            let event: serde_json::Value = serde_json::from_str(data).unwrap();
            event["seq"].as_i64().unwrap()
        })
        .collect()
}
