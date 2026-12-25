//! What a report brings beside its commit: the other commits since the start, the tests it
//! changed and what its executor says it did not verify.
use super::*;
use core_runs::{AttemptRange, FileChange};

async fn range(f: &Fixture, id: &AttemptId) -> AttemptRange {
    let attempt = f.core.runs().attempt(id).await.unwrap();
    attempt.range.expect("a reported attempt has its range")
}

/// The commits `id` names, each with its paths outside the writes.
async fn named(f: &Fixture, id: &AttemptId) -> Vec<(String, Vec<String>)> {
    let commits = range(f, id).await.commits.into_iter();
    commits.map(|c| (c.commit, c.outside)).collect()
}

#[tokio::test]
async fn a_commit_no_attempt_reported_is_named_to_the_judge_and_refuses_nothing() {
    let f = fixture_with(false, None).await;
    let start = f.head();
    let (attempt, grant) = f.begin(3).await;
    let (_, other) = f.begin(5).await;
    f.put("backend/app/a.php", "one\n");
    let earlier = f.commit(&["backend/app/a.php"], "first half");
    f.put("web/b.js", "b\n");
    let theirs = f.commit(&["web/b.js"], "the other task");
    f.report(&other, &theirs).await.unwrap();
    f.put("notes.txt", "the person's\n");
    let stray = f.commit(&["notes.txt"], "whose is it");
    f.put("backend/app/a.php", "two\n");
    let sha = f.commit(&["backend/app/a.php"], "second half");

    let done = f.report(&grant, &sha).await.unwrap();
    assert_eq!(done.state, AttemptState::Committed);
    let read = range(&f, &attempt).await;
    assert_eq!((read.start, read.whole), (Some(start), true));
    assert_eq!(
        named(&f, &attempt).await,
        [(earlier, vec![]), (stray, vec!["notes.txt".to_string()])],
        "the other task answers for its own commit"
    );
    f.finish().await;
}

#[tokio::test]
async fn a_commit_another_task_reports_later_is_named_no_more() {
    let f = fixture_with(false, None).await;
    let (attempt, grant) = f.begin(3).await;
    let (_, other) = f.begin(5).await;
    f.put("web/b.js", "b\n");
    let theirs = f.commit(&["web/b.js"], "the other task");
    f.put("backend/app/a.php", "one\n");
    let sha = f.commit(&["backend/app/a.php"], "mine");
    f.report(&grant, &sha).await.unwrap();
    let outside = vec!["web/b.js".to_string()];
    assert_eq!(named(&f, &attempt).await, [(theirs.clone(), outside)]);
    f.report(&other, &theirs).await.unwrap();
    assert_eq!(named(&f, &attempt).await, []);
    f.finish().await;
}

#[tokio::test]
async fn an_attempt_whose_start_is_gone_still_reports() {
    let f = fixture_with(false, None).await;
    let (attempt, grant) = f.begin(3).await;
    sqlx::query("UPDATE run_attempts SET start_head=? WHERE id=?")
        .bind("0123456789012345678901234567890123456789")
        .bind(attempt.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
    f.put("backend/app/a.php", "one\n");
    let sha = f.commit(&["backend/app/a.php"], "mine");
    f.report(&grant, &sha).await.unwrap();
    let read = range(&f, &attempt).await;
    assert!(!read.whole && read.commits.is_empty(), "{read:?}");
    f.finish().await;
}

#[tokio::test]
async fn a_test_that_stood_before_is_named_when_the_work_changes_it() {
    let f = fixture_with(false, None).await;
    let (kept, gone, new) = (
        "backend/app/tests/KeptTest.php",
        "backend/app/tests/GoneTest.php",
        "backend/app/tests/NewTest.php",
    );
    f.put(kept, "asserts\n");
    f.put(gone, "asserts\n");
    f.commit(&[kept, gone], "seed");
    let (attempt, grant) = f.begin(3).await;
    f.put(kept, "asserts less\n");
    f.git(&["rm", "-q", gone]);
    f.put(new, "asserts\n");
    f.put("backend/app/a.php", "one\n");
    let sha = f.commit(&[kept, new, "backend/app/a.php"], "work");
    f.report(&grant, &sha).await.unwrap();
    let tests: Vec<_> = (range(&f, &attempt).await.changed_tests.into_iter())
        .map(|test| (test.path, test.change))
        .collect();
    assert_eq!(
        tests,
        [
            (gone.to_string(), FileChange::Deleted),
            (kept.to_string(), FileChange::Modified),
        ]
    );
    f.finish().await;
}

#[tokio::test]
async fn a_report_says_what_was_not_verified() {
    let f = fixture_with(false, None).await;
    let (attempt, grant) = f.begin(3).await;
    f.put("backend/app/a.php", "one\n");
    let sha = f.commit(&["backend/app/a.php"], "work");
    let report = |left| {
        let runs = f.core.runs();
        runs.report(&grant, &sha, "Built.".into(), vec![], left)
    };
    let refused = report(None).await.unwrap_err();
    assert_eq!(refused.code(), "not_verified_missing");
    assert!(refused.to_string().contains("not_verified"), "{refused}");
    f.still_running(&attempt).await;
    let left = vec![" the payment page in a browser ".into(), "  ".into()];
    report(Some(left)).await.unwrap();
    let read = f.core.runs().attempt(&attempt).await.unwrap();
    let kept = vec!["the payment page in a browser".to_string()];
    assert_eq!(read.not_verified, Some(kept));
    f.finish().await;
}

/// The Planner judges from its notice: what the commit does not show stands in it.
#[tokio::test]
async fn the_judge_hears_what_the_commit_does_not_show() {
    let f = fixture_with(false, None).await;
    let planner = super::checks::prepare_planner(&f).await;
    let test = "backend/app/tests/CartTest.php";
    f.put(test, "asserts\n");
    f.commit(&[test], "seed");
    let (attempt, grant) = f.begin(3).await;
    f.put("notes.txt", "the person's\n");
    let stray = f.commit(&["notes.txt"], "whose is it");
    f.put(test, "asserts less\n");
    let sha = f.commit(&[test], "work");
    let left = Some(vec!["the payment page".to_string()]);
    f.core
        .runs()
        .report(&grant, &sha, "Built.".into(), vec![], left)
        .await
        .unwrap();
    let _ = f.core.runs().confirm_for_test(&attempt).await;
    let queued = f.core.turns().queued(&planner).await.unwrap();
    let message = (queued.iter())
        .find(|m| m.notice.as_ref().unwrap().card["attempt_id"] == attempt.as_str())
        .expect("the Planner was told");
    for piece in ["the payment page", "notes.txt", stray.as_str(), test] {
        assert!(message.prompt.contains(piece), "{}", message.prompt);
    }
    let card = &message.notice.as_ref().unwrap().card;
    assert_eq!(card["not_verified"][0], "the payment page");
    assert_eq!(card["range"]["commits"][0]["commit"], stray.as_str());
    assert_eq!(card["range"]["changed_tests"][0]["path"], test);
    f.finish().await;
}
