use std::sync::Arc;

use core_db::{Storage, StorageError};
use core_usage::{ProjectSession, ProjectTurnRecord, TokenCounts, Usage, UsageError, UsageRecord};

fn record(id: &str, preset: &str, cost: f64) -> UsageRecord {
    UsageRecord {
        operation_id: id.into(),
        thread_id: "thread".into(),
        agent_slug: "agent".into(),
        provider_slug: "provider".into(),
        provider_name: "Historical provider".into(),
        label: None,
        preset: Some(preset.into()),
        model: "model".into(),
        tokens: Some(TokenCounts {
            input: 10,
            output: 4,
            cached_read: 20,
            cached_write: 30,
            total: 64,
        }),
        cost: Some((cost, "USD".into())),
    }
}

const SPENT_NOTHING_MEASURED: TokenCounts = TokenCounts {
    input: 0,
    output: 0,
    cached_read: 0,
    cached_write: 0,
    total: 0,
};

/// One planner turn of project `project` on Claude Code, that read `input` tokens.
fn project_turn(id: &str, project: &str, input: u64) -> ProjectTurnRecord {
    ProjectTurnRecord {
        operation_id: id.into(),
        thread_id: "thread".into(),
        project_id: project.into(),
        project_name: format!("{project} name"),
        session: ProjectSession::Planner,
        harness: "claude-code".into(),
        model: "opus".into(),
        on_subscription: true,
        tokens: Some(TokenCounts {
            input,
            output: 1,
            cached_read: 2,
            cached_write: 3,
            total: input + 6,
        }),
    }
}

async fn write_project_turn(storage: &Storage, record: ProjectTurnRecord, ts: &'static str) {
    storage
        .write_txn(move |conn| Box::pin(Usage::record_project_turn_in(conn, record, ts)))
        .await
        .unwrap();
}

async fn write(storage: &Storage, record: UsageRecord, ts: &'static str) {
    storage
        .write_txn(move |conn| Box::pin(Usage::record_in(conn, record, ts)))
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_keep_exact_endpoints_cache_counts_and_historical_metadata() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let usage = Usage::new(storage.clone());
    for (id, ts) in [
        ("before", "2026-01-01T00:00:00.099Z"),
        ("inside", "2026-01-01T00:00:00.100Z"),
        ("after", "2026-01-01T00:00:00.200Z"),
    ] {
        write(&storage, record(id, "anthropic", 0.2), ts).await;
    }
    let report = usage
        .usage("2026-01-01T00:00:00.100Z", "2026-01-01T00:00:00.200Z")
        .await
        .unwrap();
    let provider = &report.by_provider[0];
    assert_eq!(provider.requests, 1);
    assert_eq!(provider.tokens_in, 60);
    assert_eq!(provider.tokens_out, 4);
    assert_eq!(provider.provider_name, "Historical provider");
    assert_eq!(provider.cost, Some(0.2));
    assert_eq!(report.by_model[0].model, "model");

    storage.close().await.unwrap();
}

#[tokio::test]
async fn a_partial_cost_group_is_unknown_and_a_refused_write_rolls_back() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let usage = Usage::new(storage.clone());
    let ts = "2026-01-01T00:00:00Z";
    write(&storage, record("known", "anthropic", 0.2), ts).await;
    write(&storage, record("untrusted", "other", 999.0), ts).await;
    let error = storage
        .write_txn(move |conn| {
            Box::pin(async move {
                Usage::record_in(conn, record("rolled-back", "anthropic", 0.3), ts).await?;
                Usage::record_in(conn, record("known", "anthropic", 0.3), ts).await
            })
        })
        .await
        .unwrap_err();
    assert!(matches!(error, StorageError::Constraint(_)));
    let report = usage
        .usage("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(report.by_provider[0].requests, 2);
    assert_eq!(report.by_provider[0].cost, None);
    assert_eq!(report.by_provider[0].currency, None);

    storage.close().await.unwrap();
}

