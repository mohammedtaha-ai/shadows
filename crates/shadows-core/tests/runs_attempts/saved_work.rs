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
    let (id, _) = f.begin(5).await;
    // Every file these tests have it write.
    let numbered: Vec<String> = (0..9).map(|n| format!("web/f{n}.txt")).collect();
    let mut wrote = vec!["web/a.txt", "web/b.txt", "web/c.txt", "web/new.txt"];
    wrote.extend([
        "web/deep/new.txt",
        "web/one.txt",
        "web/run.log",
        "web/two.txt",
        "web/z.txt",
    ]);
    wrote.extend(numbered.iter().map(String::as_str));
    f.wrote(&id, &wrote).await;
    id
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

pub(crate) async fn freed(f: &Fixture, id: &AttemptId) {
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

/// A repository names programs for git in three ways: a hook file, a hook in its configuration
/// and a file watcher. The commit Shadows makes of an attempt's files starts none of them.
#[tokio::test]
async fn a_save_runs_no_hook_the_repository_holds() {
    let (f, id) = at_work().await;
    let ran = f.root.join(".git").join("ran.txt");
    let plant = |name: &str| format!("echo {name} >> \"{}\"", ran.to_string_lossy());
    for event in ["reference-transaction", "post-index-change"] {
        let hook = f.root.join(".git").join("hooks").join(event);
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, format!("#!/bin/sh\n{}\n", plant(event))).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    f.git(&["config", "hook.planted.event", "reference-transaction"]);
    f.git(&["config", "hook.planted.command", &plant("configured")]);
    f.git(&["config", "core.fsmonitor", &plant("watcher")]);
    let _ = std::fs::remove_file(&ran);
    f.put("web/a.txt", "changed\n");

    f.core.runs().stop(&id).await.unwrap();

    assert_eq!(std::fs::read_to_string(&ran).ok(), None);
    // The person's own git still runs them, so they were there to run.
    assert_eq!(saved_text(&f, &id, "", "web/a.txt"), "changed\n");
    f.git(&["update-ref", "refs/heads/other", "HEAD"]);
    f.git(&["status"]);
    let theirs = std::fs::read_to_string(&ran).unwrap();
    assert!(theirs.contains("reference-transaction"), "{theirs}");
    assert!(theirs.contains("watcher"), "{theirs}");
    f.finish().await;
}

#[tokio::test]
async fn a_failed_turn_saves_its_files_too() {
    let f = fixture().await;
    std::fs::create_dir_all(f.root.join("web")).unwrap();
    // The turn's own edit call writes the file, and the turn ends with no commit.
    let prompt = "edits web/half.txt";
    f.core.runs().set_first_prompt_for_tests(prompt);
    let id = f.start("s1", 5).await.unwrap().id;
    freed(&f, &id).await;
    let now = f.core.runs().attempt(&id).await.unwrap();
    assert_eq!(now.state, AttemptState::Failed);
    assert_eq!(status(&f), Vec::<String>::new());
    assert_eq!(saved_text(&f, &id, "", "web/half.txt"), "the agent's\n");
    f.finish().await;
}

#[tokio::test]
async fn another_tasks_check_is_judged_on_a_clean_folder() {
    let (f, checked, _, _) = candidate(vec![cmd(&["git", "--version"])]).await;
    let (other, _) = f.begin(5).await;
    f.put("web/unfinished.go", "package unfinished\n");
    f.wrote(&other, &["web/unfinished.go"]).await;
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
    f.wrote(&id, &["web/half.txt"]).await;
    let stopped = f.core.runs().stop(&id).await.unwrap();
    assert_eq!(stopped.state, AttemptState::Stopped);
    let rows = f.core.runs().check_results(&checked).await.unwrap();
    assert!(rows[0].finished_at.is_none(), "Stop waited for the check");
    assert!(held(&f, &id).await);
    let again = f.start("again", 5).await;
    assert!(
        matches!(again, Err(RunsError::TaskBusy { .. })),
        "{again:?}"
    );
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
    f.wrote(&first.id, &["web/one.txt"]).await;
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
    f.wrote(&attempt.id, &["web/half.txt"]).await;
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

/// Follows the project's files, as a running daemon does while a Planner's turn holds it.
async fn follow_files(f: &Fixture) {
    let code = f.core.codebase();
    code.start(shadows_core::CodebaseConfig {
        rescan_every: Duration::from_secs(60),
        debounce: Duration::from_millis(100),
    })
    .await
    .unwrap();
    for _ in 0..200 {
        let status = code.status(&f.project).await.unwrap();
        if status.state == shadows_core::IndexState::Ready {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the project's files were not listed");
}

#[tokio::test]
async fn a_save_asks_no_planner_for_a_note() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "changed\n");
    let warm = f.core.codebase().hold(&f.project).await;
    follow_files(&f).await;
    let turn = f.core.codebase().hold(&f.project).await;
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

/// What the restore tests start from: T5 stopped with these files saved.
async fn stopped_with(files: &[(&str, &str)]) -> (Fixture, AttemptId) {
    let (f, id) = at_work().await;
    for (path, text) in files {
        f.put(path, text);
    }
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), Vec::<String>::new());
    (f, id)
}

async fn restored(f: &Fixture, id: &AttemptId) -> bool {
    let saved = f.core.runs().attempt(id).await.unwrap().saved.unwrap();
    saved.restored_at.is_some()
}

async fn attempts(f: &Fixture) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM run_attempts")
        .fetch_one(f.storage.reader())
        .await
        .unwrap()
}

