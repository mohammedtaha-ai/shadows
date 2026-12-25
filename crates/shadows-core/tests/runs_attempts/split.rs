//! A task divided after its plan's approval: its parts run as tasks and it closes after them.
use super::*;
use core_runs::{CheckOutcome, ConfirmationState, DoneBy, StandsOver};
use serde_json::json;
use shadows_core::{SplitPart, TaskLabel};

/// T3 approved with two files, each with its acceptance item and check, and a third item
/// proved by the command `last`, a check that names neither file.
pub(super) async fn divisible(last: &[&str]) -> Fixture {
    let f = fixture_with(false, None).await;
    let PlanOp::TaskAdd { task: mut three } = task(3, "backend/app/**") else {
        unreachable!()
    };
    let item = |number, text: &str| AcceptanceItem {
        number,
        text: text.into(),
    };
    three.acceptance = vec![
        item(1, "a.php prints one"),
        item(2, "b.php prints two"),
        item(3, "both work together"),
    ];
    let file = |path: &str| json!({"path": path, "action": "create", "purpose": "x"});
    three.contract = Some(
        serde_json::from_value(json!({
            "files": [file("backend/app/a.php"), file("backend/app/b.php")],
            "checks": [{"id": "c3", "run": last, "proves": [3]}],
        }))
        .unwrap(),
    );
    let plans = f.core.plans();
    let edits = [PlanOp::TaskUpdate { task: three }];
    plans
        .edit_plan_for_test(
            &command("divisible"),
            &Writer::Person,
            None,
            &f.workflow,
            1,
            &edits,
        )
        .await
        .unwrap();
    plans
        .approve_plan_for_test(&command("approve-divisible"), &f.workflow, 2)
        .await
        .unwrap();
    f.core
        .runs()
        .choose_executor_for_test(&f.workflow, 3, "claude-code", "fake-large", None)
        .await
        .unwrap();
    f
}

/// Divides T3 in its two parts, which the person lets work in the project's own folder.
async fn divide(f: &Fixture) -> Vec<SplitPart> {
    let parts = divide_apart(f).await;
    for place in [1, 2] {
        let work = (&f.workflow, 1, TaskLabel::part(3, place).unwrap());
        shadows_core::testing::allow_direct(&f.core, &f.project, work).await;
    }
    parts
}

/// Divides T3 in its two parts, each to work in a folder of its own.
pub(super) async fn divide_apart(f: &Fixture) -> Vec<SplitPart> {
    let runs = f.core.runs();
    let proposal = runs.propose_split(&f.workflow, 1, 3, None).await.unwrap();
    let held: Vec<_> = (proposal.parts.iter())
        .map(|part| (part.acceptance.clone(), part.files.len()))
        .collect();
    assert_eq!(held, vec![(vec![1], 1), (vec![2], 1)]);
    assert_eq!(proposal.left.acceptance, vec![3], "an item no file names");
    runs.split_task("split".into(), &f.workflow, 1, 3, proposal.parts.clone())
        .await
        .unwrap();
    proposal.parts
}

async fn done(f: &Fixture, workflow: &WorkflowId, version: i64, task: u32) {
    let id = format!("done-{version}-{task}");
    f.core
        .runs()
        .mark_done(id, workflow, version, task, true, None)
        .await
        .unwrap();
}

