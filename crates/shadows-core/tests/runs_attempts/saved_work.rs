//! An attempt that ends without a commit has its own files set aside: copied under Shadows' own
//! ref, then taken out of the folder, with nothing of the person's touched.
use super::checks::{candidate, cmd, started};
use super::*;
use core_runs::SavedState;

/// The fixture with `web/a.txt`, `web/b.txt` and `web/c.txt` committed, and a running attempt
/// at T5, whose writes are `web/**`.
async fn at_work() -> (Fixture, AttemptId) {
    let f = fixture().await;
    let id = seeded(&f).await;
    (f, id)
}

async fn seeded(f: &Fixture) -> AttemptId {
    for name in ["a", "b", "c"] {
        f.put(&format!("web/{name}.txt"), "start\n");
    }
    f.commit(&["web/a.txt", "web/b.txt", "web/c.txt"], "seed");
    f.begin(5).await.0
}

fn status(f: &Fixture) -> Vec<String> {
    let text = f.git(&["status", "--porcelain", "-uall"]);
    text.lines().map(str::to_string).collect()
}

fn read(f: &Fixture, path: &str) -> String {
    std::fs::read_to_string(f.root.join(path)).unwrap()
}

/// `<commit>:<path>` of the attempt's saved work, `at` naming it or one of its parents.
fn saved_text(f: &Fixture, id: &AttemptId, at: &str, path: &str) -> String {
    f.git(&["show", &format!("refs/shadows/saved/{id}{at}:{path}")])
}

fn has_ref(f: &Fixture, id: &AttemptId) -> bool {
    !f.git(&["for-each-ref", &format!("refs/shadows/saved/{id}")])
        .is_empty()
}

