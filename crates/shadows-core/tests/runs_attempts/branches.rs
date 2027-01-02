//! A plan's branch in a real git repository: where its work goes, what the person's folder
//! keeps, and how it is merged. The test plays the executors: it commits with git in the folder
//! Shadows chose and reports with the grant of their thread.
use super::*;
use core_runs::{Branch, BranchAct, BranchState, PlanBranch, PlanChoices, ProjectBranching};
use shadows_core::testing::TaskScope;

/// The fixture with a branch for each plan, and one of their own for `own`: each such task
/// stands for a plan of one task.
async fn with_own_tasks(own: &[u32]) -> Fixture {
    with_branches(fixture().await, own).await
}

async fn with_branches(f: Fixture, own: &[u32]) -> Fixture {
    // What the fake executor waits for is no work of anybody's.
    std::fs::write(f.root.join(".git/info/exclude"), "release\n").unwrap();
    f.git(&["branch", "-M", "main"]);
    let settings = ProjectBranching {
        plan_branches: true,
        merge: core_runs::MergeHow::Merge,
        pull_requests: true,
        auto_merge: false,
    };
    let runs = f.core.runs();
    runs.set_project_branching(&f.project, settings)
        .await
        .unwrap();
    let choices = PlanChoices {
        own_tasks: own.to_vec(),
        ..PlanChoices::default()
    };
    runs.set_plan_branching(&f.workflow, choices).await.unwrap();
    f.hold();
    f
}

fn of(plan: &PlanBranch, task: u32) -> &Branch {
    let own = plan.task_branches.iter().find(|b| b.task == Some(task));
    own.unwrap_or(&plan.branch)
}

impl Fixture {
    async fn branch(&self, task: u32) -> Branch {
        let read = self.core.runs().plan_branch(&self.workflow).await.unwrap();
        of(&read, task).clone()
    }

    async fn branch_in(&self, task: u32, state: BranchState) -> Branch {
        for _ in 0..400 {
            let now = self.branch(task).await;
            if now.state == state {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "T{task} never came to {state:?}: {:?}",
            self.branch(task).await
        );
    }

    async fn act(&self, task: u32, act: BranchAct) -> Result<PlanBranch, RunsError> {
        let command = format!("act-{task}-{act:?}");
        let runs = self.core.runs();
        runs.act_on_branch(command, &self.workflow, Some(task), act)
            .await
    }

    /// Reports `commit` as the executor of `attempt`, whose turn then ends.
    async fn reports(&self, attempt: &Attempt, folder: &Path, commit: &str) {
        let (project, thread) = (self.project.clone(), attempt.thread_id.clone());
        let scope = TaskScope {
            workflow: self.workflow.as_str().to_string(),
            version: 1,
            task: attempt.task,
        };
        let grant = self
            .storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    let issued = shadows_core::Grants::issue_executor_grant_in(
                        conn, &project, &thread, scope,
                    );
                    Ok(issued.await?.0)
                })
            })
            .await
            .unwrap();
        let runs = self.core.runs();
        let checks = runs
            .brief(&attempt.id)
            .await
            .unwrap()
            .context
            .task
            .contract
            .into_iter()
            .flat_map(|c| c.checks)
            .map(|c| core_runs::ReportedCheck {
                id: c.id,
                outcome: core_runs::ReportedOutcome::Passed,
                note: String::new(),
            })
            .collect();
        runs.report(&grant, commit, "Built.".into(), checks)
            .await
            .unwrap();
        std::fs::write(folder.join("release"), "").unwrap();
    }

    /// One task from its start to its done mark, `path` holding `text` in its commit.
    async fn builds(&self, task: u32, path: &str, text: &str) {
        let attempt = self.start(&format!("start-{task}"), task).await.unwrap();
        self.commits(&attempt, path, text).await;
        let done =
            self.core
                .runs()
                .mark_done(format!("done-{task}"), &self.workflow, 1, task, true, None);
        done.await.unwrap();
    }

    async fn commits(&self, attempt: &Attempt, path: &str, text: &str) {
        let folder = PathBuf::from(self.branch(attempt.task).await.folder.unwrap());
        let at = folder.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, text).unwrap();
        git(&folder, &["add", "--", path]);
        git(
            &folder,
            &["commit", "-q", "-m", &format!("T{}", attempt.task)],
        );
        let sha = git(&folder, &["rev-parse", "HEAD"]);
        self.reports(attempt, &folder, sha.trim()).await;
        // The fake waits for this file, so it goes once the turn has ended.
        for _ in 0..400 {
            let turns = self.core.turns().operations(&attempt.thread_id).await;
            if turns.unwrap().iter().all(|turn| turn.finished_at.is_some()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let _ = std::fs::remove_file(folder.join("release"));
    }
}

