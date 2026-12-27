//! Attempts that each work in a folder of their own: real worktrees of a real repository, with
//! the fake agent running in them.
use super::*;
use core_runs::{ConfirmationState, WitnessSaid};
use serde_json::json;
use shadows_core::workspaces::{
    DirectRequest, Mode, Preparing, WorkOwner, Workspace, WorkspaceState, WorkspacesError,
    Writer as Wrote,
};

/// Git ignores the files that hold a scripted turn, in every folder of the repository.
pub(super) async fn unasked(approve: bool) -> Fixture {
    let f = fixture_unasked(approve, None, "Web", None).await;
    f.ignore_scripts();
    f
}

impl Fixture {
    fn ignore_scripts(&self) {
        std::fs::write(self.root.join(".git/info/exclude"), "release\nstay\n").unwrap();
    }

    async fn work(&self, attempt: &Attempt) -> Workspace {
        let id = attempt.workspace_id.as_ref().expect("a folder of its own");
        self.core.workspaces().get(id).await.unwrap()
    }

    pub(super) async fn folder(&self, attempt: &Attempt) -> PathBuf {
        PathBuf::from(self.work(attempt).await.folder)
    }

    /// The grant its executor calls Shadows with.
    async fn executor(&self, attempt: &Attempt) -> Grant {
        let (project, thread) = (self.project.clone(), attempt.thread_id.clone());
        let scope = TaskScope {
            workflow: attempt.workflow_id.to_string(),
            version: attempt.version,
            task: attempt.task,
        };
        let issued = self.storage.write_txn(move |conn| {
            Box::pin(async move {
                shadows_core::Grants::issue_executor_grant_in(conn, &project, &thread, scope).await
            })
        });
        issued.await.unwrap().0
    }

    /// The attempt commits `path` in its folder, reports it and ends its turn.
    async fn builds(&self, attempt: &Attempt, path: &str, text: &str) -> Attempt {
        let folder = self.folder(attempt).await;
        let sha = commit_in(&folder, path, text);
        let grant = self.executor(attempt).await;
        let reported = self.report(&grant, &sha).await.unwrap();
        std::fs::write(folder.join("release"), "").unwrap();
        self.ended(&reported).await;
        reported
    }