/// The closing checks of T3 as they end.
pub(super) async fn closed(f: &Fixture) -> shadows_core::TaskRun {
    for _ in 0..200 {
        let run = f.core.runs().task(&f.workflow, 1, 3).await.unwrap();
        let state = run.closing.as_ref().unwrap().state;
        if run.done || state == ConfirmationState::NotPassed {
            return run;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("T3 never closed");
}

#[tokio::test]
async fn a_divided_task_runs_as_its_parts_and_closes_after_them() {
    let f = divisible(&["git", "--version"]).await;
    let parts = divide(&f).await;
    let runs = f.core.runs();
    let (one, two) = (
        TaskLabel::part(3, 1).unwrap(),
        TaskLabel::part(3, 2).unwrap(),
    );
    let whole = runs.task(&f.workflow, 1, 3).await.unwrap();
    assert_eq!(whole.start.code.as_deref(), Some("waiting"));
    let again = runs.split_task("again".into(), &f.workflow, 1, 3, parts);
    assert!(
        matches!(again.await, Err(RunsError::SplitRefused(_))),
        "each piece is given once"
    );
    // Only its own file: the other part may run beside it. The turn is held, or on a slow machine
    // it ends before the undo is asked.
    f.hold();
    let first = runs.start("one".into(), &f.workflow, 1, one).await.unwrap();
    assert_eq!(first.state, AttemptState::Running);
    let sibling = runs.task(&f.workflow, 1, two).await.unwrap().start;
    assert!(
        sibling.allowed,
        "its sibling may start meanwhile: {sibling:?}"
    );
    let undo = runs.unsplit_task("undo".into(), &f.workflow, 1, 3).await;
    assert!(matches!(undo, Err(RunsError::SplitRefused(_))), "{undo:?}");
    runs.stop(&first.id).await.unwrap();
    done(&f, &f.workflow, 1, one).await;
    assert!(!runs.task(&f.workflow, 1, 3).await.unwrap().done);
    done(&f, &f.workflow, 1, two).await;
    let run = closed(&f).await;
    assert!(run.done, "its parts and its own check are done");
    assert_eq!(run.done_by, Some(DoneBy::Shadows));
    assert_eq!(run.stands_over, Some(StandsOver::Passed));
    f.finish().await;
}

/// A check that ran over someone's unfinished work says nothing of the parts.
#[tokio::test]
async fn uncommitted_work_keeps_a_divided_task_from_closing() {
    let f = divisible(&["git", "--version"]).await;
    divide(&f).await;
    f.put("backend/app/b.php", "half\n");
    for place in [1, 2] {
        done(&f, &f.workflow, 1, TaskLabel::part(3, place).unwrap()).await;
    }
    let run = closed(&f).await;
    assert!(!run.done);
    let check = &run.closing.unwrap().checks[0];
    assert_eq!(check.outcome, Some(CheckOutcome::Inconclusive));
    assert!(
        check
            .output
            .as_deref()
            .unwrap()
            .contains("backend/app/b.php")
    );
    f.finish().await;
}

#[tokio::test]
async fn a_mark_made_while_the_closing_checks_run_stays_its_makers() {
    let f = divisible(&["git", "-c", "alias.pause=!sleep 2", "pause"]).await;
    divide(&f).await;
    for place in [1, 2] {
        done(&f, &f.workflow, 1, TaskLabel::part(3, place).unwrap()).await;
    }
    let why = Some("I tried both together".to_string());
    let runs = f.core.runs();
    let own = runs.mark_done("own".into(), &f.workflow, 1, 3, true, why.clone());
    own.await.unwrap();
    for _ in 0..200 {
        let run = runs.task(&f.workflow, 1, 3).await.unwrap();
        if run.closing.as_ref().unwrap().state == ConfirmationState::Passed {
            // A mark Shadows made would follow the last check at once.
            tokio::time::sleep(Duration::from_millis(500)).await;
            let run = runs.task(&f.workflow, 1, 3).await.unwrap();
            assert_eq!(run.done_by, Some(DoneBy::Person));
            assert_eq!(run.done_reason, why);
            f.finish().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the closing check never ended");
}

#[tokio::test]
async fn a_divided_task_whose_own_check_fails_waits_for_work() {
    let f = divisible(&["git", "rev-parse", "no-such-ref"]).await;
    divide(&f).await;
    for place in [1, 2] {
        done(&f, &f.workflow, 1, TaskLabel::part(3, place).unwrap()).await;
    }
    let run = closed(&f).await;
    assert!(!run.done);
    assert!(run.start.allowed, "an executor may fix it: {:?}", run.start);
    f.finish().await;
}

#[tokio::test]
async fn an_unchanged_divided_task_keeps_its_parts_in_the_next_version() {
    let f = divisible(&["git", "--version"]).await;
    divide(&f).await;
    let one = TaskLabel::part(3, 1).unwrap();
    done(&f, &f.workflow, 1, one).await;
    let next = super::carried_marks::second_version(&f).await;
    let plan = f.core.plans().get(&next).await.unwrap();
    assert_eq!(plan.parts(3).len(), 2);
    let run = f.core.runs().task(&next, 2, one).await.unwrap();
    assert!(run.done, "the part's mark carries");
    assert!(run.executor.is_some(), "and so does its executor");
    f.finish().await;
}