#[tokio::test]
async fn uncommitted_work_sends_the_plan_to_a_folder_of_its_own_and_stays() {
    let f = with_own_tasks(&[3]).await;
    // On GitHub, but `gh` is not signed in: everything stays on this machine.
    f.git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/acme/shop.git",
    ]);
    f.core.runs().set_gh_for_tests("false".into());
    std::fs::write(f.root.join("README.md"), "my draft\n").unwrap();
    std::fs::write(f.root.join("notes.txt"), "mine\n").unwrap();
    let planned = f.branch(3).await;
    assert_eq!(planned.state, BranchState::Planned);
    assert!(planned.separate_folder, "{planned:?}");

    f.builds(3, "backend/app/a.php", "one\n").await;
    let review = f.branch_in(3, BranchState::Review).await;
    let folder = PathBuf::from(review.folder.clone().unwrap());
    assert_eq!((review.added, review.commit_count), (1, 1), "{review:?}");
    assert_eq!(f.git(&["branch", "--show-current"]).trim(), "main");
    assert!(!f.root.join("backend").exists());
    std::fs::write(
        f.root.join(".git/info/exclude"),
        "release\ntarget/\nnode_modules/\ndist/\n",
    )
    .unwrap();
    for dir in ["target/debug", "web/node_modules/example", "frontend/dist"] {
        std::fs::create_dir_all(folder.join(dir)).unwrap();
        std::fs::write(folder.join(dir).join("cache"), "generated").unwrap();
    }

    f.act(3, BranchAct::Merge).await.unwrap();
    let merged = f.branch_in(3, BranchState::Merged).await;
    assert_eq!(merged.commit_count, 1, "its commits stay readable");
    let merged_file = std::fs::read_to_string(f.root.join("backend/app/a.php")).unwrap();
    assert_eq!(merged_file, "one\n");
    // The person's own changes are exactly as they were, and nothing of the plan is left over.
    let left = f.git(&["status", "--porcelain"]);
    assert_eq!(left, " M README.md\n?? notes.txt\n");
    let draft = std::fs::read_to_string(f.root.join("README.md")).unwrap();
    assert_eq!(draft, "my draft\n");
    assert!(!folder.exists());
    assert_eq!(f.git(&["branch", "--list", "shadows/*"]), "");
    f.finish().await;
}

#[tokio::test]
async fn a_folder_somebody_removed_is_forgotten_when_its_branch_is_closed() {
    let f = with_own_tasks(&[3]).await;
    std::fs::write(f.root.join("README.md"), "my draft\n").unwrap();
    f.builds(3, "backend/app/a.php", "one\n").await;
    let review = f.branch_in(3, BranchState::Review).await;
    let folder = review.folder.unwrap().replace('\\', "/");
    // Git writes every path with `/`.
    let known = || {
        f.git(&["worktree", "list", "--porcelain"])
            .contains(&folder)
    };
    assert!(known(), "{folder}");
    std::fs::remove_dir_all(&folder).unwrap();

    f.act(3, BranchAct::Close).await.unwrap();
    let closed = f.branch_in(3, BranchState::Closed).await;
    assert_eq!(closed.kept_folder, None);
    assert!(!known(), "{folder}");
    assert_ne!(f.git(&["branch", "--list", "shadows/*"]), "");
    f.finish().await;
}