/// What the attempt's executor was first told.
async fn brief(f: &Fixture, attempt: &Attempt) -> String {
    let entries = f.core.threads().entries(&attempt.thread_id).await.unwrap();
    entries
        .into_iter()
        .find(|entry| entry.kind == ThreadEntryKind::UserMessage)
        .expect("the executor was sent its first turn")
        .body
}

/// Version 2 of the plan, approved, with `edit` made to its draft first.
async fn next_version(f: &Fixture, edit: &[PlanOp], renumber: Option<(u32, u32)>) -> WorkflowId {
    let grant = planner_grant(f).await;
    let plans = f.core.plans();
    let plan = plans.get(&f.workflow).await.unwrap();
    let writer = Writer::Planner {
        thread: grant.thread_id.unwrap(),
        grant: grant.id,
    };
    let next = plans
        .start_draft_for_test(
            &command("next"),
            &writer,
            &f.project,
            Some(&plan.plan_id),
            Some(&f.workflow),
            None,
            Some("Correction"),
            None,
            &[],
        )
        .await
        .unwrap()
        .workflow_id;
    if let Some((from, to)) = renumber {
        sqlx::query("UPDATE task SET number=? WHERE workflow_id=? AND number=?")
            .bind(to)
            .bind(next.as_str())
            .bind(from)
            .execute(f.storage.reader())
            .await
            .unwrap();
    }
    for (at, op) in edit.iter().enumerate() {
        let revision = plans.get(&next).await.unwrap().revision;
        plans
            .edit_plan_for_test(
                &command(&format!("edit-next-{at}")),
                &writer,
                None,
                &next,
                revision,
                std::slice::from_ref(op),
            )
            .await
            .unwrap();
    }
    let revision = plans.get(&next).await.unwrap().revision;
    plans
        .approve_plan_for_test(&command("approve-next"), &next, revision)
        .await
        .unwrap();
    for task in plans.get(&next).await.unwrap().tasks {
        let work = (&next, 2, task.content.number);
        shadows_core::testing::allow_direct(&f.core, &f.project, work).await;
    }
    next
}

/// T5 of version 2 with other writes, or with a contract that reads `needs`.
async fn changed_five(f: &Fixture, writes: &str, needs: Option<&str>) -> PlanOp {
    let plan = f.core.plans().get(&f.workflow).await.unwrap();
    let mut five = plan
        .tasks
        .into_iter()
        .find(|t| t.content.number == 5)
        .unwrap()
        .content;
    five.writes = vec![writes.into()];
    five.contract = needs.map(|path| shadows_core::TaskContract {
        files: vec![shadows_core::FileWork {
            path: path.into(),
            action: shadows_core::FileAction::Read,
            purpose: "the work".into(),
        }],
        ..Default::default()
    });
    PlanOp::TaskUpdate { task: five }
}

#[tokio::test]
async fn the_next_attempt_finds_its_saved_files_in_place() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "changed\n");
    f.put("web/deep/new.txt", "new\n");
    std::fs::remove_file(f.root.join("web/b.txt")).unwrap();
    f.core.runs().stop(&id).await.unwrap();

    // The turn of this one ends at once, so its files are set aside again.
    let second = f.start("s2", 5).await.unwrap();
    assert_eq!(second.number, 2);
    let told = brief(&f, &second).await;
    for text in ["Attempt 1", "web/a.txt", "web/b.txt", "web/deep/new.txt"] {
        assert!(told.contains(text), "{text}: {told}");
    }
    assert!(restored(&f, &id).await && !has_ref(&f, &id));
    freed(&f, &second.id).await;
    assert_eq!(status(&f), Vec::<String>::new());

    f.hold();
    let third = f.start("s3", 5).await.unwrap();
    assert_eq!(third.state, AttemptState::Running);
    assert_eq!(
        status(&f),
        [" M web/a.txt", " D web/b.txt", "?? web/deep/new.txt"]
    );
    assert_eq!(read(&f, "web/a.txt"), "changed\n");
    assert_eq!(read(&f, "web/deep/new.txt"), "new\n");
    // The same command answers the attempt and touches nothing.
    f.put("web/a.txt", "further\n");
    assert_eq!(f.start("s3", 5).await.unwrap().id, third.id);
    assert_eq!(read(&f, "web/a.txt"), "further\n");
    f.finish().await;
}