async fn states(f: &Fixture, id: &AttemptId) -> Vec<(String, SavedState)> {
    let saved = f.core.runs().attempt(id).await.unwrap().saved;
    let mut files: Vec<_> = saved
        .expect("the attempt has saved work")
        .files
        .into_iter()
        .map(|file| (file.path, file.state))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn named(files: &[(&str, SavedState)]) -> Vec<(String, SavedState)> {
    files.iter().map(|(p, s)| (p.to_string(), *s)).collect()
}

async fn held(f: &Fixture, id: &AttemptId) -> bool {
    sqlx::query_scalar("SELECT released_at IS NULL FROM run_attempts WHERE id=?")
        .bind(id.as_str())
        .fetch_one(f.storage.reader())
        .await
        .unwrap()
}

async fn freed(f: &Fixture, id: &AttemptId) {
    for _ in 0..600 {
        if !held(f, id).await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the scope stayed held");
}

#[tokio::test]
async fn a_stopped_attempt_saves_only_its_own_files() {
    let (f, id) = at_work().await;
    // The person's own stash, staged file and dirty file.
    f.put("README.md", "stashed\n");
    f.git(&["stash", "push", "-q"]);
    f.put("staged.md", "mine\n");
    f.git(&["add", "staged.md"]);
    f.put("notes.md", "notes\n");
    let (head, stash) = (f.head(), f.git(&["stash", "list"]));
    f.put("web/a.txt", "changed\n");
    f.put("web/deep/new.txt", "new\n");
    std::fs::remove_file(f.root.join("web/b.txt")).unwrap();

    f.core.runs().stop(&id).await.unwrap();

    assert_eq!(status(&f), ["A  staged.md", "?? notes.md"]);
    assert!(!f.root.join("web/deep").exists(), "an empty folder stayed");
    assert_eq!((f.head(), f.git(&["stash", "list"])), (head.clone(), stash));
    assert_eq!(saved_text(&f, &id, "", "web/a.txt"), "changed\n");
    let changed = f.git(&[
        "diff",
        "--name-status",
        &head,
        &format!("refs/shadows/saved/{id}"),
    ]);
    assert_eq!(
        changed.lines().collect::<Vec<_>>(),
        ["M\tweb/a.txt", "D\tweb/b.txt", "A\tweb/deep/new.txt"]
    );
    let cleaned = SavedState::Cleaned;
    assert_eq!(
        states(&f, &id).await,
        named(&[
            ("web/a.txt", cleaned),
            ("web/b.txt", cleaned),
            ("web/deep/new.txt", cleaned)
        ])
    );
    let saved = f.core.runs().attempt(&id).await.unwrap().saved.unwrap();
    assert!(saved.restored_at.is_none() && !saved.skipped);
    assert!(!held(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn a_failed_turn_saves_its_files_too() {
    let f = fixture().await;
    f.core.runs().set_first_prompt_for_tests("exit");
    // The file appears after Start's own look at the folder, before the turn fails.
    let (reached, go) = f.core.runs().gate_admission_for_tests();
    let (start, ()) = tokio::join!(f.start("s1", 5), async {
        reached.await.unwrap();
        f.put("web/half.txt", "half\n");
        go.send(()).unwrap();
    });
    let id = start.unwrap().id;
    freed(&f, &id).await;
    let now = f.core.runs().attempt(&id).await.unwrap();
    assert_eq!(now.state, AttemptState::Failed);
    assert_eq!(status(&f), Vec::<String>::new());
    assert_eq!(saved_text(&f, &id, "", "web/half.txt"), "half\n");
    f.finish().await;
}

#[tokio::test]
async fn another_tasks_check_is_judged_on_a_clean_folder() {
    let (f, checked, _, _) = candidate(vec![cmd(&["git", "--version"])]).await;
    let (other, _) = f.begin(5).await;
    f.put("web/unfinished.go", "package unfinished\n");
    f.core.runs().stop(&other).await.unwrap();
    let _ = f.core.runs().confirm_for_test(&checked).await;
    let rows = f.core.runs().check_results(&checked).await.unwrap();
    assert_eq!(rows[0].outcome, Some(core_runs::CheckOutcome::Passed));
    f.finish().await;
}

#[tokio::test]
async fn a_committed_attempt_saves_nothing() {
    let f = fixture().await;
    let (id, grant) = f.begin(5).await;
    f.put("web/a.txt", "built\n");
    let sha = f.commit(&["web/a.txt"], "build");
    f.report(&grant, &sha).await.unwrap();
    f.put("web/later.txt", "the person's\n");
    let stopped = f.core.runs().stop(&id).await.unwrap();
    assert!(stopped.saved.is_none());
    assert_eq!(status(&f), ["?? web/later.txt"]);
    assert!(!held(&f, &id).await && !has_ref(&f, &id));
    f.finish().await;
}

#[tokio::test]
async fn stop_answers_while_a_check_holds_the_lock() {
    let slow = cmd(&["git", "-c", "alias.pause=!sleep 4", "pause"]);
    let (f, checked, _, _) = candidate(vec![slow]).await;
    let (id, _) = f.begin(5).await;
    let (runs, confirming) = (f.core.runs().clone(), checked.clone());
    let check = tokio::spawn(async move {
        let _ = runs.confirm_for_test(&confirming).await;
    });
    started(&f, &checked).await;
    f.put("web/half.txt", "half\n");
    let stopped = f.core.runs().stop(&id).await.unwrap();
    assert_eq!(stopped.state, AttemptState::Stopped);
    let rows = f.core.runs().check_results(&checked).await.unwrap();
    assert!(rows[0].finished_at.is_none(), "Stop waited for the check");
    assert!(held(&f, &id).await);
    let again = f.start("again", 5).await;
    assert!(matches!(again, Err(RunsError::TaskBusy)), "{again:?}");
    let events = progress_events(&f, &id).await;
    freed(&f, &id).await;
    check.await.unwrap();
    assert_eq!(status(&f), Vec::<String>::new());
    assert_eq!(progress_events(&f, &id).await, events + 1);
    f.finish().await;
}

async fn progress_events(f: &Fixture, id: &AttemptId) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM durable_event WHERE kind = 'TaskProgressChanged'
         AND json_extract(payload_json, '$.attempt_id') = ?",
    )
    .bind(id.as_str())
    .fetch_one(f.storage.reader())
    .await
    .unwrap()
}

#[tokio::test]
async fn a_second_release_saves_nothing() {
    let f = fixture().await;
    f.hold();
    let first = f.start("s1", 5).await.unwrap();
    f.put("web/one.txt", "one\n");
    f.core.runs().stop(&first.id).await.unwrap();
    let next = f.start("s2", 5).await.unwrap();
    f.put("web/two.txt", "two\n");
    // The first turn's watch reads at least once a second, and releases again.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let files = named(&[("web/one.txt", SavedState::Cleaned)]);
    assert_eq!(states(&f, &first.id).await, files);
    assert_eq!(read(&f, "web/two.txt"), "two\n");
    assert!(f.state_of(&next).await.saved.is_none());
    f.finish().await;
}

#[tokio::test]
async fn staged_files_are_saved_and_unstaged() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "changed\n");
    f.put("web/new.txt", "new\n");
    f.put("mine.md", "mine\n");
    // Git refuses to add an ignored file by name; one staged by force is the attempt's still.
    std::fs::write(f.root.join(".git/info/exclude"), "*.log\n").unwrap();
    f.put("web/run.log", "log\n");
    f.git(&["add", "web/a.txt", "web/new.txt", "mine.md"]);
    f.git(&["add", "-f", "web/run.log"]);
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), ["A  mine.md"]);
    for (path, text) in [
        ("web/a.txt", "changed\n"),
        ("web/new.txt", "new\n"),
        ("web/run.log", "log\n"),
    ] {
        assert_eq!(saved_text(&f, &id, "", path), text);
        assert_eq!(saved_text(&f, &id, "^2", path), text);
    }
    f.finish().await;
}

