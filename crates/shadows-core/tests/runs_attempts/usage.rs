use super::*;
use shadows_agent::Tokens;
use shadows_agent::events::{TurnObservation, TurnUsage};

/// What a turn that ended reports: two tokens from the cache and `output` written.
fn usage(output: u64) -> Option<TurnUsage> {
    Some(TurnUsage {
        input_tokens: 3,
        output_tokens: output,
        cached_read_tokens: 2,
        cached_write_tokens: 0,
        total_tokens: 5 + output,
        cost: None,
    })
}

/// One turn of `thread` begun by the command `name`: from second `start` to `end` with what it
/// reported, or still running.
async fn turn(
    f: &Fixture,
    thread: &ThreadId,
    name: &str,
    start: u32,
    end: Option<(u32, Option<TurnUsage>)>,
) {
    use shadows_core::Turns;
    use shadows_core::testing::turn::{new_turn, turn_command};
    let runtime = shadows_core::testing::Runtime::start(f.storage.clone())
        .await
        .unwrap();
    let settings = shadows_agent::TurnSettings {
        model: "fake-large".into(),
        mode: "auto".into(),
        effort: None,
    };
    let command = turn_command(name, thread, name, &settings);
    let new = new_turn(thread, &runtime, name, &settings);
    let op = Turns::start_turn_for_test(&f.storage, &command, new)
        .await
        .unwrap()
        .operation_id;
    Turns::mark_operation_started_for_test(&f.storage, &op, runtime.instance_id())
        .await
        .unwrap();
    let ended = end
        .as_ref()
        .map(|(at, _)| format!("2026-01-01T00:00:{at:02}Z"));
    if let Some((_, token_usage)) = end {
        let seen = TurnObservation {
            token_usage,
            ..TurnObservation::default()
        };
        Turns::mark_operation_completed_for_test(&f.storage, &op, serde_json::json!({}), &seen)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE operation SET started_at=?, finished_at=? WHERE id=?")
        .bind(format!("2026-01-01T00:00:{start:02}Z"))
        .bind(ended)
        .bind(op.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
}

/// Task 3's first attempt, with no turn yet.
async fn begun() -> (Fixture, Attempt) {
    let f = fixture_with(false, None).await;
    let (id, _) = f.begin(3).await;
    let attempt = f.core.runs().attempt(&id).await.unwrap();
    (f, attempt)
}

async fn read(f: &Fixture) -> (core_runs::PlanUsage, core_runs::AttemptUsage) {
    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    let task = usage.tasks.iter().find(|task| task.task == 3).unwrap();
    let attempt = task.attempts[0].clone();
    (usage, attempt)
}

#[tokio::test]
async fn a_woken_executor_counts_both_its_turns_and_not_the_question_between() {
    let (f, attempt) = begun().await;
    let (thread, name) = (&attempt.thread_id, format!("run-{}", attempt.id));
    turn(&f, thread, &name, 0, Some((10, usage(8)))).await;
    turn(&f, thread, "a question", 10, Some((15, usage(45)))).await;
    let wake = format!("{name}-wake-1");
    turn(&f, thread, &wake, 20, Some((24, usage(4)))).await;
    for (id, from, to) in [("first", 27, 30), ("last", 33, 41)] {
        sqlx::query(
            "INSERT INTO run_checks (attempt_id,for_task,check_id,ordinal,run_json,outcome,
               started_at,finished_at) VALUES (?,3,?,?,'[]','passed',?,?)",
        )
        .bind(attempt.id.as_str())
        .bind(id)
        .bind(from)
        .bind(format!("2026-01-01T00:00:{from}Z"))
        .bind(format!("2026-01-01T00:00:{to}Z"))
        .execute(f.storage.reader())
        .await
        .unwrap();
    }
    let (whole, spent) = read(&f).await;
    let tokens = Tokens {
        input: 6,
        output: 12,
        cache_read: 4,
        cache_write: 0,
    };
    assert_eq!(spent.spent.tokens, Some(tokens));
    assert_eq!(whole.total.tokens, Some(tokens));
    assert_eq!((spent.partial, whole.unknown), (false, 0));
    assert_eq!(spent.work_seconds, Some(14));
    assert_eq!(spent.check_wait_seconds, Some(3));
    assert_eq!(spent.check_seconds, Some(14));
    f.finish().await;
}

#[tokio::test]
async fn a_running_turn_leaves_the_attempt_partial_with_what_ended() {
    let (f, attempt) = begun().await;
    let (thread, name) = (&attempt.thread_id, format!("run-{}", attempt.id));
    turn(&f, thread, &name, 0, Some((10, usage(8)))).await;
    turn(&f, thread, &format!("{name}-wake-1"), 20, None).await;
    let (whole, spent) = read(&f).await;
    assert_eq!(spent.spent.tokens.unwrap().output, 8);
    assert!(spent.partial && whole.partial);
    assert_eq!(spent.work_seconds, None);
    f.finish().await;
}

#[tokio::test]
async fn a_turn_that_ended_without_a_number_makes_the_attempt_unknown() {
    let (f, attempt) = begun().await;
    let (thread, name) = (&attempt.thread_id, format!("run-{}", attempt.id));
    turn(&f, thread, &name, 0, Some((10, usage(8)))).await;
    turn(&f, thread, &format!("{name}-wake-1"), 20, Some((24, None))).await;
    let (whole, spent) = read(&f).await;
    assert_eq!(spent.spent.tokens, None);
    assert_eq!((whole.total.tokens, whole.unknown), (None, 1));
    f.finish().await;
}