#[tokio::test]
async fn a_file_staged_then_edited_keeps_both_contents() {
    let (f, id) = at_work().await;
    let (staged, edited) = ("line\n".repeat(100), "line\n".repeat(120));
    for path in ["web/a.txt", "web/new.txt"] {
        f.put(path, &staged);
        f.git(&["add", path]);
        f.put(path, &edited);
    }
    f.git(&["rm", "-q", "--cached", "web/b.txt"]);
    let before = status(&f);
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), Vec::<String>::new());
    f.hold();
    f.start("s2", 5).await.unwrap();
    for path in ["web/a.txt", "web/new.txt"] {
        assert_eq!(f.git(&["show", &format!(":{path}")]), staged);
        assert_eq!(read(&f, path), edited);
    }
    assert_eq!(status(&f), before);
    f.finish().await;
}

#[tokio::test]
async fn files_come_back_byte_for_byte_whatever_git_does_to_line_endings() {
    let (f, id) = at_work().await;
    f.git(&["config", "core.autocrlf", "true"]);
    f.put("web/a.txt", "one\ntwo\n");
    f.put("web/z.txt", "blocked\n");
    f.core.runs().stop(&id).await.unwrap();
    std::fs::write(f.root.join(".git/info/exclude"), "*.ignored\n").unwrap();
    f.put("web/z.txt/x.ignored", "somebody's\n");
    // Half back, it is still the saved content, so the undo knows it.
    let failed = f.start("s2", 5).await.unwrap();
    assert_eq!(failed.state, AttemptState::Failed);
    assert_eq!(status(&f), Vec::<String>::new());
    std::fs::remove_dir_all(f.root.join("web/z.txt")).unwrap();
    f.hold();
    f.start("s3", 5).await.unwrap();
    assert_eq!(read(&f, "web/a.txt"), "one\ntwo\n");
    f.finish().await;
}

use core_runs::{ClashReason, SavedClash};

fn clash(path: &str, why: ClashReason) -> Vec<SavedClash> {
    let path = path.to_string();
    vec![SavedClash { path, why }]
}

/// Start at `workflow`'s T5 is refused over `expected`, writes nothing, and the task's page
/// says the same.
async fn refused_over(f: &Fixture, at: (&WorkflowId, i64), id: &AttemptId, files: &[SavedClash]) {
    let (before, held, head) = (status(f), attempts(f).await, f.head());
    let refused = f.core.runs().start("no".into(), at.0, at.1, 5).await;
    match &refused {
        Err(RunsError::SavedClash { files: found }) => assert_eq!(found, files),
        other => panic!("{other:?}"),
    }
    let start = f.core.runs().task(at.0, at.1, 5).await.unwrap().start;
    assert!(!start.allowed);
    assert_eq!(start.code.as_deref(), Some("saved_clash"));
    assert_eq!(start.clash, files);
    assert!(start.reason.unwrap().contains(&files[0].path));
    assert_eq!(attempts(f).await, held);
    assert_eq!((status(f), f.head()), (before, head));
    assert!(!restored(f, id).await && has_ref(f, id));
}

#[tokio::test]
async fn a_clash_refuses_the_start_and_names_the_paths() {
    let files = [("web/a.txt", "attempt\n"), ("web/new.txt", "attempt\n")];
    // Changed in the folder, an ignored file among them: git's status does not list it.
    let (f, id) = stopped_with(&files).await;
    f.put("web/a.txt", "the person's\n");
    let changed = clash("web/a.txt", ClashReason::Changed);
    refused_over(&f, (&f.workflow, 1), &id, &changed).await;
    f.git(&["checkout", "-q", "web/a.txt"]);
    std::fs::write(f.root.join(".git/info/exclude"), "new.txt\n").unwrap();
    f.put("web/new.txt", "the person's\n");
    let changed = clash("web/new.txt", ClashReason::Changed);
    refused_over(&f, (&f.workflow, 1), &id, &changed).await;
    std::fs::remove_file(f.root.join("web/new.txt")).unwrap();
    // Committed since.
    f.put("web/a.txt", "the person's\n");
    f.commit(&["web/a.txt"], "theirs");
    let committed = clash("web/a.txt", ClashReason::Committed);
    refused_over(&f, (&f.workflow, 1), &id, &committed).await;
    f.finish().await;

    // Outside what the new version may write.
    let (f, id) = stopped_with(&files).await;
    let narrower = changed_five(&f, "web/new.txt", None).await;
    let next = next_version(&f, &[narrower], None).await;
    let outside = clash("web/a.txt", ClashReason::OutsideWrites);
    refused_over(&f, (&next, 2), &id, &outside).await;
    f.finish().await;
}

