use shadows_agent::AccountKey;
use shadows_agent::CliAccount;
use shadows_agent::events::{AccountLimits, LimitCut, LimitWindow, TurnObservation};
use shadows_core::Actor;
use shadows_core::AppCore;
use shadows_core::BegunBy;
use shadows_core::OperationId;
use shadows_core::RuntimeInstanceId;
use shadows_core::SignInState;
use shadows_core::StopCause;
use shadows_core::StorageError;
use shadows_core::ThreadId;
use shadows_core::Turns;
use shadows_core::testing::CommandContext;
use shadows_core::testing::FailureStage;
use shadows_core::testing::Harness;
use shadows_core::testing::NewTurn;
use shadows_core::testing::Storage;

async fn fixture() -> (
    tempfile::TempDir,
    std::sync::Arc<Storage>,
    RuntimeInstanceId,
    ThreadId,
) {
    let tmp = tempfile::tempdir().unwrap();
    let storage = std::sync::Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let runtime =
        shadows_core::testing::Runtime::register_runtime_instance_for_test(&storage, "test")
            .await
            .unwrap();
    let dir = shadows_core::testing::ProjectDirectory::resolve(tmp.path()).unwrap();
    let params = serde_json::json!({ "slug": "demo" });
    let ctx = shadows_core::testing::CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: "c1".into(),
        command_kind: "project.create".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("project.create", &params),
    };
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
    let tctx = shadows_core::testing::CommandContext {
        command_id: "c2".into(),
        command_kind: "thread.create".into(),
        request_fingerprint: CommandContext::fingerprint("thread.create", &params),
        ..ctx
    };
    let thread = shadows_core::Threads::create_planning_thread_for_test(
        &storage,
        &tctx,
        &project.id,
        "T",
        "claude-code",
        None,
    )
    .await
    .unwrap();
    (tmp, storage, runtime, thread.id)
}

/// TX #1 persists Pending before anything spawns. A Pending
/// Operation is a durable attempt that has not yet claimed a running process.
#[tokio::test]
async fn phase_one_persists_pending_before_anything_spawns() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();

    let loaded = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(loaded.status_kind, "Pending");
    assert!(
        loaded.started_at.is_none(),
        "Pending must not claim a start time"
    );
    assert!(loaded.finished_at.is_none());

    storage.close().await.unwrap();
}

/// The words are the ones the Claude Code adapter answers with.
#[tokio::test]
async fn a_turn_that_stopped_says_why() {
    let (_t, storage, runtime, thread) = fixture().await;
    let running = async || {
        let op = Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
        Turns::mark_operation_started_for_test(&storage, &op, &runtime)
            .await
            .unwrap();
        op
    };
    let cause = async |op: &OperationId| {
        let read = Turns::get_operation_for_test(&storage, op).await.unwrap();
        let listed = Turns::list_operations_for_thread_for_test(&storage, &thread)
            .await
            .unwrap();
        let listed = listed.into_iter().find(|listed| listed.id == *op).unwrap();
        assert_eq!(read.stop_cause, listed.stop_cause);
        read.stop_cause
    };

    for (words, expected) in [
        ("Authentication required", StopCause::SignIn),
        ("Internal error: API Error: 500", StopCause::Other),
    ] {
        let op = running().await;
        assert_eq!(cause(&op).await, None, "a running turn has not stopped");
        Turns::mark_operation_failed_for_test(&storage, &op, FailureStage::Run, words)
            .await
            .unwrap();
        assert_eq!(cause(&op).await, Some(expected), "{words}");
    }
    let cut = running().await;
    let limit = cut_on(&account("a"));
    Turns::mark_operation_cut_for_test(&storage, &cut, "You've hit your limit", &limit)
        .await
        .unwrap();
    assert_eq!(cause(&cut).await, Some(StopCause::Limit));

    // The person's Stop is no failure, even when the adapter died of it.
    let stopped = async |by: Actor, dies: bool| {
        let op = running().await;
        Turns::request_cancellation_for_test(&storage, &op, by)
            .await
            .unwrap();
        if dies {
            let words = "the harness exited during the turn";
            Turns::mark_operation_failed_for_test(&storage, &op, FailureStage::Run, words).await
        } else {
            Turns::mark_operation_cancelled_for_test(&storage, &op).await
        }
        .unwrap();
        cause(&op).await
    };
    for dies in [false, true] {
        assert_eq!(stopped(Actor::user("local"), dies).await, None);
        // Shadows closing stops a turn too, and nobody asked it to.
        assert_eq!(
            stopped(Actor::system(), dies).await,
            Some(StopCause::Restart)
        );
    }

    let lost = running().await;
    let next = shadows_core::testing::Runtime::register_runtime_instance_for_test(&storage, "next")
        .await
        .unwrap();
    AppCore::operations_for_tests(storage.clone())
        .recover_for_test(&next)
        .await
        .unwrap();
    assert_eq!(cause(&lost).await, Some(StopCause::Restart));
    storage.close().await.unwrap();
}