#[tokio::test]
async fn a_file_staged_then_edited_is_copied_twice() {
    let (f, id) = at_work().await;
    let (staged, edited) = ("line\n".repeat(100), "line\n".repeat(120));
    f.put("web/a.txt", &staged);
    f.git(&["add", "web/a.txt"]);
    f.put("web/a.txt", &edited);
    let head = f.head();
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(saved_text(&f, &id, "", "web/a.txt"), edited);
    assert_eq!(saved_text(&f, &id, "^2", "web/a.txt"), staged);
    let parent = f.git(&["rev-parse", &format!("refs/shadows/saved/{id}^1")]);
    assert_eq!(parent.trim(), head);
    assert_eq!(status(&f), Vec::<String>::new());
    f.finish().await;
}

#[tokio::test]
async fn a_failed_copy_leaves_the_files() {
    let (f, id) = at_work().await;
    // A file where the ref's folder goes: the ref cannot be written.
    std::fs::write(f.root.join(".git/refs/shadows"), "").unwrap();
    f.put("web/a.txt", "changed\n");
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), [" M web/a.txt"]);
    let left = named(&[("web/a.txt", SavedState::Left)]);
    assert_eq!(states(&f, &id).await, left);
    let (commit, files): (Option<String>, String) =
        sqlx::query_as("SELECT commit_sha, files_json FROM run_attempt_saved WHERE attempt_id=?")
            .bind(id.as_str())
            .fetch_one(f.storage.reader())
            .await
            .unwrap();
    assert!(commit.is_none());
    let files: Value = serde_json::from_str(&files).unwrap();
    assert_eq!(
        files[0]["folder"],
        f.git(&["hash-object", "web/a.txt"]).trim()
    );
    let blob = f.git(&["rev-parse", "HEAD:web/a.txt"]);
    assert_eq!(files[0]["staged"], format!("100644 {}", blob.trim()));
    assert!(!held(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn an_edit_after_the_copy_is_never_overwritten() {
    let (f, id) = at_work().await;
    for name in ["a", "b", "c"] {
        f.put(&format!("web/{name}.txt"), "attempt\n");
    }
    let (copied, go) = f.core.runs().gate_cleaning_for_tests();
    let runs = f.core.runs().clone();
    let (stopped, ()) = tokio::join!(runs.stop(&id), async {
        copied.await.unwrap();
        f.put("web/a.txt", "the person's\n");
        // Only staged: the folder still holds what the attempt left.
        f.put("web/b.txt", "staged by the person\n");
        f.git(&["add", "web/b.txt"]);
        f.put("web/b.txt", "attempt\n");
        go.send(()).unwrap();
    });
    stopped.unwrap();
    assert_eq!(read(&f, "web/a.txt"), "the person's\n");
    assert_eq!(read(&f, "web/b.txt"), "attempt\n");
    assert_eq!(f.git(&["show", ":web/b.txt"]), "staged by the person\n");
    assert_eq!(status(&f), [" M web/a.txt", "MM web/b.txt"]);
    assert_eq!(
        states(&f, &id).await,
        named(&[
            ("web/a.txt", SavedState::Kept),
            ("web/b.txt", SavedState::Kept),
            ("web/c.txt", SavedState::Cleaned)
        ])
    );
    for name in ["a", "b", "c"] {
        let path = format!("web/{name}.txt");
        assert_eq!(saved_text(&f, &id, "", &path), "attempt\n");
    }
    f.finish().await;
}

#[tokio::test]
async fn a_cleaning_that_fails_halfway_keeps_the_copy() {
    let (f, id) = at_work().await;
    std::fs::write(f.root.join(".git/info/exclude"), "*.ignored\n").unwrap();
    f.put("web/a.txt", "attempt\n");
    f.put("web/c.txt", "attempt\n");
    // A folder with somebody's ignored file stands where the deleted file goes back.
    std::fs::remove_file(f.root.join("web/b.txt")).unwrap();
    f.put("web/b.txt/kept.ignored", "somebody's\n");
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(
        states(&f, &id).await,
        named(&[
            ("web/a.txt", SavedState::Cleaned),
            ("web/b.txt", SavedState::Failed),
            ("web/c.txt", SavedState::Cleaned)
        ])
    );
    assert_eq!(status(&f), [" D web/b.txt"]);
    assert_eq!(read(&f, "web/b.txt/kept.ignored"), "somebody's\n");
    let saved = format!("refs/shadows/saved/{id}");
    let changed = f.git(&["diff", "--name-only", "HEAD", &saved]);
    assert_eq!(changed.lines().count(), 3, "{changed}");
    assert!(!held(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn a_machine_with_no_git_identity_still_saves() {
    let (f, id) = at_work().await;
    f.git(&["config", "--unset", "user.email"]);
    f.git(&["config", "--unset", "user.name"]);
    f.git(&["config", "user.useConfigOnly", "true"]);
    f.put("web/a.txt", "changed\n");
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), Vec::<String>::new());
    let saved = format!("refs/shadows/saved/{id}");
    let author = f.git(&["log", "-1", "--format=%an <%ae>", &saved]);
    assert_eq!(author.trim(), "Shadows <shadows@localhost>");
    f.finish().await;
}

#[tokio::test]
async fn a_question_to_a_stopped_attempt_saves_when_it_closes() {
    let f = fixture().await;
    f.hold();
    let attempt = f.start("s1", 5).await.unwrap();
    f.core.runs().stop(&attempt.id).await.unwrap();
    let grant = planner_grant(&f).await;
    f.core
        .runs()
        .message_agent(&grant, &f.workflow, 5, "Why?".into())
        .await
        .unwrap();
    // The question is on its way while the attempt's scope waits to be freed.
    f.put("web/half.txt", "half\n");
    sqlx::query("UPDATE run_attempts SET released_at=NULL WHERE id=?")
        .bind(attempt.id.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
    freed(&f, &attempt.id).await;
    assert_eq!(status(&f), Vec::<String>::new());
    let files = named(&[("web/half.txt", SavedState::Cleaned)]);
    assert_eq!(states(&f, &attempt.id).await, files);
    f.finish().await;
}

#[tokio::test]
async fn a_save_asks_no_planner_for_a_note() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "changed\n");
    let code = f.core.codebase();
    code.start(shadows_core::CodebaseConfig {
        rescan_every: Duration::from_secs(60),
        debounce: Duration::from_millis(100),
    })
    .await
    .unwrap();
    // As a Planner's turn holds the project.
    let warm = code.hold(&f.project).await;
    for _ in 0..200 {
        let status = code.status(&f.project).await.unwrap();
        if status.state == shadows_core::IndexState::Ready {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let turn = code.hold(&f.project).await;
    f.core.runs().stop(&id).await.unwrap();
    f.put("person.md", "seen\n");
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(read(&f, "web/a.txt"), "start\n");
    assert_eq!(turn.changed().await, ["person.md"]);
    drop((turn, warm));
    f.core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