#[tokio::test]
async fn starting_without_the_saved_files_is_recorded() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    f.put("web/a.txt", "the person's\n");
    let runs = f.core.runs();
    let second = runs
        .start_without_saved("without".into(), &f.workflow, 1, 5)
        .await
        .unwrap();
    let told = brief(&f, &second).await;
    let sha = f.git(&["rev-parse", &format!("refs/shadows/saved/{id}")]);
    let how = format!("git show {}:./", sha.trim());
    assert!(told.contains(&how) && told.contains("web/a.txt"), "{told}");
    let saved = runs.attempt(&id).await.unwrap().saved.unwrap();
    assert!(saved.skipped && saved.restored_at.is_none());
    // The choice is part of the command.
    let other = runs.start("without".into(), &f.workflow, 1, 5).await;
    assert!(matches!(other, Err(RunsError::CommandConflict)));
    freed(&f, &second.id).await;
    // What the folder held was in the second attempt's writes: that is what comes back now.
    f.hold();
    f.start("s3", 5).await.unwrap();
    assert_eq!(read(&f, "web/a.txt"), "the person's\n");
    assert!(has_ref(&f, &id));
    f.finish().await;
}

#[tokio::test]
async fn a_planners_start_cannot_skip_a_clash() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    f.put("web/a.txt", "the person's\n");
    let grant = planner_grant(&f).await;
    let refused = f.core.runs().start_for(&grant, &f.workflow, 5).await;
    let refused = refused.unwrap_err();
    assert_eq!(refused.code(), "saved_clash");
    let text = refused.to_string();
    assert!(text.contains("the person starts without them"), "{text}");
    assert_eq!(attempts(&f).await, 1);
    assert!(!restored(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn a_clash_after_the_check_fails_the_attempt_and_saves_nothing() {
    let files = [("web/a.txt", "attempt\n"), ("web/new.txt", "attempt\n")];
    let (f, id) = stopped_with(&files).await;
    let (reached, go) = f.core.runs().gate_admission_for_tests();
    let (start, ()) = tokio::join!(f.start("s2", 5), async {
        reached.await.unwrap();
        f.put("web/a.txt", "the person's\n");
        go.send(()).unwrap();
    });
    let failed = start.unwrap();
    assert_eq!(failed.state, AttemptState::Failed);
    assert!(failed.reason.as_ref().unwrap().contains("web/a.txt"));
    assert!(failed.saved.is_none() && !has_ref(&f, &failed.id));
    assert_eq!(status(&f), [" M web/a.txt"]);
    assert_eq!(read(&f, "web/a.txt"), "the person's\n");
    assert!(!held(&f, &failed.id).await && !restored(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn a_restore_that_fails_halfway_is_undone() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "attempt\n");
    f.put("web/f0.txt", "staged\n");
    f.git(&["add", "web/f0.txt"]);
    for n in 0..9 {
        f.put(&format!("web/f{n}.txt"), "attempt\n");
    }
    f.core.runs().stop(&id).await.unwrap();
    // A folder with somebody's ignored file stands where the sixth goes.
    std::fs::write(f.root.join(".git/info/exclude"), "*.ignored\n").unwrap();
    f.put("web/f4.txt/x.ignored", "somebody's\n");
    let failed = f.start("s2", 5).await.unwrap();
    assert_eq!(failed.state, AttemptState::Failed);
    assert!(failed.reason.as_ref().unwrap().contains("web/f4.txt"));
    assert!(failed.saved.is_none());
    assert_eq!(status(&f), Vec::<String>::new());
    assert_eq!(read(&f, "web/f4.txt/x.ignored"), "somebody's\n");
    assert!(!held(&f, &failed.id).await && !restored(&f, &id).await);
    let saved = format!("refs/shadows/saved/{id}");
    let changed = f.git(&["diff", "--name-only", "HEAD", &saved]);
    assert_eq!(changed.lines().count(), 10, "{changed}");

    std::fs::remove_dir_all(f.root.join("web/f4.txt")).unwrap();
    f.hold();
    f.start("s3", 5).await.unwrap();
    assert_eq!(status(&f).len(), 10);
    assert_eq!(f.git(&["show", ":web/f0.txt"]), "staged\n");
    f.finish().await;
}

#[tokio::test]
async fn an_undo_that_fails_keeps_the_scope() {
    let f = fixture().await;
    f.put("backend/app/a.txt", "start\n");
    f.commit(&["backend/app/a.txt"], "seed");
    let blob = f.git(&["rev-parse", "HEAD:backend/app/a.txt"]);
    let (id, _) = f.begin(3).await;
    f.put("backend/app/a.txt", "attempt\n");
    f.put("backend/app/new.txt", "attempt\n");
    f.wrote(&id, &["backend/app/a.txt", "backend/app/new.txt"])
        .await;
    f.core.runs().stop(&id).await.unwrap();
    std::fs::write(f.root.join(".git/info/exclude"), "*.ignored\n").unwrap();
    f.put("backend/app/new.txt/x.ignored", "somebody's\n");
    // HEAD's own content cannot be read, so what was put back cannot be taken out again.
    let (folder, name) = blob.trim().split_at(2);
    let object = f.root.join(".git/objects").join(folder).join(name);
    let away = f.root.join(".git/away");
    std::fs::rename(&object, &away).unwrap();

    let failed = f.start("s2", 3).await.unwrap();
    assert_eq!(failed.state, AttemptState::Failed);
    assert_eq!(read(&f, "backend/app/a.txt"), "attempt\n");
    assert!(held(&f, &failed.id).await);
    let other = f.start("other", 4).await;
    assert_eq!(kept_by(other), (3, HeldWhy::Ending));
    assert!(f.core.runs().stop(&failed.id).await.is_err());
    assert!(held(&f, &failed.id).await);

    std::fs::rename(&away, &object).unwrap();
    let stopped = f.core.runs().stop(&failed.id).await.unwrap();
    assert!(stopped.saved.is_none());
    assert!(!held(&f, &failed.id).await && !restored(&f, &id).await);
    assert_eq!(status(&f), Vec::<String>::new());
    f.hold();
    f.start("other", 4).await.unwrap();
    f.finish().await;
}

#[tokio::test]
async fn a_carried_task_in_a_new_version_gets_the_save() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    let next = next_version(&f, &[], Some((5, 8))).await;
    let runs = f.core.runs();
    runs.choose_executor_for_test(&next, 8, "claude-code", "fake-large", Some("high"))
        .await
        .unwrap();
    f.hold();
    runs.start("v2".into(), &next, 2, 8).await.unwrap();
    assert_eq!(read(&f, "web/a.txt"), "attempt\n");
    assert!(restored(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn another_task_with_the_same_number_gets_nothing() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    let edit = [PlanOp::TaskRemove { number: 5 }, task(5, "web/**")];
    let next = next_version(&f, &edit, None).await;
    let runs = f.core.runs();
    runs.choose_executor_for_test(&next, 5, "claude-code", "fake-large", Some("high"))
        .await
        .unwrap();
    let started = runs.start("v2".into(), &next, 2, 5).await.unwrap();
    let told = brief(&f, &started).await;
    assert!(!told.contains("Attempt 1"), "{told}");
    assert_eq!(status(&f), Vec::<String>::new());
    assert!(!restored(&f, &id).await && has_ref(&f, &id));
    freed(&f, &started.id).await;
    // Files that were never saved are not handed to it either.
    f.put("web/a.txt", "the person's\n");
    sqlx::query("DELETE FROM run_attempts WHERE id=?")
        .bind(started.id.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
    let refused = runs.start("v2-again".into(), &next, 2, 5).await;
    assert!(
        matches!(refused, Err(RunsError::DirtyScope { .. })),
        "{refused:?}"
    );
    f.finish().await;
}

#[tokio::test]
async fn reading_a_task_puts_nothing_back() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    let start = f.core.runs().task(&f.workflow, 1, 5).await.unwrap().start;
    assert!(start.allowed && start.clash.is_empty(), "{start:?}");
    assert_eq!(status(&f), Vec::<String>::new());
    assert!(!restored(&f, &id).await && has_ref(&f, &id));
    f.finish().await;
}

#[tokio::test]
async fn a_refused_start_puts_nothing_back() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    let needs = changed_five(&f, "web/**", Some("missing/x.rs")).await;
    let next = next_version(&f, &[needs], None).await;
    let refused = f.core.runs().start("v2".into(), &next, 2, 5).await;
    assert!(
        matches!(refused, Err(RunsError::MissingInput { .. })),
        "{refused:?}"
    );
    assert_eq!(status(&f), Vec::<String>::new());
    assert!(!restored(&f, &id).await && has_ref(&f, &id));
    f.finish().await;
}

#[tokio::test]
async fn a_start_whose_session_fails_saves_the_files_again() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    let runs = f.core.runs();
    let choose = async |model: &str| {
        sqlx::query("UPDATE run_task_executors SET model=?")
            .bind(model)
            .execute(f.storage.reader())
            .await
            .unwrap();
    };
    choose("retired").await;
    let failed = runs.start("gone".into(), &f.workflow, 1, 5).await.unwrap();
    assert_eq!(failed.state, AttemptState::Failed);
    assert!(restored(&f, &id).await);
    assert_eq!(status(&f), Vec::<String>::new());
    assert_eq!(saved_text(&f, &failed.id, "", "web/a.txt"), "attempt\n");
    choose("fake-large").await;
    f.hold();
    f.start("s3", 5).await.unwrap();
    assert_eq!(read(&f, "web/a.txt"), "attempt\n");
    f.finish().await;
}

#[tokio::test]
async fn a_file_the_cleaning_could_not_move_is_no_clash() {
    let (f, id) = at_work().await;
    std::fs::write(f.root.join(".git/info/exclude"), "*.ignored\n").unwrap();
    f.put("web/a.txt", "attempt\n");
    std::fs::remove_file(f.root.join("web/b.txt")).unwrap();
    f.put("web/b.txt/kept.ignored", "somebody's\n");
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), [" D web/b.txt"]);
    let start = f.core.runs().task(&f.workflow, 1, 5).await.unwrap().start;
    assert!(start.allowed, "{start:?}");
    f.hold();
    f.start("s2", 5).await.unwrap();
    assert_eq!(status(&f), [" M web/a.txt", " D web/b.txt"]);
    assert_eq!(read(&f, "web/b.txt/kept.ignored"), "somebody's\n");
    f.finish().await;
}