/// The Pending -> Running transition is an exact CAS. It
/// must not fire against an operation owned by a different runtime, and it must
/// not fire twice.
#[tokio::test]
async fn the_running_transition_is_an_exact_compare_and_swap() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();

    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();
    assert_eq!(
        shadows_core::Turns::get_operation_for_test(&storage, &op)
            .await
            .unwrap()
            .status_kind,
        "Running"
    );

    let again = shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime).await;
    assert!(
        matches!(again, Err(StorageError::TransitionConflict { .. })),
        "a second Running transition must be refused"
    );
    assert_eq!(
        shadows_core::Turns::get_operation_for_test(&storage, &op)
            .await
            .unwrap()
            .status_kind,
        "Running",
        "the refused second transition must leave the stored row unchanged"
    );

    let other_runtime =
        shadows_core::testing::Runtime::register_runtime_instance_for_test(&storage, "other")
            .await
            .unwrap();
    let op2 = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    let wrong_owner =
        shadows_core::Turns::mark_operation_started_for_test(&storage, &op2, &other_runtime).await;
    assert!(
        matches!(wrong_owner, Err(StorageError::TransitionConflict { .. })),
        "a runtime must not start an operation it does not own"
    );
    assert_eq!(
        shadows_core::Turns::get_operation_for_test(&storage, &op2)
            .await
            .unwrap()
            .status_kind,
        "Pending",
        "the refused wrong-owner transition must leave the stored row unchanged"
    );

    storage.close().await.unwrap();
}

/// Prepare failure is not spawn failure: the process never existed.
/// Keeping them distinct is what makes a diagnosis possible later.
#[tokio::test]
async fn prepare_failure_and_spawn_failure_are_distinguishable() {
    let (_t, storage, runtime, thread) = fixture().await;

    let prepared =
        shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
    shadows_core::Turns::mark_operation_failed_for_test(
        &storage,
        &prepared,
        FailureStage::Prepare,
        "harness executable not found",
    )
    .await
    .unwrap();
    let a = shadows_core::Turns::get_operation_for_test(&storage, &prepared)
        .await
        .unwrap();
    assert_eq!(a.status_kind, "Failed");
    assert_eq!(a.failure_stage.as_deref(), Some("Prepare"));
    assert!(a.started_at.is_none(), "nothing ever started");

    let spawned =
        shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
    shadows_core::Turns::mark_operation_failed_for_test(
        &storage,
        &spawned,
        FailureStage::Spawn,
        "os refused to start the process",
    )
    .await
    .unwrap();
    let b = shadows_core::Turns::get_operation_for_test(&storage, &spawned)
        .await
        .unwrap();
    assert_eq!(b.failure_stage.as_deref(), Some("Spawn"));

    storage.close().await.unwrap();
}

/// Terminal states never transition again. A retry creates a new
/// Operation; it does not revive an old one.
#[tokio::test]
async fn a_terminal_operation_never_transitions_again() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_completed_for_test(
        &storage,
        &op,
        serde_json::json!({ "ok": true }),
        &Default::default(),
    )
    .await
    .unwrap();

    let err = shadows_core::Turns::mark_operation_failed_for_test(
        &storage,
        &op,
        FailureStage::Spawn,
        "too late",
    )
    .await;
    assert!(matches!(err, Err(StorageError::TransitionConflict { .. })));
    assert_eq!(
        shadows_core::Turns::get_operation_for_test(&storage, &op)
            .await
            .unwrap()
            .status_kind,
        "Completed",
        "the refused post-terminal transition must leave the stored row unchanged"
    );

    storage.close().await.unwrap();
}

