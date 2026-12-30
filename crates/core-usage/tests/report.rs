use std::sync::Arc;

use core_db::{Storage, StorageError};
use core_usage::{Usage, UsageError, UsageRecord, UsageTotals};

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
        input_tokens: Some(10),
        output_tokens: Some(4),
        cached_read_tokens: Some(20),
        cached_write_tokens: Some(30),
        total_tokens: Some(64),
        cost: Some((cost, "USD".into())),
    }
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
        .usage("2026-01-01T00:00:00.100Z", "2026-01-01T00:00:00.200Z", None)
        .await
        .unwrap();
    let totals = &report.totals;
    assert_eq!(totals.turns, 1);
    assert_eq!(
        (totals.tokens_in, totals.cache_read, totals.cache_write),
        (10, 20, 30)
    );
    assert_eq!(totals.tokens_out, 4);
    let cost = totals.cost.as_ref().unwrap();
    assert_eq!((cost.amount, cost.estimated), (0.2, false));
    let model = &report.agents[0].models[0];
    assert_eq!(model.model, "model");
    assert_eq!(model.provider_name, "Historical provider");

    storage.close().await.unwrap();
}

#[tokio::test]
async fn a_partial_cost_says_what_is_missing_and_a_refused_write_rolls_back() {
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
        .usage("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z", None)
        .await
        .unwrap();
    assert_eq!(report.totals.turns, 2);
    let cost = report.totals.cost.unwrap();
    assert_eq!((cost.amount, cost.currency.as_str()), (0.2, "USD"));
    assert_eq!(cost.unpriced_turns, 1);

    storage.close().await.unwrap();
}

#[tokio::test]
async fn an_invalid_period_or_zone_keeps_the_application_message() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    let usage = Usage::new(storage.clone());
    for (from, to) in [
        ("bad", "2026-01-02T00:00:00Z"),
        ("2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z"),
    ] {
        let error = usage.usage(from, to, None).await.unwrap_err();
        assert!(matches!(error, UsageError::InvalidPeriod));
        assert_eq!(error.to_string(), "invalid profile: invalid usage period");
    }
    let error = usage
        .usage(
            "2026-01-01T00:00:00Z",
            "2026-01-02T00:00:00Z",
            Some("Mars/Base"),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, UsageError::UnknownTimeZone));

    storage.close().await.unwrap();
}

/// A turn on Anthropic's own service, whose cost was not reported.
fn unreported(id: &str, model: &str, tokens: [u64; 4]) -> UsageRecord {
    let [input, read, write, output] = tokens;
    UsageRecord {
        model: model.into(),
        input_tokens: Some(input),
        cached_read_tokens: Some(read),
        cached_write_tokens: Some(write),
        output_tokens: Some(output),
        cost: None,
        ..record(id, "anthropic", 0.0)
    }
}

async fn costs(records: Vec<UsageRecord>) -> UsageTotals {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    for record in records {
        write(&storage, record, "2026-01-01T12:00:00Z").await;
    }
    let report = Usage::new(storage.clone())
        .usage("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z", None)
        .await
        .unwrap();
    storage.close().await.unwrap();
    report.totals
}

#[tokio::test]
async fn a_turn_without_a_reported_cost_is_estimated_from_the_price_list() {
    let approved = [42, 178_547, 70_242, 2_775];
    let totals = costs(vec![unreported("1", "claude-opus-5-6", approved)]).await;
    let cost = totals.cost.unwrap();
    assert!((cost.amount - 0.442_587_4).abs() < 1e-9, "{}", cost.amount);
    assert_eq!((cost.estimated, cost.unpriced_turns), (true, 0));

    // A reported cost stands, also for a model in the list.
    let reported = UsageRecord {
        cost: Some((0.2, "USD".into())),
        ..unreported("2", "claude-opus-5-6", approved)
    };
    let marked = unreported("1", "claude-opus-5-6[1m]", approved);
    let cost = costs(vec![marked, reported]).await.cost.unwrap();
    assert!((cost.amount - 0.642_587_4).abs() < 1e-9, "{}", cost.amount);
    assert!(cost.estimated);
}