/// What the task's page says lies aside.
async fn aside(f: &Fixture) -> Option<core_runs::SetAside> {
    let task = f.core.runs().task(&f.workflow, 1, 5).await.unwrap();
    task.set_aside
}

#[tokio::test]
async fn the_person_gets_the_files_back_with_no_other_start() {
    let (f, id) = stopped_with(&[("web/a.txt", "both\n"), ("web/new.txt", "new\n")]).await;
    let runs = f.core.runs();
    let why = Some("Not needed after all.".into());
    let done = runs.mark_done("done".into(), &f.workflow, 1, 5, true, why);
    assert!(done.await.unwrap().done);
    let lies = aside(&f).await.expect("a done task says it too");
    assert_eq!(lies.files, ["web/a.txt", "web/new.txt"]);
    assert_eq!((&lies.attempt_id, lies.clash.len()), (&id, 0));
    let saved = runs.attempt(&id).await.unwrap().saved.unwrap();
    assert_eq!(lies.saved_at, saved.saved_at);

    // Not under an agent that works on the task in the same folder.
    let thread = f.executor_thread(5).await;
    let other = f.chain_attempt(&thread, 5, 2, "running", None, false).await;
    let refused = runs.put_back_saved(&id).await;
    assert!(
        matches!(refused, Err(RunsError::TaskBusy { .. })),
        "{refused:?}"
    );
    assert_eq!(status(&f), Vec::<String>::new());
    let ends = "UPDATE run_attempts SET state='stopped', ended_at=started_at,
        released_at=started_at WHERE id=?";
    interrupted_write(&f, &other, ends).await;

    // A repeated press finds them there, and changes nothing the person did since.
    for text in ["both\n", "the person's\n"] {
        let back = runs.put_back_saved(&id).await.unwrap();
        assert!(back.saved.unwrap().restored_at.is_some());
        assert_eq!(read(&f, "web/a.txt"), text);
        f.put("web/a.txt", "the person's\n");
    }
    assert_eq!(read(&f, "web/new.txt"), "new\n");
    assert_eq!(aside(&f).await, None);
    assert!(!has_ref(&f, &id));
    let none = runs.put_back_saved(&other).await;
    assert!(matches!(none, Err(RunsError::NothingAside)), "{none:?}");
    f.finish().await;
}