/// Every transition appends its durable event in the same transaction.
/// Cross-cutting rule 5. Ordered by the explicit durable sequence, never by
/// `rowid` or insertion order (CLAUDE.md).
#[tokio::test]
async fn every_transition_appends_its_event_atomically() {
    let (_t, storage, runtime, thread) = fixture().await;
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM durable_event")
        .fetch_one(storage.reader())
        .await
        .unwrap();

    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_completed_for_test(
        &storage,
        &op,
        serde_json::json!({}),
        &Default::default(),
    )
    .await
    .unwrap();

    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM durable_event WHERE operation_id = ? ORDER BY seq")
            .bind(op.as_str())
            .fetch_all(storage.reader())
            .await
            .unwrap();
    assert_eq!(
        kinds,
        vec!["OperationCreated", "OperationStarted", "OperationCompleted"]
    );

    // Scoping the assertion to this operation's own rows cannot see an event
    // written against no operation at all, or against the wrong one — both of which leave `kinds`
    // exactly right while the journal has grown by more than these three.
    let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM durable_event")
        .fetch_one(storage.reader())
        .await
        .unwrap();
    assert_eq!(
        after,
        before + 3,
        "three transitions must append exactly three events to the whole journal"
    );

    storage.close().await.unwrap();
}

/// The request and the terminal state are two separate facts in two
/// separate transactions. A request alone leaves the operation non-terminal.
#[tokio::test]
async fn a_cancellation_request_does_not_make_an_operation_terminal() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();

    shadows_core::Turns::request_cancellation_for_test(&storage, &op, Actor::user("local"))
        .await
        .unwrap();

    let loaded = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(
        loaded.status_kind, "Running",
        "a request is not a terminal state"
    );
    assert!(loaded.cancel_requested_at.is_some());
    assert!(loaded.finished_at.is_none());

    storage.close().await.unwrap();
}

#[tokio::test]
async fn cancelled_is_written_after_confirmation_and_closes_the_operation() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::request_cancellation_for_test(&storage, &op, Actor::user("local"))
        .await
        .unwrap();

    shadows_core::Turns::mark_operation_cancelled_for_test(&storage, &op)
        .await
        .unwrap();

    let loaded = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(loaded.status_kind, "Cancelled");
    assert!(loaded.finished_at.is_some());
    assert!(
        loaded.cancel_requested_at.is_some(),
        "the request is retained as history"
    );

    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM durable_event WHERE operation_id = ? ORDER BY seq")
            .bind(op.as_str())
            .fetch_all(storage.reader())
            .await
            .unwrap();
    assert_eq!(
        kinds,
        vec![
            "OperationCreated",
            "OperationStarted",
            "OperationCancellationRequested",
            "OperationCancelled"
        ]
    );

    storage.close().await.unwrap();
}

/// A process that exited on its own before cancellation took
/// termination ownership is Completed by its own exit, not Cancelled. Shadows
/// does not claim to have stopped something that had already stopped.
#[tokio::test]
async fn a_natural_exit_wins_over_an_in_flight_cancellation() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::request_cancellation_for_test(&storage, &op, Actor::user("local"))
        .await
        .unwrap();

    // The process exits before containment takes ownership.
    shadows_core::Turns::mark_operation_completed_for_test(
        &storage,
        &op,
        serde_json::json!({ "ok": true }),
        &Default::default(),
    )
    .await
    .unwrap();

    let loaded = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(loaded.status_kind, "Completed");
    assert!(
        loaded.cancel_requested_at.is_some(),
        "a terminal non-cancelled status may retain request metadata as history"
    );

    // The late Cancelled must not overwrite it.
    let late = shadows_core::Turns::mark_operation_cancelled_for_test(&storage, &op).await;
    assert!(matches!(late, Err(StorageError::TransitionConflict { .. })));

    storage.close().await.unwrap();
}

/// If termination cannot be confirmed, the request is
/// preserved and Cancelled is NOT written. The operation stays non-terminal
/// until recovery can make an honest Interrupted transition.
#[tokio::test]
async fn unconfirmed_termination_leaves_the_operation_non_terminal() {
    let (_t, storage, runtime, thread) = fixture().await;
    let op = shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &op, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::request_cancellation_for_test(&storage, &op, Actor::user("local"))
        .await
        .unwrap();

    // Termination failed: the daemon simply does not call mark_operation_cancelled.
    let loaded = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(loaded.status_kind, "Running");

    // A later runtime resolves it honestly, and to Interrupted, not Cancelled,
    // because the final process outcome is unknown after a crash.
    let next = shadows_core::testing::Runtime::register_runtime_instance_for_test(&storage, "next")
        .await
        .unwrap();
    let report = shadows_core::AppCore::operations_for_tests(storage.clone())
        .recover_for_test(&next)
        .await
        .unwrap();
    assert_eq!(report.interrupted, vec![op.clone()]);
    let after = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(after.status_kind, "Interrupted");
    assert!(
        after.cancel_requested_at.is_some(),
        "the request stays visible on the interrupted record"
    );

    storage.close().await.unwrap();
}