#[tokio::test]
async fn project_turns_group_by_project_agent_and_session_with_the_largest_first() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let usage = Usage::new(storage.clone());
    let ts = "2026-01-01T00:00:00Z";
    write(&storage, record("aylul", "anthropic", 0.2), ts).await;
    let small = project_turn("a", "small", 10);
    let large = ProjectTurnRecord {
        session: ProjectSession::Executor,
        harness: "codex".into(),
        model: "gpt".into(),
        ..project_turn("b", "large", 900)
    };
    write_project_turn(&storage, small, ts).await;
    write_project_turn(&storage, large, ts).await;
    // As much as the last one, so their keys decide between them.
    write_project_turn(&storage, project_turn("c", "equal", 10), ts).await;
    write_project_turn(
        &storage,
        project_turn("after", "large", 5),
        "2026-01-02T00:00:00Z",
    )
    .await;

    let report = usage.usage(ts, "2026-01-02T00:00:00Z").await.unwrap();
    let turns = report.project_turns;
    let projects: Vec<_> = (turns.by_project.iter())
        .map(|row| (row.project_id.as_str(), row.totals.tokens_in))
        .collect();
    assert_eq!(projects, [("large", 905), ("equal", 15), ("small", 15)]);
    let agents: Vec<_> = (turns.by_agent.iter())
        .map(|row| (row.harness.as_str(), row.model.as_str(), row.totals.turns))
        .collect();
    assert_eq!(agents, [("codex", "gpt", 1), ("claude-code", "opus", 2)]);
    let sessions: Vec<_> = (turns.by_session.iter())
        .map(|row| (row.session, row.totals.turns))
        .collect();
    assert_eq!(
        sessions,
        [(ProjectSession::Executor, 1), (ProjectSession::Planner, 2)]
    );
    assert_eq!((turns.total.tokens_in, turns.total.tokens_out), (935, 3));
    // AYLUL's own totals hold its turn alone.
    assert_eq!(report.by_provider.len(), 1);
    assert_eq!(report.by_provider[0].requests, 1);

    storage.close().await.unwrap();
}

#[tokio::test]
async fn a_turn_that_gave_no_numbers_is_said_and_its_account_is_never_guessed() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let usage = Usage::new(storage.clone());
    let ts = "2026-01-01T00:00:00Z";
    let silent = |id: &str, tokens| ProjectTurnRecord {
        tokens,
        on_subscription: false,
        ..project_turn(id, "p", 0)
    };
    write_project_turn(&storage, project_turn("told", "p", 10), ts).await;
    write_project_turn(&storage, silent("none", None), ts).await;
    // What a program says when nothing was measured.
    write_project_turn(&storage, silent("zeros", Some(SPENT_NOTHING_MEASURED)), ts).await;
    let aylul = UsageRecord {
        tokens: None,
        cost: None,
        ..record("aylul", "anthropic", 0.0)
    };
    write(&storage, aylul, ts).await;

    let report = usage.usage(ts, "2026-01-02T00:00:00Z").await.unwrap();
    let total = &report.project_turns.total;
    assert_eq!((total.turns, total.unreported), (3, 2));
    assert_eq!(total.tokens_in, 15);
    assert_eq!(total.on_subscription, 1);
    assert_eq!(report.by_provider[0].unreported, 1);
    assert_eq!(report.by_model[0].unreported, 1);

    storage.close().await.unwrap();
}

#[tokio::test]
async fn invalid_or_reversed_periods_keep_the_application_message() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let usage = Usage::new(storage.clone());
    for (from, to) in [
        ("bad", "2026-01-02T00:00:00Z"),
        ("2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z"),
    ] {
        let error = usage.usage(from, to).await.unwrap_err();
        assert!(matches!(error, UsageError::InvalidPeriod));
        assert_eq!(error.to_string(), "invalid profile: invalid usage period");
    }

    storage.close().await.unwrap();
}