/// An editor's own line endings, also mixed ones, are the person's bytes.
#[tokio::test]
async fn the_person_gets_every_byte_back() {
    let (f, id) = at_work().await;
    f.git(&["config", "core.autocrlf", "input"]);
    let texts = [
        ("web/a.txt", "one\r\nand mine\r\n"),
        ("web/b.txt", "crlf\r\nlf\nno end"),
    ];
    for (path, text) in texts {
        f.put(path, text);
    }
    f.core.runs().stop(&id).await.unwrap();
    assert_eq!(status(&f), Vec::<String>::new());
    f.core.runs().put_back_saved(&id).await.unwrap();
    for (path, text) in texts {
        assert_eq!(read(&f, path), text);
    }
    f.finish().await;
}

#[tokio::test]
async fn files_that_changed_since_do_not_go_back_and_are_named() {
    let (f, id) = stopped_with(&[("web/a.txt", "both\n"), ("web/new.txt", "new\n")]).await;
    f.put("web/a.txt", "the person's\n");
    let changed = clash("web/a.txt", ClashReason::Changed);
    assert_eq!(aside(&f).await.unwrap().clash, changed);
    match f.core.runs().put_back_saved(&id).await {
        Err(RunsError::SavedClash { files }) => assert_eq!(files, changed),
        other => panic!("{other:?}"),
    }
    assert_eq!(status(&f), [" M web/a.txt"]);
    assert_eq!(read(&f, "web/a.txt"), "the person's\n");
    assert!(!restored(&f, &id).await && has_ref(&f, &id));
    f.finish().await;
}