/// Every operation event carries its operation's
/// thread, not only its operation — otherwise the thread cursor a client
/// follows never selects it. All seven operation event kinds are
/// produced here, across four operations, and every one must name the thread.
#[tokio::test]
async fn every_operation_event_is_scoped_to_its_thread() {
    let (_t, storage, runtime, thread) = fixture().await;

    let completed =
        shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &completed, &runtime)
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_completed_for_test(
        &storage,
        &completed,
        serde_json::json!({}),
        &Default::default(),
    )
    .await
    .unwrap();

    let failed =
        shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
    shadows_core::Turns::mark_operation_failed_for_test(
        &storage,
        &failed,
        FailureStage::Spawn,
        "no such file",
    )
    .await
    .unwrap();

    let cancelled =
        shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
    shadows_core::Turns::request_cancellation_for_test(&storage, &cancelled, Actor::user("local"))
        .await
        .unwrap();
    shadows_core::Turns::mark_operation_cancelled_for_test(&storage, &cancelled)
        .await
        .unwrap();

    let interrupted =
        shadows_core::Turns::create_pending_operation_for_test(&storage, &thread, &runtime)
            .await
            .unwrap();
    shadows_core::Turns::mark_operation_started_for_test(&storage, &interrupted, &runtime)
        .await
        .unwrap();
    let next = shadows_core::testing::Runtime::register_runtime_instance_for_test(&storage, "next")
        .await
        .unwrap();
    shadows_core::AppCore::operations_for_tests(storage.clone())
        .recover_for_test(&next)
        .await
        .unwrap();

    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT kind, thread_id FROM durable_event WHERE operation_id IS NOT NULL ORDER BY seq",
    )
    .fetch_all(storage.reader())
    .await
    .unwrap();
    let mut kinds: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
    kinds.sort();
    kinds.dedup();
    assert_eq!(
        kinds,
        vec![
            "OperationCancellationRequested",
            "OperationCancelled",
            "OperationCompleted",
            "OperationCreated",
            "OperationFailed",
            "OperationInterrupted",
            "OperationStarted",
        ],
        "every operation event kind was produced"
    );
    for (kind, thread_id) in &rows {
        assert_eq!(
            thread_id.as_deref(),
            Some(thread.as_str()),
            "{kind} must carry its operation's thread"
        );
    }

    storage.close().await.unwrap();
}

const CLAUDE: &str = "claude-code";

fn account(name: &str) -> AccountKey {
    let status = serde_json::json!({"authMethod": "claude.ai", "apiProvider": "firstParty",
        "email": format!("{name}@example.com"), "orgId": "org-1"});
    AccountKey::from_claude_status(&status.to_string()).unwrap()
}

/// The turn machinery over one database: turns seeded as `Turns` commits them.
struct Limits {
    _tmp: tempfile::TempDir,
    storage: std::sync::Arc<Storage>,
    runtime: RuntimeInstanceId,
    thread: ThreadId,
    threads: std::cell::Cell<usize>,
}

impl Limits {
    async fn new() -> Self {
        let (_tmp, storage, runtime, thread) = fixture().await;
        Self {
            _tmp,
            storage,
            runtime,
            thread,
            threads: Default::default(),
        }
    }

    fn harness(&self) -> std::sync::Arc<Harness> {
        shadows_core::testing::acp::fake_sessions(self.storage.clone())
    }

    /// A `Pending` turn on a conversation of its own.
    async fn pending(&self, begun_by: BegunBy, account: &AccountKey) -> OperationId {
        let n = self.threads.replace(self.threads.get() + 1);
        let ctx = |kind: &str| CommandContext {
            agent: None,
            principal_kind: "User".into(),
            principal_id: "local".into(),
            command_id: format!("{kind}-{n}"),
            command_kind: kind.into(),
            command_schema_ver: 1,
            request_fingerprint: CommandContext::fingerprint(kind, &serde_json::json!(n)),
        };
        let project = shadows_core::Threads::turn_context_for_test(&self.storage, &self.thread)
            .await
            .unwrap()
            .project_id;
        let thread = shadows_core::Threads::create_planning_thread_for_test(
            &self.storage,
            &ctx("thread.create"),
            &project,
            "T",
            CLAUDE,
            None,
        )
        .await
        .unwrap()
        .id;
        let settings = shadows_core::testing::turn::default_turn_settings();
        let turn = NewTurn {
            aylul_usage: None,
            account: Some(account),
            begun_by,
            thread_id: &thread,
            runtime: &self.runtime,
            prompt: "go",
            attachments: &[],
            role: "Planner",
            harness_kind: CLAUDE,
            harness_path: "adapter",
            harness_version: "1",
            agent_path: "agent",
            agent_version: "1",
            settings: &settings,
            prompt_version: None,
            instructions_version: None,
            standards: &Default::default(),
            focus: None,
            dequeue: None,
        };
        shadows_core::Turns::start_turn_for_test(&self.storage, &ctx("turn.start"), turn)
            .await
            .unwrap()
            .operation_id
    }