#[tokio::test]
async fn two_plans_work_at_once_and_their_conflict_goes_to_an_executor() {
    let f = with_own_tasks(&[3, 4]).await;
    let first = f.start("start-3", 3).await.unwrap();
    // T4 writes inside T3's folder: on one branch it would have to wait.
    let second = f.start("start-4", 4).await.unwrap();
    let (one, two) = (f.branch(3).await, f.branch(4).await);
    assert!(!one.separate_folder && two.separate_folder);
    let shared = "backend/app/Models/user.txt";
    f.commits(&first, shared, "three\n").await;
    f.commits(&second, shared, "four\n").await;
    for task in [3, 4] {
        let command = format!("done-{task}");
        let runs = f.core.runs();
        runs.mark_done(command, &f.workflow, 1, task, true, None)
            .await
            .unwrap();
    }
    f.branch_in(3, BranchState::Review).await;
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    assert_eq!(f.git(&["branch", "--show-current"]).trim(), "main");

    f.branch_in(4, BranchState::Review).await;
    f.act(4, BranchAct::Merge).await.unwrap();
    let mut mending = None;
    for _ in 0..400 {
        let attempts = f.core.runs().attempts(&f.workflow, 1, 4).await.unwrap();
        mending = (attempts.into_iter())
            .find(|a| a.number == 2 && a.state == AttemptState::Running)
            .filter(|a| a.operation_id.is_some());
        if mending.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let mending = mending.expect("an executor for the conflict");
    let folder = PathBuf::from(two.folder.unwrap());
    let open = std::fs::read_to_string(folder.join(shared)).unwrap();
    assert!(open.contains("<<<<<<<"), "{open}");
    std::fs::write(folder.join(shared), "three\nfour\n").unwrap();
    git(&folder, &["add", "--", shared]);
    git(&folder, &["commit", "-q", "--no-edit"]);
    let sha = git(&folder, &["rev-parse", "HEAD"]);
    f.reports(&mending, &folder, sha.trim()).await;

    f.branch_in(4, BranchState::Merged).await;
    let both = std::fs::read_to_string(f.root.join(shared)).unwrap();
    assert_eq!(both, "three\nfour\n");
    f.finish().await;
}

#[tokio::test]
async fn a_task_waits_until_the_branch_it_needs_is_merged() {
    let f = with_own_tasks(&[1]).await;
    f.builds(1, "lib/a.txt", "one\n").await;
    let waits = f.start("start-6", 6).await;
    assert!(
        matches!(&waits, Err(error) if error.code() == "waits_for_merge"),
        "{waits:?}"
    );
    f.branch_in(1, BranchState::Review).await;
    f.act(1, BranchAct::Merge).await.unwrap();
    f.branch_in(1, BranchState::Merged).await;
    let started = f.start("start-6b", 6).await.unwrap();
    assert_eq!(started.state, AttemptState::Running);
    f.finish().await;
}

/// Puts the project "on GitHub": a bare repository of its own as the remote, and a `gh` that
/// answers from the folder this gives.
#[cfg(unix)]
fn on_github(f: &Fixture) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let hub = f.root.with_file_name("hub");
    std::fs::create_dir(&hub).unwrap();
    git(&hub, &["init", "-q", "--bare", "remote.git"]);
    let url = "https://github.com/acme/shop.git";
    f.git(&["remote", "add", "origin", url]);
    let bare = hub.join("remote.git").to_string_lossy().into_owned();
    f.git(&["config", &format!("url.{bare}.insteadOf"), url]);
    f.git(&["push", "-q", "origin", "main"]);
    let gh = hub.join("gh");
    std::fs::write(&gh, include_str!("../fixtures/fake-gh.sh")).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    f.core.runs().set_gh_for_tests(gh);
    hub
}