#[tokio::test]
async fn a_price_is_never_guessed_and_a_turn_without_tokens_needs_none() {
    let nothing = || unreported("nothing", "claude-opus-5-6", [0; 4]);
    let totals = costs(vec![nothing()]).await;
    assert_eq!((totals.turns, totals.turns_without_tokens), (1, 1));
    assert!(totals.cost.is_none());

    let elsewhere = UsageRecord {
        preset: Some("openrouter".into()),
        ..unreported("elsewhere", "claude-opus-5-6", [10, 0, 0, 1])
    };
    let unknown = unreported("unknown", "claude-opus-5-6-fast", [10, 0, 0, 1]);
    let large = unreported("large", "claude-haiku-5-5", [1, 50_000, 50_000, 1]);
    let priced = unreported("priced", "claude-haiku-5-5", [0, 50_000, 50_000, 0]);
    let totals = costs(vec![nothing(), elsewhere, unknown, large, priced]).await;
    let cost = totals.cost.unwrap();
    assert!((cost.amount - 0.006_75).abs() < 1e-9, "{}", cost.amount);
    assert_eq!(cost.unpriced_turns, 3);
}

/// Berlin's clock goes forward on 29 March 2026, so that day has 23 hours.
#[tokio::test]
async fn days_follow_local_midnights_across_a_clock_change_and_empty_ones_stay() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    for (id, ts) in [
        ("before the first midnight", "2026-03-28T22:59:59.999Z"),
        ("at the first midnight", "2026-03-28T23:00:00Z"),
        ("before the second midnight", "2026-03-29T21:59:59.999Z"),
        ("at the second midnight", "2026-03-29T22:00:00Z"),
    ] {
        write(&storage, record(id, "anthropic", 0.2), ts).await;
    }
    let report = Usage::new(storage.clone())
        .usage(
            "2026-03-26T23:00:00Z",
            "2026-03-31T22:00:00Z",
            Some("Europe/Berlin"),
        )
        .await
        .unwrap();
    let days: Vec<_> = (report.days.iter())
        .map(|day| (day.date.as_str(), day.totals.turns))
        .collect();
    assert_eq!(
        days,
        [
            ("2026-03-27", 0),
            ("2026-03-28", 1),
            ("2026-03-29", 2),
            ("2026-03-30", 1),
            ("2026-03-31", 0),
        ]
    );

    storage.close().await.unwrap();
}

#[tokio::test]
async fn assistants_and_their_models_come_with_the_most_tokens_first() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
    for (id, agent, provider, name, model, ts) in [
        ("1", "z", "p", "Old", "small", "2026-01-01T00:00:00Z"),
        ("2", "z", "p", "Old", "large", "2026-01-01T00:00:00Z"),
        ("3", "z", "p", "New", "large", "2026-01-01T01:00:00Z"),
        ("4", "b", "q", "Q", "m", "2026-01-01T00:00:00Z"),
        ("5", "a", "p", "Old", "m", "2026-01-01T00:00:00Z"),
    ] {
        let row = UsageRecord {
            agent_slug: agent.into(),
            provider_slug: provider.into(),
            provider_name: name.into(),
            model: model.into(),
            ..record(id, "anthropic", 0.2)
        };
        write(&storage, row, ts).await;
    }
    let report = Usage::new(storage.clone())
        .usage("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z", None)
        .await
        .unwrap();
    let groups: Vec<_> = (report.agents.iter())
        .flat_map(|agent| {
            (agent.models.iter()).map(|m| {
                let turns = m.totals.turns;
                (&*agent.agent_slug, &*m.model, &*m.provider_name, turns)
            })
        })
        .collect();
    assert_eq!(
        groups,
        [
            ("z", "large", "New", 2),
            ("z", "small", "New", 1),
            ("a", "m", "New", 1),
            ("b", "m", "Q", 1),
        ]
    );

    storage.close().await.unwrap();
}
