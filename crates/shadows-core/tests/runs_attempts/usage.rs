use super::*;
use serde_json::json;

const SESSION: &str = "f13d7034-6585-4438-a15f-4969497e6752";

fn unused_adapter() -> Arc<ClaudeAdapter> {
    Arc::new(ClaudeAdapter::new(
        "unused-node".into(),
        "unused-adapter".into(),
        "unused-agent".into(),
        "unused".into(),
        "unused".into(),
    ))
}

async fn recorded_fixture(running: bool) -> (Fixture, tempfile::TempDir, AttemptId) {
    let home = tempfile::tempdir().unwrap();
    let codex = shadows_agent::codex::CodexProgram::new("unused".into(), home.path().into());
    let f = fixture_with_codex(true, Some(unused_adapter()), "Web", Some(Arc::new(codex))).await;
    let (id, _) = f.begin(3).await;
    let attempt = f.core.runs().attempt(&id).await.unwrap();
    sqlx::query("UPDATE planning_thread SET harness_session_id=? WHERE id=?")
        .bind(SESSION)
        .bind(attempt.thread_id.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
    let first = operation(&f, &attempt.thread_id, "work-first", 0, Some(10)).await;
    operation(&f, &attempt.thread_id, "question", 10, Some(15)).await;
    let last = operation(
        &f,
        &attempt.thread_id,
        "work-last",
        15,
        (!running).then_some(25),
    )
    .await;
    sqlx::query(
        "UPDATE run_attempts SET operation_id=?,harness='codex',state='failed',
            ended_at='2026-01-01T00:00:10.25Z' WHERE id=?",
    )
    .bind(first.as_str())
    .bind(id.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO run_attempts
         (id,project_id,workflow_id,version,task,number,thread_id,model,state,
          writes_json,started_at,command_id,fingerprint,harness,operation_id)
         SELECT 'second',project_id,workflow_id,version,task,2,thread_id,model,'running',
                writes_json,started_at,'second','f',harness,?
         FROM run_attempts WHERE id=?",
    )
    .bind(last.as_str())
    .bind(id.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    let folder = home.path().join("sessions/2026/01/01");
    std::fs::create_dir_all(&folder).unwrap();
    let lines: Vec<_> = [(1, 3, 5), (10, 45, 52), (15, 8, 62), (25, 60, 124)]
        .into_iter()
        .filter(|(second, _, _)| !running || *second < 25)
        .map(|(second, output, total)| {
            json!({
                "timestamp": format!("2026-01-01T00:00:{second:02}.250Z"), "type":"event_msg",
                "payload":{"type":"token_count","info":{
                    "total_token_usage":{"total_tokens":total},
                    "last_token_usage":{"input_tokens":2,"cached_input_tokens":1,
                    "output_tokens":output}
                }}
            })
            .to_string()
        })
        .collect();
    std::fs::write(
        folder.join(format!("rollout-{SESSION}.jsonl")),
        lines.join("\n"),
    )
    .unwrap();
    (f, home, id)
}

async fn operation(
    f: &Fixture,
    thread: &ThreadId,
    name: &str,
    start: u32,
    end: Option<u32>,
) -> core_operations::OperationId {
    use shadows_core::testing::turn::{new_turn, turn_command};
    let runtime = shadows_core::testing::Runtime::start(f.storage.clone())
        .await
        .unwrap();
    let settings = shadows_agent::TurnSettings {
        model: "fake-large".into(),
        mode: "auto".into(),
        effort: None,
    };
    let turn = new_turn(thread, &runtime, name, &settings);
    let op = shadows_core::Turns::start_turn_for_test(
        &f.storage,
        &turn_command(name, thread, name, &settings),
        turn,
    )
    .await
    .unwrap()
    .operation_id;
    let started = format!("2026-01-01T00:00:{start:02}.25Z");
    let ended = end.map(|s| format!("2026-01-01T00:00:{s:02}.250000000Z"));
    sqlx::query(
        "UPDATE operation SET status_kind=?,started_at=?,finished_at=?,interrupt_reason=?
         WHERE id=?",
    )
    .bind(if end.is_some() {
        "Interrupted"
    } else {
        "Running"
    })
    .bind(started)
    .bind(ended)
    .bind(end.map(|_| "fixture"))
    .bind(op.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    op
}

#[tokio::test]
async fn each_attempt_counts_only_its_own_turn() {
    let (f, _home, _) = recorded_fixture(false).await;
    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    let task = usage.tasks.iter().find(|task| task.task == 3).unwrap();
    let output = |number| {
        task.attempts
            .iter()
            .find(|a| a.number == number)
            .unwrap()
            .spent
            .tokens
            .unwrap()
            .output
    };
    assert_eq!(output(1), 3);
    assert_eq!(output(2), 8);
    assert_eq!(usage.total.tokens.unwrap().output, 11);
    assert!(!usage.partial);
    assert_eq!(usage.unknown, 0);
    f.finish().await;
}

/// The plan's usage reads the same turn from its transcript, which must never reach a total.
#[tokio::test]
async fn an_executors_turn_is_in_the_usage_report_once() {
    use shadows_agent::events::{TurnObservation, TurnUsage};

    let (f, _home, id) = recorded_fixture(true).await;
    let thread = f.core.runs().attempt(&id).await.unwrap().thread_id;
    let running = f.core.turns().operations(&thread).await.unwrap();
    let running = running.iter().find(|op| op.finished_at.is_none()).unwrap();
    let reported = TurnObservation {
        token_usage: Some(TurnUsage {
            input_tokens: 100,
            output_tokens: 7,
            cached_read_tokens: 20,
            cached_write_tokens: 3,
            total_tokens: 130,
            cost: None,
        }),
        ..TurnObservation::default()
    };
    let done = json!({"stop_reason":"end_turn"});
    shadows_core::Turns::mark_operation_completed_for_test(
        &f.storage,
        &running.id,
        done,
        &reported,
    )
    .await
    .unwrap();
    let counted = async || {
        let report = f
            .core
            .usage()
            .usage("2000-01-01T00:00:00Z", "2100-01-01T00:00:00Z")
            .await
            .unwrap();
        let [executors] = &report.project_turns.by_session[..] else {
            panic!("the executor's session alone");
        };
        assert_eq!(executors.session, shadows_core::ProjectSession::Executor);
        let totals = &executors.totals;
        (totals.turns, totals.tokens_in, totals.tokens_out)
    };
    assert_eq!(counted().await, (1, 123, 7));
    let plan = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    assert!(plan.total.tokens.is_some(), "the transcript has its own");
    assert_eq!(counted().await, (1, 123, 7));
    f.finish().await;
}

#[tokio::test]
async fn a_running_attempt_is_partial_and_counts_so_far() {
    use std::io::Write;

    let (f, home, _) = recorded_fixture(true).await;
    let mut rollout = std::fs::OpenOptions::new()
        .append(true)
        .open(
            home.path()
                .join(format!("sessions/2026/01/01/rollout-{SESSION}.jsonl")),
        )
        .unwrap();
    // A line appended by a later turn while this usage request was in flight.
    writeln!(
        rollout,
        "\n{}",
        json!({
            "timestamp":"2999-01-01T00:00:00Z", "type":"event_msg",
            "payload":{"type":"token_count","info":{
                "total_token_usage":{"total_tokens":73},
                "last_token_usage":{"input_tokens":2,"cached_input_tokens":1,"output_tokens":9}
            }}
        })
    )
    .unwrap();
    drop(rollout);
    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    let task = usage.tasks.iter().find(|task| task.task == 3).unwrap();
    let running = task.attempts.iter().find(|a| a.number == 2).unwrap();
    assert!(running.partial);
    assert_eq!(running.work_seconds, None);
    assert_eq!(running.spent.tokens.unwrap().output, 8);
    assert!(usage.partial);
    assert_eq!(usage.total.tokens.unwrap().output, 11);
    f.finish().await;
}

#[tokio::test]
async fn times_come_from_the_operation_and_its_checks() {
    let (f, _home, id) = recorded_fixture(false).await;
    sqlx::query(
        "INSERT INTO run_checks
         (attempt_id,for_task,check_id,ordinal,run_json,outcome,started_at,finished_at)
         VALUES (?,3,'first',1,'[]','passed','2026-01-01T00:00:14Z','2026-01-01T00:00:17Z'),
                (?,3,'last',2,'[]','passed','2026-01-01T00:00:20Z','2026-01-01T00:00:28Z')",
    )
    .bind(id.as_str())
    .bind(id.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    let attempt = usage
        .tasks
        .iter()
        .flat_map(|t| &t.attempts)
        .find(|a| a.attempt_id == id)
        .unwrap();
    assert_eq!(attempt.work_seconds, Some(10));
    assert_eq!(attempt.check_wait_seconds, Some(3));
    assert_eq!(attempt.check_seconds, Some(14));
    f.finish().await;
}

#[tokio::test]
async fn an_attempt_with_no_transcript_is_unknown_and_counted_in_unknown() {
    let f = fixture_with_codex(true, Some(unused_adapter()), "Web", None).await;
    f.begin(3).await;
    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    assert_eq!(usage.unknown, 1);
    assert_eq!(usage.total.tokens, None);
    assert_eq!(usage.total.tool_calls, None);
    assert!(!usage.partial);
    f.finish().await;
}

#[tokio::test]
async fn tool_calls_without_tokens_stay_on_the_attempt_only() {
    use std::io::Write;

    let (f, home, id) = recorded_fixture(false).await;
    let first = f.core.runs().attempt(&id).await.unwrap();
    let third = operation(&f, &first.thread_id, "work-third", 26, Some(35)).await;
    sqlx::query(
        "INSERT INTO run_attempts
         (id,project_id,workflow_id,version,task,number,thread_id,model,state,
          writes_json,started_at,command_id,fingerprint,harness,operation_id,ended_at)
         SELECT 'third',project_id,workflow_id,version,task,3,thread_id,model,'failed',
                writes_json,started_at,'third','f',harness,?,'2026-01-01T00:00:35.25Z'
         FROM run_attempts WHERE id=?",
    )
    .bind(third.as_str())
    .bind(id.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    let mut rollout = std::fs::OpenOptions::new()
        .append(true)
        .open(
            home.path()
                .join(format!("sessions/2026/01/01/rollout-{SESSION}.jsonl")),
        )
        .unwrap();
    writeln!(
        rollout,
        "\n{}",
        json!({
            "timestamp":"2026-01-01T00:00:27Z",
            "type":"response_item",
            "payload":{"type":"function_call"}
        })
    )
    .unwrap();
    drop(rollout);
    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    let unknown = usage
        .tasks
        .iter()
        .flat_map(|t| &t.attempts)
        .find(|a| a.number == 3)
        .unwrap();
    assert_eq!(unknown.spent.tokens, None);
    assert_eq!(unknown.spent.tool_calls, Some(1));
    assert_eq!(usage.unknown, 1);
    assert_eq!(usage.total.tool_calls, Some(0));
    f.finish().await;
}