    async fn run(&self, op: &OperationId) {
        shadows_core::Turns::mark_operation_started_for_test(&self.storage, op, &self.runtime)
            .await
            .unwrap();
    }

    async fn running(&self, begun_by: BegunBy, account: &AccountKey) -> OperationId {
        let op = self.pending(begun_by, account).await;
        self.run(&op).await;
        op
    }

    async fn complete(&self, op: &OperationId) {
        shadows_core::Turns::mark_operation_completed_for_test(
            &self.storage,
            op,
            serde_json::json!({}),
            &Default::default(),
        )
        .await
        .unwrap();
    }

    async fn cut(&self, op: &OperationId, cut: &LimitCut) {
        shadows_core::Turns::mark_operation_cut_for_test(&self.storage, op, "limit", cut)
            .await
            .unwrap();
    }

    async fn waits(&self, account: &AccountKey) -> bool {
        let mut conn = self.storage.reader().acquire().await.unwrap();
        Harness::waits_in(&mut conn, CLAUDE, Some(account))
            .await
            .unwrap()
            .is_some()
    }
}

fn cut_on(account: &AccountKey) -> LimitCut {
    LimitCut {
        resets_at: Some(1_795_479_600),
        reported: true,
        account: Some(account.clone()),
    }
}

#[tokio::test]
async fn a_limit_cut_is_kept_with_its_turn() {
    let fx = Limits::new().await;
    let a = account("a");
    let op = fx.running(BegunBy::Person, &a).await;
    fx.cut(&op, &cut_on(&a)).await;
    fx.storage.close().await.unwrap();

    let path = fx._tmp.path().join("s.sqlite3");
    let storage = std::sync::Arc::new(Storage::open(&path).await.unwrap());
    let read = shadows_core::Turns::get_operation_for_test(&storage, &op)
        .await
        .unwrap();
    assert_eq!(read.status_kind, "Failed");
    assert_eq!(read.failure_stage.as_deref(), Some("Run"));
    assert_eq!(read.limit, Some(cut_on(&a)));
    storage.close().await.unwrap();
}

#[tokio::test]
async fn the_reset_time_follows_the_rule() {
    let fx = Limits::new().await;
    let harness = fx.harness();
    let (a, b) = (account("a"), account("b"));
    const NOW: i64 = 1_000;
    const FIVE: i64 = 2_000;
    const SEVEN: i64 = 9_000;
    let window = |utilization, resets_at| {
        Some(LimitWindow {
            utilization,
            resets_at,
        })
    };
    let reported = harness.limit_cut(CLAUDE, Some(&a), Some(FIVE), NOW).await;
    let reported = reported.unwrap();
    assert_eq!((reported.resets_at, reported.reported), (Some(FIVE), true));
    assert_eq!(reported.account, Some(a.clone()));
    // A reported time already past is no time.
    let past = harness.limit_cut(CLAUDE, Some(&a), Some(NOW), NOW).await;
    assert_eq!(past.unwrap().resets_at, None);
    for (five_hour, seven_day, expected) in [
        (window(0.97, FIVE), window(0.92, SEVEN), Some(FIVE)),
        (window(1.0, FIVE), None, Some(FIVE)),
        (window(1.0, FIVE), window(1.0, SEVEN), Some(SEVEN)),
        (window(1.0, FIVE), window(0.99, SEVEN), Some(FIVE)),
        (window(0.5, FIVE), None, None),
        (window(1.0, NOW - 1), None, None),
    ] {
        let limits = AccountLimits {
            five_hour,
            seven_day,
            observed_at: "2026-12-23T10:00:00Z".into(),
        };
        harness
            .record_limits(CLAUDE, Some(&a), &limits)
            .await
            .unwrap();
        let cut = harness
            .limit_cut(CLAUDE, Some(&a), None, NOW)
            .await
            .unwrap();
        assert_eq!(
            (cut.resets_at, cut.reported),
            (expected, false),
            "{limits:?}"
        );
    }
    let full = AccountLimits {
        five_hour: window(1.0, FIVE),
        seven_day: None,
        observed_at: "2026-12-23T10:00:00Z".into(),
    };
    for stored in [Some(&b), None] {
        harness.record_limits(CLAUDE, stored, &full).await.unwrap();
    }
    for other in [Some(&a), None] {
        harness
            .record_limits(
                CLAUDE,
                Some(&a),
                &AccountLimits {
                    five_hour: window(0.1, FIVE),
                    ..full.clone()
                },
            )
            .await
            .unwrap();
        let cut = harness.limit_cut(CLAUDE, other, None, NOW).await.unwrap();
        assert_eq!(cut.resets_at, None, "another account's or an unknown one's");
    }
    fx.storage.close().await.unwrap();
}

