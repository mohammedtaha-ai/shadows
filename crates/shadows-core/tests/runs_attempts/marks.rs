//! What a done mark says of itself: who made it, over what, and whether it still holds.
use super::checks::{candidate, cmd};
use super::rechecks::finished;
use super::*;
use core_runs::{DoneBy, StandsOver, TaskRun};

async fn three(f: &Fixture) -> TaskRun {
    f.core.runs().task(&f.workflow, 1, 3).await.unwrap()
}

#[tokio::test]
async fn an_agent_says_why_a_task_with_no_commit_is_done_and_the_person_need_not() {
    let f = fixture_with(false, None).await;
    let grant = planner_grant(&f).await;
    let runs = f.core.runs();
    let refused = runs.mark_done_for(&grant, &f.workflow, 1, true, None).await;
    assert_eq!(refused.unwrap_err().code(), "nothing_committed");
    assert!(!runs.task(&f.workflow, 1, 1).await.unwrap().done);
    let why = Some("It stood in the code already".to_string());
    let marked = runs
        .mark_done_for(&grant, &f.workflow, 1, true, why)
        .await
        .unwrap();
    assert_eq!(marked.task.done_by, Some(DoneBy::Planner));
    assert_eq!(marked.task.stands_over, Some(StandsOver::NoCommit));

    let own = runs
        .mark_done("mine".into(), &f.workflow, 1, 5, true, None)
        .await
        .unwrap();
    assert_eq!(own.done_by, Some(DoneBy::Person));
    assert_eq!(own.stands_over, Some(StandsOver::NoCommit));
    f.finish().await;
}

/// Every mark was once written as the person's: who made an older one is not known.
#[tokio::test]
async fn a_mark_from_before_makers_were_kept_is_no_ones() {
    let f = fixture_with(false, None).await;
    f.core
        .runs()
        .mark_done("old".into(), &f.workflow, 1, 3, true, None)
        .await
        .unwrap();
    sqlx::query("UPDATE run_task_marks SET made_by=NULL,stands_over=NULL")
        .execute(f.storage.reader())
        .await
        .unwrap();
    let run = three(&f).await;
    assert!(run.done);
    assert_eq!(run.done_by, Some(DoneBy::Unknown));
    assert_eq!(run.stands_over, Some(StandsOver::Unknown));
    f.finish().await;
}

#[tokio::test]
async fn a_mark_made_before_the_checks_end_says_what_they_came_to() {
    let (f, id, _, _) = candidate(vec![cmd(&["git", "rev-parse", "no-such-ref"])]).await;
    let why = Some("I read it".to_string());
    let run = f
        .core
        .runs()
        .mark_done("early".into(), &f.workflow, 1, 3, true, why)
        .await
        .unwrap();
    assert_eq!(run.stands_over, Some(StandsOver::Unchecked));
    let _ = f.core.runs().confirm_for_test(&id).await;
    let run = three(&f).await;
    assert!(run.done);
    assert_eq!(run.stands_over, Some(StandsOver::NotPassed));
    f.finish().await;
}

/// T3 done over the check that asks whether `check.ready` is set, which it then was.
async fn done_while_ready() -> Fixture {
    let (f, id, _, _) = candidate(vec![cmd(&["git", "config", "--get", "check.ready"])]).await;
    f.git(&["config", "check.ready", "yes"]);
    let _ = f.core.runs().confirm_for_test(&id).await;
    let run = f
        .core
        .runs()
        .mark_done("done".into(), &f.workflow, 1, 3, true, None)
        .await
        .unwrap();
    assert_eq!(run.stands_over, Some(StandsOver::Passed));
    f
}

async fn recheck(f: &Fixture, command: &str) {
    let runs = f.core.runs();
    let began = runs
        .recheck_project(command.into(), &f.workflow, None)
        .await;
    assert!(began.unwrap().recheck_id.is_some());
    finished(f).await;
}

/// How often the project was told that T3's progress changed.
async fn told(f: &Fixture) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM durable_event WHERE kind='TaskProgressChanged'
          AND json_extract(payload_json,'$.task')=3",
    )
    .fetch_one(f.storage.reader())
    .await
    .unwrap()
}

#[tokio::test]
async fn a_done_task_no_longer_holds_from_a_failed_recheck_until_one_that_passes() {
    let f = done_while_ready().await;
    recheck(&f, "still-ready").await;
    assert!(!three(&f).await.no_longer_holds);
    let before = told(&f).await;

    f.git(&["config", "--unset", "check.ready"]);
    recheck(&f, "broken").await;
    let run = three(&f).await;
    assert!(
        run.done,
        "the mark is the Planner's or the person's to take back"
    );
    assert!(run.no_longer_holds);
    assert_eq!(told(&f).await, before + 1);
    let progress = f.core.runs().progress(&f.workflow, 1).await.unwrap();
    let broken = progress.iter().filter(|task| task.no_longer_holds);
    assert_eq!(broken.map(|task| task.task).collect::<Vec<_>>(), [3]);

    f.git(&["config", "check.ready", "yes"]);
    recheck(&f, "ready-again").await;
    assert!(!three(&f).await.no_longer_holds);
    assert_eq!(told(&f).await, before + 2);
    f.finish().await;
}

#[tokio::test]
async fn a_task_judged_again_after_a_failed_recheck_holds() {
    let f = done_while_ready().await;
    f.git(&["config", "--unset", "check.ready"]);
    recheck(&f, "broken").await;
    let why = Some("The setting is not needed any more".to_string());
    let run = f
        .core
        .runs()
        .mark_done("again".into(), &f.workflow, 1, 3, true, why)
        .await
        .unwrap();
    assert!(!run.no_longer_holds);
    f.finish().await;
}

#[tokio::test]
async fn a_carried_task_that_no_longer_holds_says_so_in_the_next_version() {
    let f = done_while_ready().await;
    f.git(&["config", "--unset", "check.ready"]);
    recheck(&f, "broken").await;
    let next = super::carried_marks::second_version(&f).await;
    let run = f.core.runs().task(&next, 2, 3).await.unwrap();
    assert_eq!(run.done_by, Some(DoneBy::Carried));
    assert_eq!(run.stands_over, Some(StandsOver::Passed));
    assert!(run.no_longer_holds);
    f.finish().await;
}