#[tokio::test]
async fn a_return_the_person_asked_for_is_undone_when_cut_short() {
    let (f, id) = stopped_with(&[("web/a.txt", "a\n"), ("web/b.txt", "b\n")]).await;
    let begun = "UPDATE run_attempt_saved SET restoring_by=attempt_id WHERE attempt_id=?";
    interrupted_write(&f, &id, begun).await;
    f.put("web/a.txt", "a\n");
    let runs = f.core.runs();
    runs.recover().await.unwrap();
    let half = "SELECT count(*) FROM run_attempt_saved WHERE restoring_by IS NOT NULL";
    for _ in 0..600 {
        let half = sqlx::query_scalar::<_, i64>(half);
        if half.fetch_one(f.storage.reader()).await.unwrap() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(status(&f), Vec::<String>::new());
    // Pressed again it goes through, over half a return as well.
    interrupted_write(&f, &id, begun).await;
    f.put("web/a.txt", "a\n");
    runs.put_back_saved(&id).await.unwrap();
    assert_eq!(status(&f), [" M web/a.txt", " M web/b.txt"]);
    f.finish().await;
}

#[tokio::test]
async fn a_restore_asks_no_planner_for_a_note() {
    let (f, id) = stopped_with(&[("web/a.txt", "attempt\n")]).await;
    let warm = f.core.codebase().hold(&f.project).await;
    follow_files(&f).await;
    let turn = f.core.codebase().hold(&f.project).await;
    f.hold();
    f.start("s2", 5).await.unwrap();
    f.put("person.md", "seen\n");
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert!(restored(&f, &id).await);
    assert_eq!(read(&f, "web/a.txt"), "attempt\n");
    assert_eq!(turn.changed().await, ["person.md"]);
    drop((turn, warm));
    f.release();
    f.core
        .shut_down(Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// Leave the durable writes at the boundary where a daemon stopped.
async fn interrupted_write(f: &Fixture, id: &AttemptId, sql: &'static str) {
    let id = id.to_string();
    f.storage
        .write_txn(move |conn| {
            Box::pin(async move {
                sqlx::query(sql).bind(id).execute(&mut *conn).await?;
                Ok(())
            })
        })
        .await
        .unwrap();
}

async fn recover_and_wait(f: &Fixture, id: &AttemptId) {
    f.core.runs().recover().await.unwrap();
    freed(f, id).await;
}

#[tokio::test]
async fn recovery_saves_an_interrupted_attempts_files() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "unfinished\n");
    recover_and_wait(&f, &id).await;
    assert!(has_ref(&f, &id));
    assert_eq!(saved_text(&f, &id, "", "web/a.txt"), "unfinished\n");
    assert!(status(&f).is_empty());
    f.finish().await;
}

#[tokio::test]
async fn recovery_finishes_a_save_the_last_daemon_did_not() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "unfinished\n");
    interrupted_write(
        &f,
        &id,
        "UPDATE run_attempts SET state='stopped',
        ended_at=started_at WHERE id=?",
    )
    .await;
    recover_and_wait(&f, &id).await;
    assert!(has_ref(&f, &id));
    assert!(status(&f).is_empty());
    f.finish().await;
}

async fn unrelease(f: &Fixture, id: &AttemptId) {
    interrupted_write(f, id, "UPDATE run_attempts SET released_at=NULL WHERE id=?").await;
}

#[tokio::test]
async fn recovery_finishes_a_cleaning() {
    let (f, id) = stopped_with(&[
        ("web/a.txt", "a\n"),
        ("web/b.txt", "b\n"),
        ("web/c.txt", "c\n"),
    ])
    .await;
    unrelease(&f, &id).await;
    interrupted_write(
        &f,
        &id,
        "UPDATE run_attempt_saved SET cleaned_at=NULL,
        files_json=replace(files_json,'cleaned','left') WHERE attempt_id=?",
    )
    .await;
    f.put("web/b.txt", "b\n");
    f.put("web/c.txt", "mine\n");
    recover_and_wait(&f, &id).await;
    assert_eq!(
        states(&f, &id).await,
        named(&[
            ("web/a.txt", SavedState::Cleaned),
            ("web/b.txt", SavedState::Cleaned),
            ("web/c.txt", SavedState::Kept)
        ])
    );
    assert_eq!(read(&f, "web/b.txt"), "start\n");
    assert_eq!(read(&f, "web/c.txt"), "mine\n");
    f.finish().await;
}

#[tokio::test]
async fn recovery_takes_up_a_copy_the_row_does_not_name() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "only staged\n");
    f.git(&["add", "web/a.txt"]);
    f.put("web/a.txt", "start\n");
    f.core.runs().stop(&id).await.unwrap();
    unrelease(&f, &id).await;
    interrupted_write(
        &f,
        &id,
        "UPDATE run_attempt_saved SET cleaned_at=NULL,commit_sha=NULL,
        files_json=replace(files_json,'cleaned','left') WHERE attempt_id=?",
    )
    .await;
    recover_and_wait(&f, &id).await;
    f.hold();
    f.start("again", 5).await.unwrap();
    assert_eq!(f.git(&["show", ":web/a.txt"]), "only staged\n");
    assert_eq!(read(&f, "web/a.txt"), "start\n");
    f.finish().await;
}