#[tokio::test]
async fn an_account_waits_until_a_later_turn_completes() {
    let fx = Limits::new().await;
    let (a, b) = (account("a"), account("b"));
    let before = fx.running(BegunBy::Person, &a).await;
    let notice = fx.pending(BegunBy::Shadows, &a).await;
    let first = fx.running(BegunBy::Person, &a).await;
    // The provider's time is long past: time alone frees nothing.
    let passed = LimitCut {
        resets_at: Some(1),
        ..cut_on(&a)
    };
    fx.cut(&first, &passed).await;
    assert!(fx.waits(&a).await);
    assert!(!fx.waits(&b).await, "another account is free");

    fx.complete(&before).await;
    assert!(fx.waits(&a).await, "a turn running since before the cut");
    fx.run(&notice).await;
    fx.complete(&notice).await;
    assert!(
        fx.waits(&a).await,
        "a notice's turn that was already on its way"
    );
    let shadows = fx.running(BegunBy::Shadows, &a).await;
    fx.complete(&shadows).await;
    assert!(fx.waits(&a).await, "a turn Shadows began after it");
    let elsewhere = fx.running(BegunBy::Person, &b).await;
    fx.complete(&elsewhere).await;
    assert!(fx.waits(&a).await, "the person's on another account");

    let person = fx.running(BegunBy::Person, &a).await;
    fx.complete(&person).await;
    assert!(!fx.waits(&a).await, "the person's, begun after it");
    fx.storage.close().await.unwrap();
}

/// Claude Code answers yes for any sign-in left in its folder, one that ended too: only a turn
/// the provider answered shows that it works.
#[tokio::test]
async fn a_sign_in_counts_once_the_provider_answered_a_turn_on_it() {
    let fx = Limits::new().await;
    let harness = fx.harness();
    let (a, b) = (account("a"), account("b"));
    let says = |stored, account: Option<&AccountKey>| {
        let said = CliAccount {
            stored,
            how: None,
            key: account.cloned(),
        };
        harness.cli_says_for_test(CLAUDE, said);
    };
    let shown = async || {
        let read = harness.signed_in_account(CLAUDE).await.unwrap().sign_in;
        (
            read.state,
            read.worked_at.is_some(),
            read.refused_at.is_some(),
        )
    };
    says(Some(true), Some(&a));
    assert_eq!(shown().await, (SignInState::Unknown, false, false));

    let answered = fx.running(BegunBy::Person, &a).await;
    let seen = TurnObservation {
        context_used: Some(1),
        ..Default::default()
    };
    Turns::mark_operation_completed_for_test(&fx.storage, &answered, serde_json::json!({}), &seen)
        .await
        .unwrap();
    assert_eq!(shown().await, (SignInState::SignedIn, true, false));

    let refused = fx.running(BegunBy::Person, &a).await;
    let words = "Authentication required";
    Turns::mark_operation_failed_for_test(&fx.storage, &refused, FailureStage::Run, words)
        .await
        .unwrap();
    assert_eq!(shown().await, (SignInState::Unknown, false, true));

    says(Some(true), Some(&b));
    assert_eq!(
        shown().await,
        (SignInState::Unknown, false, false),
        "another account"
    );
    says(Some(false), None);
    assert_eq!(shown().await.0, SignInState::SignedOut);
    says(None, None);
    assert_eq!(shown().await.0, SignInState::Unknown, "a silent CLI");
    fx.storage.close().await.unwrap();
}
