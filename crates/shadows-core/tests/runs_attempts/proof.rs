//! What ended checks prove: a pass, less than one, or nothing, and at which commit.
use super::checks::{candidate, cmd};
use super::*;
use core_runs::{AttemptChecks, CheckOutcome, CheckedCommit, ConfirmationState, StandsOver};

/// `id`'s checks once they ran.
async fn confirmed(f: &Fixture, id: &AttemptId) -> AttemptChecks {
    // Telling a Planner is not what these tests read; there is none to tell.
    let _ = f.core.runs().confirm_for_test(id).await;
    f.core.runs().attempt_checks(id).await.unwrap()
}

#[tokio::test]
async fn a_command_that_ran_no_test_proved_nothing_and_holds_no_one() {
    let (f, id, _, _) = candidate(vec![cmd(&["node", "--test"])]).await;
    let read = confirmed(&f, &id).await;
    let row = &read.checks[0];
    assert_eq!(row.outcome, Some(CheckOutcome::Passed), "{row:?}");
    assert_eq!(row.proved_nothing, Some(true), "{row:?}");
    assert_eq!(read.confirmation.state, ConfirmationState::ProvedNothing);
    let runs = f.core.runs();
    let attempts = runs.attempts(&f.workflow, 1, 3).await.unwrap();
    assert_eq!(attempts.len(), 1, "it is not returned to its executor");
    // Nothing waits for it but the person, who says why it is done all the same.
    let done = |command: &str, why: Option<String>| {
        runs.mark_done(command.into(), &f.workflow, 1, 3, true, why)
    };
    let refused = done("silent", None).await.unwrap_err();
    assert_eq!(refused.code(), "checks_proved_nothing");
    let run = done("judge", Some("I looked.".into())).await.unwrap();
    assert_eq!(run.stands_over, Some(StandsOver::ProvedNothing));
    f.finish().await;
}

#[tokio::test]
async fn a_real_pass_beside_a_check_that_ran_no_test_is_not_a_pass() {
    let run = vec![cmd(&["git", "--version"]), cmd(&["node", "--test"])];
    let (f, id, _, _) = candidate(run).await;
    let read = confirmed(&f, &id).await;
    assert_eq!(read.confirmation.state, ConfirmationState::PartlyProved);
    let idle: Vec<_> = read.checks.iter().map(|row| row.proved_nothing).collect();
    assert_eq!(idle, [Some(false), Some(true)]);
    f.finish().await;
}

#[tokio::test]
async fn a_check_names_whether_it_ran_at_the_reported_commit() {
    let (f, id, _, _) = candidate(vec![cmd(&["node", "--test"])]).await;
    let test = "require('node:test')('adds', () => {});\n";
    f.put("web/one.test.js", test);
    let later = f.commit(&["web/one.test.js"], "someone else's");
    let read = confirmed(&f, &id).await;
    assert_eq!(read.confirmation.state, ConfirmationState::Passed);
    assert_eq!(read.confirmation.head, Some(later));
    let another = Some(CheckedCommit::Another);
    assert_eq!(read.confirmation.checked_commit, another);
    assert_eq!(read.checks[0].checked_commit, another);

    let (g, id, _, sha) = candidate(vec![cmd(&["git", "--version"])]).await;
    let read = confirmed(&g, &id).await;
    assert_eq!(read.confirmation.head, Some(sha));
    let same = Some(CheckedCommit::Same);
    assert_eq!(read.confirmation.checked_commit, same);
    f.finish().await;
    g.finish().await;
}

/// The executor looks for the fault where the checks ran, which is not always its own commit.
#[tokio::test]
async fn a_return_names_the_commit_the_checks_failed_at() {
    let (f, id, _, sha) = candidate(vec![cmd(&["git", "rev-parse", "no-such-ref"])]).await;
    f.put("web/one.js", "1\n");
    let later = f.commit(&["web/one.js"], "someone else's");
    let read = confirmed(&f, &id).await;
    assert_eq!(read.confirmation.state, ConfirmationState::NotPassed);
    let attempts = f.core.runs().attempts(&f.workflow, 1, 3).await.unwrap();
    let said = attempts[0].addition.as_deref().expect("it was returned");
    assert!(said.contains(&later) && said.contains(&sha), "{said}");
    f.finish().await;
}