/// A daemon that stopped as attempt 2 began to put back what attempt 1 left.
async fn begun_restore() -> (Fixture, AttemptId, AttemptId) {
    let (f, id) = stopped_with(&[
        ("web/a.txt", "a\n"),
        ("web/b.txt", "b\n"),
        ("web/c.txt", "c\n"),
    ])
    .await;
    let thread = f.executor_thread(5).await;
    let next = f.chain_attempt(&thread, 5, 2, "running", None, false).await;
    interrupted_write(
        &f,
        &next,
        r#"UPDATE run_attempts SET commit_sha=NULL,
        writes_json='["web/**"]' WHERE id=?"#,
    )
    .await;
    interrupted_write(
        &f,
        &id,
        "UPDATE run_attempt_saved SET restoring_by='chain-5-2'
        WHERE attempt_id=?",
    )
    .await;
    (f, id, next)
}

async fn half_restore(person: bool) -> (Fixture, AttemptId) {
    let (f, id, next) = begun_restore().await;
    f.put("web/a.txt", "a\n");
    f.put("web/b.txt", if person { "mine\n" } else { "b\n" });
    recover_and_wait(&f, &next).await;
    assert!(!restored(&f, &id).await);
    assert!(f.core.runs().attempt(&next).await.unwrap().saved.is_none());
    (f, id)
}

#[tokio::test]
async fn recovery_undoes_half_a_restore() {
    let (f, id) = half_restore(false).await;
    assert!(status(&f).is_empty());
    assert_eq!(states(&f, &id).await.len(), 3);
    f.hold();
    f.start("again", 5).await.unwrap();
    assert_eq!(status(&f).len(), 3);
    f.finish().await;
}

#[tokio::test]
async fn recovery_leaves_a_file_the_person_changed_during_a_restore() {
    let (f, _) = half_restore(true).await;
    assert_eq!(status(&f), [" M web/b.txt"]);
    assert_eq!(read(&f, "web/b.txt"), "mine\n");
    f.finish().await;
}

#[tokio::test]
async fn a_start_during_recovery_waits_for_the_save() {
    let (f, id) = at_work().await;
    f.put("web/a.txt", "unfinished\n");
    let (copied, go) = f.core.runs().gate_cleaning_for_tests();
    f.core.runs().recover().await.unwrap();
    // The gate, not elapsed time, holds the copy during the racing Start.
    tokio::time::timeout(Duration::from_secs(90), copied)
        .await
        .expect("recovery never reached the cleaning gate")
        .unwrap();
    let busy = f.start("busy", 5).await;
    assert!(matches!(busy, Err(RunsError::TaskBusy { .. })), "{busy:?}");
    go.send(()).unwrap();
    freed(&f, &id).await;
    f.hold();
    f.start("again", 5).await.unwrap();
    assert_eq!(read(&f, "web/a.txt"), "unfinished\n");
    f.finish().await;
}

#[tokio::test]
async fn a_missing_folder_frees_the_scope() {
    let (f, id) = at_work().await;
    let moved = f.root.with_extension("elsewhere");
    std::fs::rename(&f.root, &moved).unwrap();
    recover_and_wait(&f, &id).await;
    std::fs::rename(moved, &f.root).unwrap();
    assert!(f.core.runs().attempt(&id).await.unwrap().saved.is_none());
    f.finish().await;
}

#[tokio::test]
async fn a_missing_folder_leaves_an_unfinished_return_free_to_take() {
    let (f, id, next) = begun_restore().await;
    let moved = f.root.with_extension("elsewhere");
    std::fs::rename(&f.root, &moved).unwrap();
    recover_and_wait(&f, &next).await;
    std::fs::rename(moved, &f.root).unwrap();
    f.hold();
    let again = f.start("again", 5).await.unwrap();
    assert_eq!(again.state, AttemptState::Running, "{:?}", again.reason);
    assert_eq!(read(&f, "web/a.txt"), "a\n");
    assert!(restored(&f, &id).await);
    f.finish().await;
}

#[tokio::test]
async fn a_stop_before_recovery_finishes_the_save_and_loses_no_file() {
    let (f, id) = stopped_with(&[("web/a.txt", "a\n"), ("web/b.txt", "b\n")]).await;
    // The daemon stopped after the copy, with the first of the two files cleaned.
    unrelease(&f, &id).await;
    interrupted_write(
        &f,
        &id,
        "UPDATE run_attempt_saved SET cleaned_at=NULL,
        files_json=replace(files_json,'cleaned','left') WHERE attempt_id=?",
    )
    .await;
    f.put("web/b.txt", "b\n");
    f.core.runs().stop(&id).await.unwrap();
    assert!(!held(&f, &id).await);
    assert_eq!(status(&f), Vec::<String>::new());
    let cleaned = SavedState::Cleaned;
    let both = named(&[("web/a.txt", cleaned), ("web/b.txt", cleaned)]);
    assert_eq!(states(&f, &id).await, both);
    assert_eq!(saved_text(&f, &id, "", "web/a.txt"), "a\n");
    assert_eq!(saved_text(&f, &id, "", "web/b.txt"), "b\n");
    f.finish().await;
}