    /// Its turn is over, and nothing answers in its session.
    async fn ended(&self, attempt: &Attempt) {
        let turn = attempt.operation_id.clone().unwrap();
        for _ in 0..600 {
            let turns = self.core.turns().operations(&attempt.thread_id).await;
            let turns = turns.unwrap();
            if (turns.iter()).any(|one| one.id == turn && one.finished_at.is_some()) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the turn never ended");
    }

    async fn done(&self, command: &str, task: u32, done: bool) {
        self.core
            .runs()
            .mark_done(command.into(), &self.workflow, 1, task, done, None)
            .await
            .unwrap();
    }

    fn status(&self) -> String {
        self.git(&["status", "--porcelain", "-uall"])
    }
}

pub(super) fn put_in(folder: &Path, path: &str, text: &str) {
    let at = folder.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn commit_in(folder: &Path, path: &str, text: &str) -> String {
    put_in(folder, path, text);
    git(folder, &["add", "--", path]);
    git(folder, &["commit", "-q", "-m", path]);
    git(folder, &["rev-parse", "HEAD"]).trim().to_string()
}

fn text_in(folder: &Path, path: &str) -> String {
    std::fs::read_to_string(folder.join(path)).unwrap_or_default()
}

async fn until(what: &str, mut holds: impl AsyncFnMut() -> bool) {
    for _ in 0..600 {
        if holds().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("never: {what}");
}

#[tokio::test]
async fn two_agents_write_one_file_at_once_and_the_persons_edit_stays() {
    let f = unasked(true).await;
    f.put("README.md", "the person's, not committed\n");
    f.hold();
    let (one, two) = tokio::join!(f.start_apart("s1", 3), f.start_apart("s2", 5));
    let (one, two) = (one.unwrap(), two.unwrap());
    let (first, second) = (f.folder(&one).await, f.folder(&two).await);
    assert_ne!(first, second);
    assert_eq!(text_in(&first, "README.md"), "demo\n");

    put_in(&first, "README.md", "one\n");
    put_in(&second, "README.md", "two\n");
    assert_eq!(f.state_of(&one).await.state, AttemptState::Running);
    assert_eq!(f.state_of(&two).await.state, AttemptState::Running);
    for (attempt, folder) in [(&one, &first), (&two, &second)] {
        std::fs::write(folder.join("release"), "").unwrap();
        assert_eq!(f.settled(attempt).await.state, AttemptState::Failed);
        saved_work::freed(&f, &attempt.id).await;
    }

    // Each kept its own, and nothing of either reached the person.
    for (attempt, text) in [(&one, "one\n"), (&two, "two\n")] {
        let branch = f.work(attempt).await.branch;
        assert_eq!(f.git(&["show", &format!("{branch}:README.md")]), text);
    }
    assert_eq!(
        text_in(&f.root, "README.md"),
        "the person's, not committed\n"
    );
    assert_eq!(f.status(), " M README.md\n");
    f.finish().await;
}

/// The agent runs in the folder of its work, not only the files a test puts there.
#[tokio::test]
async fn the_agent_writes_in_the_folder_of_its_work() {
    let f = unasked(true).await;
    let script = "edits README.md";
    f.core.runs().set_first_prompt_for_tests(script);
    let attempt = f.start_apart("s1", 3).await.unwrap();
    assert_eq!(f.settled(&attempt).await.state, AttemptState::Failed);
    assert_eq!(
        text_in(&f.folder(&attempt).await, "README.md"),
        "the agent's\n"
    );
    assert_eq!(text_in(&f.root, "README.md"), "demo\n");
    assert_eq!(attempt_outside(&f, &attempt).await, [""; 0]);
    f.finish().await;
}

async fn attempt_outside(f: &Fixture, attempt: &Attempt) -> Vec<String> {
    f.state_of(attempt).await.wrote_outside
}

/// Nothing holds an agent to its folder, so a file it changed elsewhere is told, and stays as it
/// is: the person may have written there since.
#[tokio::test]
async fn what_an_agent_writes_outside_its_own_folder_is_told_and_left_as_it_is() {
    let f = unasked(true).await;
    let mine = f.root.join("README.md");
    let script = format!("edits {}", mine.display());
    f.core.runs().set_first_prompt_for_tests(&script);
    let attempt = f.start_apart("s1", 3).await.unwrap();
    assert_eq!(f.settled(&attempt).await.state, AttemptState::Failed);
    let told = vec![mine.to_string_lossy().replace('\\', "/")];
    until("the attempt names it", async || {
        attempt_outside(&f, &attempt).await == told
    })
    .await;
    assert_eq!(text_in(&f.root, "README.md"), "the agent's\n");

    let standing = f.core.project_state().standing().await.unwrap();
    let standing = serde_json::to_value(standing).unwrap();
    let stopped = &standing["projects"][0]["stopped"][0];
    assert_eq!(stopped["wrote_outside"], json!(told), "{standing:#}");
    f.finish().await;
}

/// Claude Code files what an agent used under the name of the folder it ran in.
#[tokio::test]
async fn what_an_agent_used_is_read_where_its_own_folder_keeps_it() {
    let f = unasked(true).await;
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    let folder = f.folder(&attempt).await;
    let turn = attempt.operation_id.as_ref().unwrap();
    until("its turn began", async || {
        let turns = f.core.turns().operations(&attempt.thread_id).await;
        let mut turns = turns.unwrap().into_iter();
        turns.any(|one| &one.id == turn && one.started_at.is_some())
    })
    .await;
    let while_it_ran = Storage::now();
    std::fs::write(folder.join("release"), "").unwrap();
    f.settled(&attempt).await;
    f.ended(&attempt).await;

    let session: String =
        sqlx::query_scalar("SELECT harness_session_id FROM planning_thread WHERE id=?")
            .bind(attempt.thread_id.as_str())
            .fetch_one(f.storage.reader())
            .await
            .unwrap();
    // The folder as the system names it: no separator after its last part.
    let folder: PathBuf = folder.components().collect();
    let name = folder.to_string_lossy();
    let name = name.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let line = json!({
        "timestamp": while_it_ran, "type": "assistant",
        "message": { "id": "m1", "content": [{ "type": "tool_use", "id": "t1" }], "usage": {
            "input_tokens": 2, "output_tokens": 40,
            "cache_read_input_tokens": 3, "cache_creation_input_tokens": 5
        } }
    });
    let records = f._tmp.path().join("claude/projects").join(name);
    put_in(&records, &format!("{session}.jsonl"), &line.to_string());

    let usage = f.core.runs().plan_usage(&f.workflow, 1).await.unwrap();
    let task = usage.tasks.iter().find(|task| task.task == 3).unwrap();
    let spent = &task.attempts[0].spent;
    assert_eq!(spent.tokens.unwrap().output, 40);
    assert_eq!(spent.tool_calls, Some(1));
    f.finish().await;
}

/// What reads or runs the project's folder would tell it of files that are not its own.
#[tokio::test]
async fn a_tool_of_the_projects_folder_answers_only_who_works_there() {
    let f = unasked(true).await;
    f.hold();
    let apart = f.start_apart("s1", 3).await.unwrap();
    let grant = f.executor(&apart).await;
    let refused = f.core.runs().in_project_folder(&grant).await;
    assert!(matches!(refused, Err(RunsError::OwnFolder)), "{refused:?}");
    std::fs::write(f.folder(&apart).await.join("release"), "").unwrap();
    f.settled(&apart).await;
    saved_work::freed(&f, &apart.id).await;

    let direct = f.start("s2", 5).await.unwrap();
    let grant = f.executor(&direct).await;
    f.core.runs().in_project_folder(&grant).await.unwrap();
    f.release();
    f.settled(&direct).await;
    f.finish().await;
}

/// The Planner hears what an ended attempt left, committed there or not, and nothing of the
/// person's own folder.
#[tokio::test]
async fn an_ended_attempt_names_the_files_kept_on_its_branch() {
    let f = unasked(true).await;
    let planner = checks::prepare_planner(&f).await;
    f.put("README.md", "the person's, not committed\n");
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    let folder = f.folder(&attempt).await;
    commit_in(&folder, "backend/app/a.php", "committed\n");
    put_in(&folder, "backend/app/b.php", "half\n");
    f.core.runs().stop(&attempt.id).await.unwrap();

    let card = stops::notice(&f, &planner).await.notice.unwrap().card;
    assert_eq!(card["attempt_id"], attempt.id.as_str());
    assert_eq!(card["outcome"], "stopped");
    let kept = json!(["backend/app/a.php", "backend/app/b.php"]);
    assert_eq!(card["kept_files"], kept, "{card}");
    assert!(card["left_files"].is_null(), "{card}");
    f.finish().await;
}

#[tokio::test]
async fn a_stopped_agents_files_stay_on_its_branch_for_the_next_start() {
    let f = unasked(true).await;
    f.hold();
    let first = f.start_apart("s1", 3).await.unwrap();
    let folder = f.folder(&first).await;
    put_in(&folder, "backend/app/a.php", "half\n");
    let stopped = f.core.runs().stop(&first.id).await.unwrap();
    assert_eq!(stopped.state, AttemptState::Stopped);
    assert!(
        stopped.saved.is_none(),
        "nothing was lifted out of a folder"
    );
    saved_work::freed(&f, &first.id).await;

    let changes = f.core.workspaces().changes(&f.work(&first).await.id).await;
    let changes = changes.unwrap();
    assert!(changes.uncommitted.is_empty(), "{changes:?}");
    let [kept] = &changes.commits[..] else {
        panic!("{changes:?}")
    };
    assert!(matches!(kept.writer, Wrote::Agent { .. }), "{kept:?}");

    // The person wrote there meanwhile: that is theirs, and it stays too.
    put_in(&folder, "backend/app/b.php", "by hand\n");
    let second = f.start_apart("s2", 3).await.unwrap();
    assert_eq!(f.folder(&second).await, folder);
    assert_eq!(text_in(&folder, "backend/app/a.php"), "half\n");
    let changes = f.core.workspaces().changes(&f.work(&second).await.id).await;
    let writers: Vec<_> = (changes.unwrap().commits.into_iter())
        .map(|one| one.writer)
        .collect();
    assert_eq!(writers.last(), Some(&Wrote::Person));
    std::fs::write(folder.join("release"), "").unwrap();
    f.settled(&second).await;
    f.finish().await;
}

#[tokio::test]
async fn a_commit_is_judged_on_the_branch_of_its_own_work() {
    let f = unasked(true).await;
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    let (folder, grant) = (f.folder(&attempt).await, f.executor(&attempt).await);

    f.put("backend/app/a.php", "in the person's folder\n");
    let elsewhere = f.commit(&["backend/app/a.php"], "elsewhere");
    let refused = f.report(&grant, &elsewhere).await;
    assert!(
        matches!(refused, Err(RunsError::NotOnBranch { .. })),
        "{refused:?}"
    );

    // One commit that leaves the task's writes is named, though a later one is reported.
    let outside = commit_in(&folder, "README.md", "changed\n");
    let inside = commit_in(&folder, "backend/app/b.php", "built\n");
    let refused = f.report(&grant, &inside).await;
    let Err(RunsError::CommitOutsideWrites { commit, paths }) = &refused else {
        panic!("{refused:?}")
    };
    assert_eq!((commit, &paths[..]), (&outside, &["README.md".into()][..]));

    let back = commit_in(&folder, "README.md", "demo\n");
    let refused = f.report(&grant, &inside).await;
    assert!(
        matches!(&refused, Err(RunsError::NotTip { tip, .. }) if tip == &back),
        "{refused:?}"
    );

    // Nobody else writes here, so a file left outside the writes is this agent's.
    put_in(&folder, "notes.txt", "scratch\n");
    let refused = f.report(&grant, &back).await;
    assert!(
        matches!(&refused, Err(RunsError::LeftOutside { paths }) if paths == &["notes.txt"]),
        "{refused:?}"
    );
    std::fs::remove_file(folder.join("notes.txt")).unwrap();
    let accepted = f.report(&grant, &back).await.unwrap();
    assert_eq!(accepted.state, AttemptState::Committed);
    std::fs::write(folder.join("release"), "").unwrap();
    f.ended(&accepted).await;
    f.finish().await;
}

/// The check passes only where the work is, and another task's running agent keeps no work with
/// a folder of its own waiting.
#[tokio::test]
async fn the_checks_run_where_the_work_is_while_another_agent_works() {
    let f = unasked(false).await;
    let there = checks::cmd(&["git", "cat-file", "-e", "HEAD:backend/app/a.php"]);
    checks::approve_with_checks(&f, vec![there], 30).await;
    f.hold();
    let other = f.start_apart("other", 5).await.unwrap();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    let folder = f.folder(&attempt).await;
    let sha = commit_in(&folder, "backend/app/a.php", "built\n");
    let grant = f.executor(&attempt).await;
    let claimed = serde_json::json!([{"id": "c1", "outcome": "passed"}]);
    let claimed = serde_json::from_value(claimed).unwrap();
    let runs = f.core.runs();
    let report = runs.report(&grant, &sha, "Built.".into(), claimed, Some(vec![]));
    report.await.unwrap();
    std::fs::write(folder.join("release"), "").unwrap();

    until("its checks pass", async || {
        let checks = runs.attempt_checks(&attempt.id).await.unwrap();
        checks.confirmation.state == ConfirmationState::Passed
    })
    .await;
    assert_eq!(f.state_of(&other).await.state, AttemptState::Running);
    assert_eq!(f.status(), "");
    std::fs::write(f.folder(&other).await.join("release"), "").unwrap();
    f.settled(&other).await;
    f.finish().await;
}

/// What the person wrote in a work's folder while no agent had it is recorded as theirs and
/// holds no result back. What appeared while one worked has no recorded writer, so it is refused
/// by its name. Neither is ever changed or removed, also while a check is tried without the work.
#[tokio::test]
async fn a_persons_file_in_a_works_folder_stands_whoever_it_is_taken_for() {
    const MINE: &str = "by hand\r\nand no line after";
    let test = "backend/app/a.test.js";
    let f = unasked(false).await;
    checks::approve_with_checks(&f, vec![checks::cmd(&["node", "--test", test])], 60).await;
    f.hold();
    let runs = f.core.runs();
    let builds = |folder: &Path, says: &str| {
        let real = "require('node:test')('says', () => {\n  \
            require('node:assert').equal(typeof require('./a.js').says(), 'string');\n});\n";
        put_in(folder, test, real);
        git(folder, &["add", "--", test]);
        let module = format!("exports.says = () => '{says}';\n");
        commit_in(folder, "backend/app/a.js", &module)
    };
    let claimed = serde_json::from_value(json!([{"id": "c1", "outcome": "passed"}])).unwrap();

    let other = f.start_apart("o1", 5).await.unwrap();
    let there = f.folder(&other).await;
    put_in(&there, "during.txt", MINE);
    let sha = commit_in(&there, "web/a.js", "one\n");
    let refused = f.report(&f.executor(&other).await, &sha).await;
    assert!(
        matches!(&refused, Err(RunsError::LeftOutside { paths }) if paths == &["during.txt"]),
        "{refused:?}"
    );
    assert_eq!(text_in(&there, "during.txt"), MINE);
    runs.stop(&other.id).await.unwrap();
    saved_work::freed(&f, &other.id).await;
    let again = f.start_apart("o2", 5).await.unwrap();
    assert_eq!(f.folder(&again).await, there);
    let sha = commit_in(&there, "web/a.js", "two\n");
    let refused = f.report(&f.executor(&again).await, &sha).await;
    assert!(
        matches!(&refused, Err(RunsError::CommitOutsideWrites { paths, .. })
            if paths == &["during.txt"]),
        "{refused:?}"
    );
    assert_eq!(text_in(&there, "during.txt"), MINE);
    runs.stop(&again.id).await.unwrap();

    let first = f.start_apart("s1", 3).await.unwrap();
    let folder = f.folder(&first).await;
    runs.stop(&first.id).await.unwrap();
    saved_work::freed(&f, &first.id).await;
    put_in(&folder, "between.txt", MINE);
    let second = f.start_apart("s2", 3).await.unwrap();
    assert_eq!(f.folder(&second).await, folder);
    let sha = builds(&folder, "two");
    let grant = f.executor(&second).await;
    let report = runs.report(&grant, &sha, "Built.".into(), claimed, Some(vec![]));
    report.await.unwrap();
    std::fs::write(folder.join("release"), "").unwrap();
    // The agent's turn is over and what it left was looked for, so this can only wait beside it.
    until("its checks began", async || {
        let checks = runs.attempt_checks(&second.id).await.unwrap();
        checks.confirmation.state != ConfirmationState::Waiting
    })
    .await;
    put_in(&folder, "after.txt", MINE);

    until("its check ran, with and without the work", async || {
        let checks = runs.attempt_checks(&second.id).await.unwrap().checks;
        checks.first().is_some_and(|check| check.witness.is_some())
    })
    .await;
    let checks = runs.attempt_checks(&second.id).await.unwrap().checks;
    let witness = checks[0].witness.as_ref().unwrap();
    assert_eq!(witness.said, WitnessSaid::FailsWithout, "{witness:?}");
    for name in ["between.txt", "after.txt"] {
        assert_eq!(text_in(&folder, name), MINE);
    }
    assert_eq!(
        text_in(&folder, "backend/app/a.js"),
        "exports.says = () => 'two';\n"
    );
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), sha);
    let status = git(&folder, &["status", "--porcelain", "-uall"]);
    assert_eq!(status, "?? after.txt\n");
    f.finish().await;
}

/// Each part was built in a folder of its own, so only their results together can pass.
#[tokio::test]
async fn a_divided_tasks_own_checks_run_on_what_its_parts_left_together() {
    let files = ["backend/app/a.php", "backend/app/b.php"];
    let f = split::divisible(&["git", "ls-files", "--error-unmatch", files[0], files[1]]).await;
    f.ignore_scripts();
    split::divide_apart(&f).await;
    f.hold();
    for (place, path) in [(1, files[0]), (2, files[1])] {
        let part = shadows_core::TaskLabel::part(3, place).unwrap();
        let start = format!("s{place}");
        let attempt = f.start_apart(&start, part).await.unwrap();
        let built = f.builds(&attempt, path, "built\n").await;
        until("its checks ended", async || {
            let checks = f.core.runs().attempt_checks(&built.id).await.unwrap();
            let state = checks.confirmation.state;
            !matches!(
                state,
                ConfirmationState::Waiting | ConfirmationState::Running
            )
        })
        .await;
        f.done(&format!("d{place}"), part, true).await;
    }
    let run = split::closed(&f).await;
    assert!(run.done, "{:?}", run.closing);
    assert_eq!(f.status(), "", "nothing reached the person's folder");
    f.finish().await;
}

/// The person divided it after an agent had begun it, and both left work in its folder.
#[tokio::test]
async fn closing_a_divided_task_keeps_the_folder_work_was_left_in() {
    let files = ["backend/app/a.php", "backend/app/b.php"];
    let f = split::divisible(&["git", "ls-files", "--error-unmatch", files[0], files[1]]).await;
    f.ignore_scripts();
    // The fixture lets it write in the project's own folder.
    let task = WorkOwner::Task {
        workflow_id: SOURCE.into(),
        version: 1,
        task: 3,
    };
    f.core.workspaces().work_ended(&task).await.unwrap();
    f.hold();
    let first = f.start_apart("s0", 3).await.unwrap();
    let folder = f.folder(&first).await;
    put_in(&folder, files[0], "half\n");
    f.core.runs().stop(&first.id).await.unwrap();
    saved_work::freed(&f, &first.id).await;
    // By hand, and one of them Git ignores, so nothing else keeps it.
    put_in(&folder, files[1], "by hand\n");
    put_in(&folder, "stay", "a file of the person's\n");

    split::divide_apart(&f).await;
    for (place, path) in [(1, files[0]), (2, files[1])] {
        let part = shadows_core::TaskLabel::part(3, place).unwrap();
        let attempt = f.start_apart(&format!("s{place}"), part).await.unwrap();
        f.builds(&attempt, path, "built\n").await;
        f.done(&format!("d{place}"), part, true).await;
    }
    let run = split::closed(&f).await;
    assert!(run.done, "{:?}", run.closing);

    assert_ne!(f.work(&first).await.state, WorkspaceState::Deleted);
    assert_eq!(text_in(&folder, files[0]), "half\n");
    assert_eq!(text_in(&folder, files[1]), "by hand\n");
    assert_eq!(text_in(&folder, "stay"), "a file of the person's\n");
    f.finish().await;
}

/// The permission names one file, which is less than its task may write.
#[tokio::test]
async fn a_commit_outside_the_permission_is_told_when_a_later_one_is_reported() {
    let f = unasked(true).await;
    let request = DirectRequest {
        project_id: f.project.clone(),
        owner: WorkOwner::Task {
            workflow_id: SOURCE.into(),
            version: 1,
            task: 3,
        },
        agent: "claude-code".into(),
        paths: vec!["backend/app/a.php".into()],
        ends_at: None,
    };
    let works = f.core.workspaces();
    works.grant_direct("g1".into(), request).await.unwrap();
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    assert_eq!(attempt.mode, Mode::Direct);
    let grant = f.executor(&attempt).await;
    let beyond = commit_in(&f.root, "backend/app/b.php", "not allowed\n");
    let refused = f.report(&grant, &beyond).await;
    assert!(
        matches!(&refused, Err(RunsError::OutsidePermission { paths })
            if paths == &["backend/app/b.php"]),
        "{refused:?}"
    );
    let allowed = commit_in(&f.root, "backend/app/a.php", "allowed\n");
    f.report(&grant, &allowed).await.unwrap();
    let range = f.state_of(&attempt).await.range.unwrap();
    let named: Vec<_> = (range.commits.into_iter())
        .map(|one| (one.commit, one.outside))
        .collect();
    assert_eq!(named, [(beyond, vec!["backend/app/b.php".to_string()])]);
    f.release();
    f.settled(&attempt).await;
    f.finish().await;
}

#[cfg(windows)]
#[tokio::test]
async fn a_hosted_codex_commit_refuses_an_empty_or_out_of_scope_folder() {
    let home = tempfile::tempdir().unwrap();
    let codex = shadows_agent::codex::CodexProgram::new(
        shadows_core::testing::fake_codex_path(),
        home.path().to_owned(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mcp = format!("http://{}/mcp", listener.local_addr().unwrap());
    let f = fixture_on(true, None, "Web", Some(Arc::new(codex)), Some(mcp)).await;
    let router = shadows_mcp::service(f.core.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    f.ignore_scripts();
    let runs = f.core.runs();
    runs.set_first_prompt_for_tests("interrupt");
    runs.choose_executor_for_test(&f.workflow, 3, "codex", "fixture-model", None)
        .await
        .unwrap();
    let attempt = runs
        .start("isolated".into(), &f.workflow, 1, 3)
        .await
        .unwrap();
    assert_eq!(attempt.state, AttemptState::Running, "{attempt:?}");
    let folder = f.folder(&attempt).await;
    let grant = f.executor(&attempt).await;
    let before = git(&folder, &["rev-parse", "HEAD"]);
    let empty = f.report(&grant, "workspace").await;
    assert!(
        matches!(empty, Err(RunsError::EmptyCommit { .. })),
        "{empty:?}"
    );
    std::fs::write(folder.join("notes.txt"), "not in scope").unwrap();
    let refused = f.report(&grant, "workspace").await;
    assert!(
        matches!(&refused, Err(RunsError::OutsideWrites { paths }) if paths == &["notes.txt"]),
        "{refused:?}"
    );
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), before);
    assert!(!f.root.join("notes.txt").exists());
    server.abort();
    f.finish().await;
}

/// The person let one agent write in their folder, not whichever is chosen after it.
#[tokio::test]
async fn a_permission_for_one_agent_is_not_anothers() {
    let f = unasked(true).await;
    let work = (&f.workflow, 1, 3);
    shadows_core::testing::allow_direct(&f.core, &f.project, work).await;
    f.core
        .runs()
        .choose_executor_for_test(&f.workflow, 3, "codex", "fake-large", None)
        .await
        .unwrap();
    let started = f.core.runs().start("s1".into(), &f.workflow, 1, 3).await;
    let started = started.unwrap();
    assert_eq!(
        (started.harness.as_str(), started.mode),
        ("codex", Mode::Isolated)
    );
    f.finish().await;
}

#[tokio::test]
async fn a_task_stands_on_the_waiting_result_of_the_one_it_needs() {
    let f = unasked(true).await;
    f.hold();
    let library = f.start_apart("s1", 1).await.unwrap();
    let library = f.builds(&library, "lib/a.rs", "the library\n").await;
    assert_eq!(f.work(&library).await.state, WorkspaceState::Open);
    f.done("d1", 1, true).await;
    until("the result waits", async || {
        f.work(&library).await.state == WorkspaceState::Ready
    })
    .await;
    assert_eq!(f.work(&library).await.result, library.commit);

    let docs = f.start_apart("s6", 6).await.unwrap();
    let folder = f.folder(&docs).await;
    assert_eq!(text_in(&folder, "lib/a.rs"), "the library\n");
    assert!(!f.root.join("lib/a.rs").exists());
    std::fs::write(folder.join("release"), "").unwrap();
    f.settled(&docs).await;
    f.finish().await;
}

#[tokio::test]
async fn a_task_not_done_after_all_takes_its_result_back() {
    let f = unasked(true).await;
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    let attempt = f.builds(&attempt, "backend/app/a.php", "built\n").await;
    f.done("d1", 3, true).await;
    until("the result waits", async || {
        f.work(&attempt).await.state == WorkspaceState::Ready
    })
    .await;
    f.done("d2", 3, false).await;
    let work = f.work(&attempt).await;
    assert_eq!((work.state, work.result), (WorkspaceState::Open, None));
    f.finish().await;
}

#[tokio::test]
async fn the_persons_words_send_a_finished_work_back_to_its_agent() {
    let f = unasked(true).await;
    f.hold();
    let first = f.start_apart("s1", 3).await.unwrap();
    let first = f.builds(&first, "backend/app/a.php", "built\n").await;
    f.done("d1", 3, true).await;
    saved_work::freed(&f, &first.id).await;

    let runs = f.core.runs();
    let words = "Name the customer in the title.";
    let back = |command: &str, words: &str| {
        let (command, words) = (command.to_string(), words.to_string());
        runs.send_back(command, &f.workflow, 1, 3, words)
    };
    let second = back("b1", words).await.unwrap();
    assert_eq!(second.state, AttemptState::Running, "{second:?}");
    assert_eq!(second.thread_id, first.thread_id);
    assert_eq!(second.workspace_id, first.workspace_id);
    assert_eq!(second.addition.as_deref(), Some(words));
    assert!(!runs.task(&f.workflow, 1, 3).await.unwrap().done);
    let work = f.work(&second).await;
    assert_eq!((work.state, work.result), (WorkspaceState::Open, None));
    // The same press again is the same attempt.
    assert_eq!(back("b1", words).await.unwrap().id, second.id);
    let other = back("b1", "Something else.").await;
    assert!(
        matches!(other, Err(RunsError::CommandConflict)),
        "{other:?}"
    );

    // The agent heard them in the session it had.
    f.ended(&second).await;
    let entries = f.core.threads().entries(&first.thread_id).await.unwrap();
    let heard = |entry: &shadows_core::ThreadEntry| {
        entry.kind == ThreadEntryKind::UserMessage && entry.body.contains(words)
    };
    assert!(entries.iter().any(heard));
    f.finish().await;
}

/// The agent gets both versions in its own folder, and its result is taken once it settled them.
#[tokio::test]
async fn a_work_sent_back_over_a_conflict_is_settled_by_its_agent() {
    const PATH: &str = "backend/app/a.php";
    let f = unasked(true).await;
    f.hold();
    let first = f.start_apart("s1", 3).await.unwrap();
    let first = f.builds(&first, PATH, "the agent's\n").await;
    f.done("d1", 3, true).await;
    saved_work::freed(&f, &first.id).await;
    let work = f.work(&first).await;
    f.put(PATH, "the person's\n");
    f.commit(&[PATH], "mine");
    let (runs, works) = (f.core.runs(), f.core.workspaces());
    let prepare = async || {
        let one = std::slice::from_ref(&work.id);
        works.prepare(&f.project, one).await.unwrap()
    };
    let conflict = prepare().await;
    assert!(
        matches!(&conflict, Preparing::Conflict { files, .. } if files == &[PATH]),
        "{conflict:?}"
    );

    let back = |command: &str| {
        let words = "Settle it with mine.".to_string();
        runs.send_back(command.into(), &f.workflow, 1, 3, words)
    };
    let second = back("b1").await.unwrap();
    let folder = f.folder(&second).await;
    let both = text_in(&folder, PATH);
    assert!(
        both.contains("the agent's") && both.contains("the person's"),
        "{both}"
    );
    f.ended(&second).await;
    let entries = f.core.threads().entries(&first.thread_id).await.unwrap();
    let mut said = entries.iter().rev();
    let said = said.find(|entry| entry.kind == ThreadEntryKind::UserMessage);
    let said = &said.unwrap().body;
    assert!(said.contains(PATH) && said.contains("<<<<<<<"), "{said}");

    // That try settled nothing. The next one leaves the marks where they are, and is refused.
    f.settled(&second).await;
    // The attempt record settles before its asynchronous workspace cleanup.
    saved_work::freed(&f, &second.id).await;
    std::fs::remove_file(folder.join("release")).unwrap();
    let third = back("b2").await.unwrap();
    assert_eq!(text_in(&folder, PATH), both);
    let grant = f.executor(&third).await;
    let sha = commit_in(&folder, "backend/app/b.php", "more\n");
    let refused = f.report(&grant, &sha).await.unwrap_err();
    assert_eq!(refused.code(), "conflict_markers", "{refused:?}");
    assert_eq!(f.state_of(&third).await.state, AttemptState::Running);

    let third = f
        .builds(&third, PATH, "the person's and the agent's\n")
        .await;
    // The attempt answers for its own commits, not for the one that brought the two together.
    let brought = f.work(&third).await.brought_in.unwrap();
    assert!(brought.settled, "told before the task is marked done");
    let brought = brought.commit;
    let range = third.range.as_ref().unwrap();
    let named = |commit: &str| range.commits.iter().any(|one| one.commit == commit);
    assert!(named(&sha) && !named(&brought), "{range:?}");
    f.done("d2", 3, true).await;
    until("the result waits", async || {
        f.work(&third).await.state == WorkspaceState::Ready
    })
    .await;
    let Preparing::Ready { prepared } = prepare().await else {
        panic!("still in conflict");
    };
    runs.accept("yes".into(), &prepared.id).await.unwrap();
    until("the result is taken", async || {
        f.work(&third).await.state == WorkspaceState::Applied
    })
    .await;
    assert_eq!(text_in(&f.root, PATH), "the person's and the agent's\n");
    f.finish().await;
}

/// An attempt in a folder of its own, as a daemon that died left it.
async fn left_running(f: &Fixture) -> (AttemptId, Workspace) {
    let (id, _) = f.begin(3).await;
    let owner = WorkOwner::Task {
        workflow_id: SOURCE.into(),
        version: 1,
        task: 3,
    };
    let opened = f.core.workspaces().open(&f.project, &owner, &[]).await;
    let work = opened.unwrap().workspace;
    sqlx::query(
        "UPDATE run_attempts SET workspace_id=?, mode='isolated', mode_from='default' WHERE id=?",
    )
    .bind(work.id.as_str())
    .bind(id.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    (id, work)
}

#[tokio::test]
async fn a_restart_keeps_what_an_agent_left_and_sends_an_accepted_result_on() {
    let f = unasked(true).await;
    let (id, work) = left_running(&f).await;
    let folder = PathBuf::from(&work.folder);
    put_in(&folder, "backend/app/a.php", "half\n");
    f.core.runs().recover().await.unwrap();
    saved_work::freed(&f, &id).await;
    let changes = f.core.workspaces().changes(&work.id).await.unwrap();
    assert!(changes.uncommitted.is_empty(), "{changes:?}");
    assert_eq!(changes.commits.len(), 1);
    assert_eq!(f.status(), "");

    // Done and free, and the daemon stopped before the result was sent on.
    let sha = git(&folder, &["rev-parse", "HEAD"]);
    sqlx::query("UPDATE run_attempts SET state='committed', commit_sha=? WHERE id=?")
        .bind(sha.trim())
        .bind(id.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO run_task_marks
           (workflow_id, version, task, done, done_at, command_id, fingerprint)
         VALUES (?, 1, 3, 1, '2026-10-05T00:00:00Z', 'mark', 'f')",
    )
    .bind(SOURCE)
    .execute(f.storage.reader())
    .await
    .unwrap();
    f.core.runs().recover().await.unwrap();
    until("the result waits", async || {
        let work = f.core.workspaces().get(&work.id).await.unwrap();
        work.state == WorkspaceState::Ready && work.result.as_deref() == Some(sha.trim())
    })
    .await;
    f.finish().await;
}

#[tokio::test]
async fn a_folder_that_cannot_be_made_refuses_the_start() {
    let f = unasked(true).await;
    std::fs::remove_dir_all(f.root.join(".git")).unwrap();
    git(&f.root, &["init", "-q"]);
    let refused = f.start_apart("s1", 3).await;
    assert!(
        matches!(
            refused,
            Err(RunsError::Workspace(WorkspacesError::NoCommit))
        ),
        "{refused:?}"
    );
    let attempts = f.core.runs().attempts(&f.workflow, 1, 3).await.unwrap();
    assert!(attempts.is_empty(), "nothing ran in the person's folder");
    f.finish().await;
}

/// A report can arrive after a violation is recorded but before the stop has finished.
#[tokio::test]
async fn a_clean_commit_cannot_hide_a_write_already_seen_outside_the_permission() {
    let f = unasked(true).await;
    let work = (&f.workflow, 1, 3);
    shadows_core::testing::allow_direct(&f.core, &f.project, work).await;
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    assert_eq!(attempt.mode, Mode::Direct);
    let grant = f.executor(&attempt).await;
    let allowed = commit_in(&f.root, "backend/app/a.php", "allowed\n");
    let paths = vec!["outside.md".to_string()];
    sqlx::query("UPDATE run_attempts SET wrote_outside_json=? WHERE id=?")
        .bind(serde_json::to_string(&paths).unwrap())
        .bind(attempt.id.as_str())
        .execute(f.storage.reader())
        .await
        .unwrap();
    let refused = f.report(&grant, &allowed).await;
    assert!(
        matches!(refused, Err(RunsError::OutsidePermission { paths: named }) if named == paths)
    );
    f.finish().await;
}

/// The person named where it may write, so an edit beside that is not left to the end of its work.
#[tokio::test]
async fn an_agent_that_writes_beside_its_permission_is_stopped_and_the_file_named() {
    let f = unasked(true).await;
    let request = DirectRequest {
        project_id: f.project.clone(),
        owner: WorkOwner::Task {
            workflow_id: SOURCE.into(),
            version: 1,
            task: 3,
        },
        agent: "claude-code".into(),
        paths: vec!["backend/**".into()],
        ends_at: None,
    };
    let works = f.core.workspaces();
    works.grant_direct("g1".into(), request).await.unwrap();
    // It writes the file and works on.
    std::fs::write(f.root.join("stay"), "").unwrap();
    let runs = f.core.runs();
    runs.set_first_prompt_for_tests("edits README.md");
    let attempt = f.start_apart("s1", 3).await.unwrap();
    assert_eq!(attempt.mode, Mode::Direct);
    until("its agent stopped", async || {
        f.state_of(&attempt).await.state != AttemptState::Running
    })
    .await;
    let stopped = f.state_of(&attempt).await;
    assert_eq!(stopped.state, AttemptState::Stopped, "{stopped:?}");
    assert!(stopped.reason.is_some(), "Shadows says why it stopped it");
    let named = f.root.join("README.md");
    let named = named.to_string_lossy().replace('\\', "/");
    assert_eq!(stopped.wrote_outside, [named]);
    // What stands there may be the person's by now.
    assert_eq!(text_in(&f.root, "README.md"), "the agent's\n");
    f.finish().await;
}

#[tokio::test]
async fn a_permission_that_ends_stops_its_agent() {
    let f = unasked(true).await;
    let request = |ends_at| DirectRequest {
        project_id: f.project.clone(),
        owner: WorkOwner::Task {
            workflow_id: SOURCE.into(),
            version: 1,
            task: 3,
        },
        agent: "claude-code".into(),
        paths: vec!["backend/**".into()],
        ends_at,
    };
    let works = f.core.workspaces();
    works
        .grant_direct("g1".into(), request(None))
        .await
        .unwrap();
    let (planner, _) = stops::planner_answers(&f, "judge").await;
    f.hold();
    let attempt = f.start_apart("s1", 3).await.unwrap();
    assert_eq!(attempt.mode, Mode::Direct);
    assert!(attempt.workspace_id.is_none());
    // The person gives it an end while it works.
    let soon = time::OffsetDateTime::now_utc() + Duration::from_secs(1);
    let ending = request(Some(Storage::format_time(soon)));
    works.grant_direct("g2".into(), ending).await.unwrap();
    until("its agent stopped", async || {
        f.state_of(&attempt).await.state != AttemptState::Running
    })
    .await;
    let stopped = f.state_of(&attempt).await;
    assert_eq!(stopped.state, AttemptState::Stopped);
    let why = stopped.reason.expect("Shadows says why it stopped it");
    // Nobody pressed Stop, so the idle Planner hears it at once.
    until("the Planner was told", async || {
        let entries = f.core.threads().entries(&planner).await.unwrap();
        entries.iter().any(|entry| entry.body.contains(&why))
    })
    .await;
    f.finish().await;
}