#[cfg(unix)]
#[tokio::test]
async fn a_failed_check_is_mended_and_the_pull_request_is_merged_by_the_person() {
    let f = with_own_tasks(&[3]).await;
    let hub = on_github(&f);
    let failed = r#"[{"__typename":"CheckRun","name":"build","workflowName":"CI",
        "status":"COMPLETED","conclusion":"FAILURE",
        "detailsUrl":"https://github.com/acme/shop/actions/runs/11/job/22"}]"#;
    std::fs::write(hub.join("checks"), failed).unwrap();
    std::fs::write(hub.join("log"), "build\tTest\texpected 2, got 3\n").unwrap();

    f.builds(3, "backend/app/sum.txt", "3\n").await;
    // The pull request opens by itself; the next read finds its check failed.
    let review = f.branch_in(3, BranchState::Review).await;
    for _ in 0..400 {
        if f.branch(3).await.pull_request.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let body = std::fs::read_to_string(hub.join("body")).unwrap();
    assert!(body.contains("T3 Task 3"), "{body}");
    f.core.runs().read_pull_requests_for_test().await;
    let attempts = f.core.runs().attempts(&f.workflow, 1, 3).await.unwrap();
    let mending = attempts.iter().find(|a| a.number == 2).unwrap().clone();
    let told = mending.addition.clone().unwrap();
    assert!(told.contains("wait-for-release"), "{told}");
    let cannot = f.act(3, BranchAct::Merge).await;
    assert!(matches!(cannot, Err(RunsError::BranchRefused(_))));

    f.commits(&mending, "backend/app/sum.txt", "2\n").await;
    let head = f.git(&["rev-parse", &review.branch.unwrap()]);
    let passed = failed.replace("FAILURE", "SUCCESS");
    std::fs::write(hub.join(format!("checks.{}", head.trim())), passed).unwrap();
    for _ in 0..400 {
        f.core.runs().read_pull_requests_for_test().await;
        if f.branch(3).await.can.merge.allowed {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    // The person's folder is back on main, which holds what GitHub merged.
    assert_eq!(f.git(&["branch", "--show-current"]).trim(), "main");
    let merged = std::fs::read_to_string(f.root.join("backend/app/sum.txt")).unwrap();
    assert_eq!(merged, "2\n");
    let calls = std::fs::read_to_string(hub.join("calls")).unwrap();
    assert!(!calls.contains("--force") && !calls.contains("auth token"));
    f.finish().await;
}

#[tokio::test]
async fn a_commit_that_lands_while_a_merge_waits_is_kept() {
    let f = with_own_tasks(&[3]).await;
    f.builds(3, "backend/app/Models/user.txt", "three\n").await;
    f.branch_in(3, BranchState::Review).await;
    // Another plan's checks run, so the merge has to wait for them.
    let checking = f.core.runs().checking_for_test(&f.project).await;
    let held = checking.lock().await;
    f.act(3, BranchAct::Merge).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    // The person commits to main meanwhile, from a folder of their own.
    let own = tempfile::tempdir().unwrap();
    let at = own.path().join("main");
    f.git(&["worktree", "add", "-q", at.to_str().unwrap(), "main"]);
    std::fs::write(at.join("person.txt"), "mine\n").unwrap();
    git(&at, &["add", "."]);
    git(&at, &["commit", "-q", "-m", "mine"]);
    f.git(&["worktree", "remove", "--force", at.to_str().unwrap()]);
    drop(held);
    f.branch_in(3, BranchState::Merged).await;
    let files = f.git(&["ls-tree", "-r", "--name-only", "main"]);
    for file in ["person.txt", "backend/app/Models/user.txt"] {
        assert!(files.contains(file), "{files}");
    }
    f.finish().await;
}

#[tokio::test]
async fn a_stopped_task_and_a_finished_branch_wait_for_the_person() {
    use shadows_core::WaitingWork::{Merge, Task};
    let f = with_own_tasks(&[3, 4]).await;
    let stopped = f.start("start-4", 4).await.unwrap();
    f.core.runs().stop(&stopped.id).await.unwrap();
    f.builds(3, "backend/app/Models/user.txt", "three\n").await;
    f.branch_in(3, BranchState::Review).await;
    let waiting = || async {
        f.core
            .project_state()
            .waiting(&f.project)
            .await
            .unwrap()
            .work
    };
    let work = waiting().await;
    assert!(
        work.iter().any(|w| matches!(w, Task { task: 4, .. })),
        "{work:?}"
    );
    assert!(
        work.iter()
            .any(|w| matches!(w, Merge { task: Some(3), .. })),
        "{work:?}"
    );
    let next = super::carried_marks::second_version(&f).await;
    let work = waiting().await;
    assert!(
        work.iter()
            .any(|w| matches!(w, Merge { workflow_id, .. } if *workflow_id == next)),
        "the branch opens the version its work belongs to now: {work:?}"
    );
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    let work = waiting().await;
    assert!(!work.iter().any(|w| matches!(w, Merge { .. })), "{work:?}");
    f.finish().await;
}

#[tokio::test]
async fn hidden_untracked_files_force_isolation_and_ignored_evidence_survives_merge() {
    let f = with_own_tasks(&[3]).await;
    f.git(&["config", "status.showUntrackedFiles", "no"]);
    std::fs::write(f.root.join("notes.txt"), "mine\n").unwrap();
    assert!(f.branch(3).await.separate_folder);
    f.git(&["config", "status.showUntrackedFiles", "normal"]);
    f.builds(3, "backend/app/a.php", "one\n").await;
    let review = f.branch_in(3, BranchState::Review).await;
    let folder = PathBuf::from(review.folder.unwrap());
    std::fs::write(f.root.join(".git/info/exclude"), "release\n.env\ntarget/\n").unwrap();
    std::fs::create_dir_all(folder.join("target")).unwrap();
    std::fs::write(folder.join("target/cache"), "rebuilt").unwrap();
    let proof = folder.join(".env");
    std::fs::write(&proof, "evidence").unwrap();
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    assert_eq!(std::fs::read_to_string(proof).unwrap(), "evidence");
    f.finish().await;
}

#[tokio::test]
async fn green_ci_waits_for_deferred_checks_on_this_tasks_branch() {
    use serde_json::json;
    let f = fixture_with(false, None).await;
    let update = |n, scope, contract| {
        let PlanOp::TaskAdd { mut task } = task(n, scope) else {
            unreachable!()
        };
        task.contract = Some(serde_json::from_value(contract).unwrap());
        PlanOp::TaskUpdate { task }
    };
    let changes = [
        update(
            3,
            "backend/app/**",
            json!({
                "files":[{"path":"backend/app/a.php","action":"create","purpose":"Count"}],
                "produces":[{"id":"o1","artifact":"backend/app/a.php","acceptance":[1]}],
                "checks":[{"id":"c1","run":["git","ls-files","--error-unmatch","backend/app/a.php"],"proves":[1]}]
            }),
        ),
        update(
            5,
            "web/**",
            json!({
                "files":[{"path":"web/b.js","action":"create","purpose":"Show count"}],
                "uses":[{"source":{"kind":"task","target":{"kind":"local","task":3},"output":"o1"},"purpose":"Read count"}]
            }),
        ),
        PlanOp::LinkPut {
            link: Link {
                task: 5,
                after: TaskParent::Local(3),
                kind: LinkKind::Needs,
                label: "Count".into(),
                waiting_items: vec![],
            },
        },
    ];
    f.core
        .plans()
        .edit_plan_for_test(
            &command("contracts"),
            &Writer::Person,
            None,
            &f.workflow,
            1,
            &changes,
        )
        .await
        .unwrap();
    f.core
        .plans()
        .approve_plan_for_test(&command("approve"), &f.workflow, 2)
        .await
        .unwrap();
    let f = with_branches(f, &[3, 5]).await;
    let runs = f.core.runs();
    let producer = f.start("producer", 3).await.unwrap();
    f.commits(&producer, "backend/app/a.php", "one\n").await;
    for _ in 0..400 {
        if runs
            .attempt_checks(&producer.id)
            .await
            .unwrap()
            .confirmation
            .state
            == core_runs::ConfirmationState::Passed
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    runs.mark_done("done-3".into(), &f.workflow, 1, 3, true, None)
        .await
        .unwrap();
    f.branch_in(3, BranchState::Review).await;
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    // Force a separate worktree. Only T5's folder has the revision being checked.
    f.put("local.txt", "the person's work");
    let attempt = f.start("consumer", 5).await.unwrap();
    f.commits(&attempt, "web/b.js", "two\n").await;
    let consumer = &attempt.id;
    for _ in 0..400 {
        if !runs
            .attempt_checks(consumer)
            .await
            .unwrap()
            .skipped
            .is_empty()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        runs.attempt_checks(consumer).await.unwrap().skipped.len(),
        1
    );
    assert!(!runs.automatic_after_ci_for_test(consumer).await.unwrap());
    for _ in 0..400 {
        if let Some(batch) = runs.last_recheck(&f.workflow).await.unwrap()
            && batch.finished_at.is_some()
        {
            assert_eq!(batch.counts.passed, 1, "{batch:?}");
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(runs.automatic_after_ci_for_test(consumer).await.unwrap());
    // A different revision cannot borrow this result, even with successful CI.
    sqlx::query("UPDATE run_recheck_results SET head='other' WHERE check_id='c1'")
        .execute(f.storage.reader())
        .await
        .unwrap();
    assert!(matches!(
        runs.automatic_after_ci_for_test(consumer).await,
        Err(RunsError::BranchRefused(_))
    ));
    f.finish().await;
}

#[tokio::test]
async fn auto_merge_requires_evidence_and_respects_review_paths() {
    for (path, reason) in [
        ("backend/app/a.php", "No passing command"),
        ("backend/app/auth.php", "Review this change"),
    ] {
        let f = with_own_tasks(&[3]).await;
        f.core
            .runs()
            .set_project_branching(
                &f.project,
                ProjectBranching {
                    plan_branches: true,
                    merge: core_runs::MergeHow::Merge,
                    pull_requests: false,
                    auto_merge: true,
                },
            )
            .await
            .unwrap();
        let before = f.git(&["rev-parse", "main"]);
        f.builds(3, path, "one\n").await;
        let mut branch = f.branch(3).await;
        for _ in 0..50 {
            if branch.note.is_some() || branch.state == BranchState::Merged {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            branch = f.branch(3).await;
        }
        assert!(
            branch.note.as_deref().is_some_and(|s| s.contains(reason)),
            "{branch:?}"
        );
        assert_eq!(before, f.git(&["rev-parse", "main"]));
        f.act(3, BranchAct::Merge).await.unwrap();
        f.branch_in(3, BranchState::Merged).await;
        f.finish().await;
    }
}

#[tokio::test]
async fn a_branch_merged_outside_shadows_is_known_as_merged() {
    let f = with_own_tasks(&[3]).await;
    std::fs::write(f.root.join("notes.txt"), "mine\n").unwrap();
    f.builds(3, "backend/app/a.php", "one\n").await;
    let review = f.branch_in(3, BranchState::Review).await;
    assert!(!review.says.contains("already in"), "{}", review.says);
    f.git(&[
        "merge",
        "-q",
        "--no-ff",
        "--no-edit",
        &review.branch.unwrap(),
    ]);
    let merge = f.git(&["rev-parse", "HEAD"]);
    f.git(&["commit", "-q", "--allow-empty", "-m", "later work"]);
    let later = f.git(&["rev-parse", "HEAD"]);

    let now = f.branch(3).await;
    assert!(now.says.contains("already in main"), "{}", now.says);
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    assert_eq!(f.git(&["rev-parse", "HEAD"]), later, "nothing merged twice");
    let landed: String = sqlx::query_scalar("SELECT merged_sha FROM plan_place WHERE task=3")
        .fetch_one(f.storage.reader())
        .await
        .unwrap();
    assert_eq!(landed, merge.trim());
    f.finish().await;
}

#[tokio::test]
async fn a_renamed_base_is_followed() {
    let f = with_own_tasks(&[3]).await;
    std::fs::write(f.root.join("notes.txt"), "mine\n").unwrap();
    f.builds(3, "backend/app/a.php", "one\n").await;
    f.branch_in(3, BranchState::Review).await;
    f.git(&["branch", "-m", "main", "trunk"]);
    assert_eq!(f.branch(3).await.base.as_deref(), Some("trunk"));
    f.act(3, BranchAct::Merge).await.unwrap();
    f.branch_in(3, BranchState::Merged).await;
    let files = f.git(&["ls-tree", "-r", "--name-only", "trunk"]);
    assert!(files.contains("backend/app/a.php"), "{files}");
    f.finish().await;
}

#[tokio::test]
async fn done_tasks_merge_without_the_one_left_when_the_person_says_so() {
    let f = with_own_tasks(&[]).await;
    std::fs::write(f.root.join("notes.txt"), "mine\n").unwrap();
    f.builds(1, "lib/a.txt", "one\n").await;
    let open = f.branch_in(1, BranchState::Open).await;
    assert!(!open.can.merge.allowed && open.can.merge_anyway.allowed);
    let runs = f.core.runs();
    let act = runs.act_on_branch("part".into(), &f.workflow, None, BranchAct::MergeAnyway);
    act.await.unwrap();
    // The tasks left open a branch of their own next.
    f.branch_in(1, BranchState::Planned).await;
    let files = f.git(&["ls-tree", "-r", "--name-only", "main"]);
    assert!(files.contains("lib/a.txt"), "{files}");
    f.finish().await;
}

#[tokio::test]
async fn a_plans_folder_gets_the_ignored_env_files_and_nothing_else_ignored() {
    let f = with_own_tasks(&[3]).await;
    let exclude = f.root.join(".git/info/exclude");
    std::fs::write(exclude, "release\n.env\nnode_modules/\n*.log\n").unwrap();
    std::fs::write(f.root.join("notes.txt"), "mine\n").unwrap();
    std::fs::write(f.root.join(".env"), "DB_PASSWORD=right\n").unwrap();
    std::fs::write(f.root.join("run.log"), "noise\n").unwrap();
    std::fs::create_dir_all(f.root.join("node_modules/dep")).unwrap();
    std::fs::write(f.root.join("node_modules/dep/.env"), "not ours\n").unwrap();
    f.start("start-3", 3).await.unwrap();
    let folder = PathBuf::from(f.branch(3).await.folder.unwrap());
    assert_ne!(folder, f.root);
    let env = std::fs::read_to_string(folder.join(".env")).unwrap();
    assert_eq!(env, "DB_PASSWORD=right\n");
    assert!(!folder.join("run.log").exists() && !folder.join("node_modules").exists());
    std::fs::write(folder.join("release"), "").unwrap();
    f.finish().await;
}
