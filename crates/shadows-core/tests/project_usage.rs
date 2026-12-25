//! What the usage report says of the projects' own turns, through real sessions of `fake_acp`.

use std::sync::Arc;
use std::time::Duration;

use shadows_core::testing::{LiveHandles, Storage, acp};
use shadows_core::{
    AppCore, CoreParts, OperationId, ProjectSession, ProjectTurns, SendTurn, ThreadId, TurnTotals,
    UsageReport,
};

struct World {
    storage: Arc<Storage>,
    core: Arc<AppCore>,
    thread: ThreadId,
    _directory: tempfile::TempDir,
}

impl World {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(
            Storage::open(&directory.path().join("usage.db"))
                .await
                .unwrap(),
        );
        let runtime = Arc::new(AppCore::runtime_for_tests(storage.clone()).await.unwrap().0);
        let core = AppCore::assemble(CoreParts {
            operations: AppCore::operations_for_tests(storage.clone()),
            secrets: shadows_core::testing::secrets(storage.clone(), None),
            storage: storage.clone(),
            runtime,
            sessions: acp::fake_sessions(storage.clone()),
            handles: Arc::new(LiveHandles::default()),
            bus: tokio::sync::broadcast::channel(64).0,
            ui: tokio::sync::broadcast::channel(32).0,
            mcp_url: acp::MCP_URL.into(),
        });
        let root = directory.path().to_str().unwrap();
        let project = core
            .project_lifecycle()
            .create("create".into(), "shop", "Shop", root)
            .await
            .unwrap()
            .id;
        let thread = core
            .threads()
            .create("thread".into(), &project, "Planner", None, None)
            .await
            .unwrap()
            .id;
        Self {
            storage,
            core,
            thread,
            _directory: directory,
        }
    }

    async fn send(&self, prompt: &str) -> OperationId {
        let turn = SendTurn {
            attachments: Vec::new(),
            command_id: uuid::Uuid::new_v4().to_string(),
            prompt: prompt.into(),
            model: "fake-large".into(),
            mode: "acceptEdits".into(),
            effort: Some("high".into()),
            focus: None,
            plan: None,
            client_tab: None,
        };
        self.core
            .turns()
            .send(self.thread.clone(), turn)
            .await
            .unwrap()
    }

    /// Waits until the turn stands at one of `statuses`.
    async fn until(&self, op: &OperationId, statuses: &[&str]) {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let row = shadows_core::Turns::get_operation_for_test(&self.storage, op)
                    .await
                    .unwrap();
                if statuses.contains(&row.status_kind.as_str()) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the turn reaches its status");
    }

    async fn report(&self) -> UsageReport {
        self.core
            .usage()
            .usage("2000-01-01T00:00:00Z", "2100-01-01T00:00:00Z")
            .await
            .unwrap()
    }

    async fn turns(&self) -> ProjectTurns {
        self.report().await.project_turns
    }

    async fn close(self) {
        self.core
            .shut_down(Duration::from_secs(5), std::future::pending())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn every_ending_of_a_planners_turn_is_counted_with_its_tokens() {
    let w = World::new().await;
    for (prompt, ending) in [
        ("turn-usage", "Completed"),
        ("turn-usage-refused", "Failed"),
        ("turn-usage-cancelled", "Failed"),
        ("hi", "Completed"),
    ] {
        let op = w.send(prompt).await;
        w.until(&op, &[ending]).await;
    }

    let report = w.report().await;
    assert!(report.by_provider.is_empty(), "none of it is AYLUL's");
    let turns = report.project_turns;
    let all = TurnTotals {
        turns: 4,
        unreported: 1,
        on_subscription: 0,
        tokens_in: 180,
        tokens_out: 12,
    };
    assert_eq!(turns.total, all);
    let [project] = turns.by_project.as_slice() else {
        panic!("one project");
    };
    assert_eq!((project.name.as_str(), &project.totals), ("Shop", &all));
    let [agent] = turns.by_agent.as_slice() else {
        panic!("one agent program and model");
    };
    assert_eq!(
        (agent.harness.as_str(), agent.model.as_str()),
        ("claude-code", "fake-large")
    );
    assert_eq!(turns.by_session[0].session, ProjectSession::Planner);
    w.close().await;
}

#[tokio::test]
async fn a_stopped_turn_is_counted_on_the_subscription_it_ran_on() {
    let w = World::new().await;
    let op = w.send("hang").await;
    w.until(&op, &["Running"]).await;
    sqlx::query("UPDATE agent_invocation SET account='a-subscription' WHERE operation_id=?")
        .bind(op.as_str())
        .execute(w.storage.reader())
        .await
        .unwrap();
    w.core.turns().stop(&op).await.unwrap();
    w.until(&op, &["Cancelled"]).await;

    let total = w.turns().await.total;
    assert_eq!(
        (total.turns, total.unreported, total.on_subscription),
        (1, 1, 1)
    );
    w.close().await;
}

#[tokio::test]
async fn a_turn_lost_with_its_runtime_is_counted_as_giving_no_numbers() {
    let w = World::new().await;
    let op = w.send("hang").await;
    w.until(&op, &["Running"]).await;
    assert_eq!(w.turns().await.total.turns, 0);

    // The next start of the daemon, over the same database.
    AppCore::runtime_for_tests(w.storage.clone()).await.unwrap();
    w.until(&op, &["Interrupted"]).await;
    let total = w.turns().await.total;
    assert_eq!((total.turns, total.unreported), (1, 1));
}
