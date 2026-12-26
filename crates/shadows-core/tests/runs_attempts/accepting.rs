//! A finished work's way into the person's branch: what is checked again, what the person can
//! overrule, and what a policy lets in by itself.
use super::checks::{cmd, end_turn, recorded_turn};
use super::*;
use core_runs::{Accepting, CheckProof, DespiteChecks, ProofRun, ProofState, StandsOver};
use serde_json::json;
use shadows_core::workspaces::{
    Held, Policy, PolicyRule, Prepared, Preparing, WorkOwner, Workspace, WorkspaceId,
    WorkspaceState,
};

/// T3 built in a folder of its own, where its one check passed, with its task marked done.
struct Built {
    f: Fixture,
    work: WorkspaceId,
}

impl Built {
    /// `run` is the check, `proves` the acceptance items it proves, `mode` where the work began.
    async fn new(run: impl FnOnce(&Fixture) -> Vec<String>, proves: &[u32], mode: &str) -> Self {
        Self::of(run, proves, mode, "one\n").await
    }

    /// The same, with `text` as what its agent wrote.
    async fn of(
        run: impl FnOnce(&Fixture) -> Vec<String>,
        proves: &[u32],
        mode: &str,
        text: &str,
    ) -> Self {
        let f = fixture_with(false, None).await;
        let check = json!({ "id": "c1", "run": run(&f), "timeout_secs": 20, "proves": proves });
        let PlanOp::TaskAdd { task: mut content } = task(3, "backend/app/**") else {
            unreachable!()
        };
        let contract = json!({
            "files": [{ "path": "backend/app/a.php", "action": "create", "purpose": "Count" }],
            "checks": [check],
        });
        content.contract = Some(serde_json::from_value(contract).unwrap());
        let plans = f.core.plans();
        let update = [PlanOp::TaskUpdate { task: content }];
        let edit = command("checks");
        let edited =
            plans.edit_plan_for_test(&edit, &Writer::Person, None, &f.workflow, 1, &update);
        edited.await.unwrap();
        let approve = command("approve-checks");
        let approved = plans.approve_plan_for_test(&approve, &f.workflow, 2);
        approved.await.unwrap();

        let (attempt, grant) = f.begin(3).await;
        let owner = WorkOwner::Task {
            workflow_id: f.workflow.as_str().into(),
            version: 1,
            task: 3,
        };
        let opened = f.core.workspaces().open(&f.project, &owner, &[]);
        let work = opened.await.unwrap().workspace;
        let context = plans.task_context(&grant, Some(&f.workflow), 3, None);
        let context = serde_json::to_string(&context.await.unwrap()).unwrap();
        for (text, value) in [
            (
                "INSERT INTO run_attempt_context (context_json, attempt_id, captured_at)
                 VALUES (?, ?, '2026-11-15T00:00:00Z')",
                context.as_str(),
            ),
            (
                "UPDATE run_attempts SET workspace_id = ? WHERE id = ?",
                work.id.as_str(),
            ),
            ("UPDATE run_attempts SET mode = ? WHERE id = ?", mode),
        ] {
            let write = sqlx::query(text).bind(value).bind(attempt.as_str());
            write.execute(f.storage.reader()).await.unwrap();
        }

        let folder = PathBuf::from(&work.folder);
        std::fs::create_dir_all(folder.join("backend/app")).unwrap();
        std::fs::write(folder.join("backend/app/a.php"), text).unwrap();
        git(&folder, &["add", "--", "backend/app/a.php"]);
        git(&folder, &["commit", "-q", "-m", "build"]);
        let sha = git(&folder, &["rev-parse", "HEAD"]).trim().to_string();
        let said = serde_json::from_value(json!([{ "id": "c1", "outcome": "passed" }])).unwrap();
        let runs = f.core.runs();
        let report = runs.report(&grant, &sha, "Built.".into(), said, Some(vec![]));
        report.await.unwrap();
        runs.recover().await.unwrap();
        for _ in 0..600 {
            let rows = runs.check_results(&attempt).await.unwrap();
            if !rows.is_empty() && rows.iter().all(|row| row.finished_at.is_some()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let done = runs.mark_done("done".into(), &f.workflow, 1, 3, true, None);
        assert!(done.await.unwrap().done);
        let work = work.id;
        Self { f, work }
    }

    async fn work(&self) -> Workspace {
        self.f.core.workspaces().get(&self.work).await.unwrap()
    }

    /// The work once `found` holds of it.
    async fn once(&self, found: impl Fn(&Workspace) -> bool) -> Workspace {
        for _ in 0..600 {
            let work = self.work().await;
            if found(&work) {
                return work;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("it stayed so: {:#?}", self.work().await);
    }

    async fn prepared(&self) -> Prepared {
        let works = self.f.core.workspaces();
        let prepared = works.prepare(&self.f.project, std::slice::from_ref(&self.work));
        match prepared.await.unwrap() {
            Preparing::Ready { prepared } => prepared,
            conflict => panic!("{conflict:?}"),
        }
    }

    /// What stands behind its one check now.
    async fn proof(&self) -> CheckProof {
        let proof = self.f.core.runs().proof(&self.f.workflow, 1, 3).await;
        proof.unwrap().checks.remove(0)
    }

    async fn stands_over(&self) -> Option<StandsOver> {
        let tasks = self.f.core.runs().progress(&self.f.workflow, 1).await;
        let tasks = tasks.unwrap();
        tasks
            .iter()
            .find(|task| task.task == 3)
            .unwrap()
            .stands_over
    }
}

/// Passes while nothing under `web/` differs from the first commit.
fn no_web(f: &Fixture) -> Vec<String> {
    cmd(&["git", "diff", "--exit-code", &f.head(), "HEAD", "--", "web"])
}

#[tokio::test]
async fn a_result_enters_at_once_on_its_own_files_and_beside_others_after_its_checks() {
    let own = Built::new(no_web, &[1], "isolated").await;
    own.once(|work| work.state == WorkspaceState::Ready).await;
    let from_its_folder = own.proof().await;
    assert_eq!(from_its_folder.state, ProofState::Proven);
    let prepared = own.prepared().await;
    let runs = own.f.core.runs();
    let accepted = runs.accept("yes".into(), &prepared.id).await.unwrap();
    assert!(
        matches!(accepted, Accepting::Applied { .. }),
        "{accepted:?}"
    );
    assert!(runs.combined_checks(&own.work).await.unwrap().is_none());
    assert!(own.f.root.join("backend/app/a.php").is_file());
    // The project holds what the check ran on, until somebody changes it there.
    let entered = own.proof().await;
    assert_eq!(
        (entered.state, entered.ran),
        (ProofState::Proven, Some(ProofRun::Attempt))
    );
    own.f.put("backend/app/a.php", "two\n");
    assert_eq!(own.proof().await.state, ProofState::NeedsRecheck);
    own.f.finish().await;

    let beside = Built::new(no_web, &[1], "isolated").await;
    beside
        .once(|work| work.state == WorkspaceState::Ready)
        .await;
    beside.f.put("docs/x.md", "the person's\n");
    beside.f.commit(&["docs/x.md"], "mine");
    let prepared = beside.prepared().await;
    let runs = beside.f.core.runs();
    let accepted = runs.accept("yes".into(), &prepared.id).await.unwrap();
    assert_eq!(accepted, Accepting::Checking);
    beside
        .once(|work| work.state == WorkspaceState::Applied)
        .await;
    let checked = runs.combined_checks(&beside.work).await.unwrap().unwrap();
    assert_eq!((checked.tree, checked.checks.len()), (prepared.tree, 1));
    assert_eq!(beside.stands_over().await, Some(StandsOver::Passed));
    let together = beside.proof().await;
    assert_eq!(
        (together.state, together.ran, together.commit),
        (
            ProofState::Proven,
            Some(ProofRun::Combined),
            Some(checked.commit)
        )
    );
    beside.f.finish().await;
}

/// Whoever accepts one result goes on working, or accepts the next one, while its checks run.
#[tokio::test]
async fn a_branch_that_moves_while_the_checks_run_is_not_told_as_a_step_that_failed() {
    let slow = |_: &Fixture| cmd(&["git", "-c", "alias.pause=!sleep 2", "pause"]);
    let built = Built::new(slow, &[], "isolated").await;
    built.once(|work| work.state == WorkspaceState::Ready).await;
    built.f.put("docs/x.md", "the person's\n");
    built.f.commit(&["docs/x.md"], "mine");
    let prepared = built.prepared().await;
    let runs = built.f.core.runs();
    let accepted = runs.accept("yes".into(), &prepared.id).await.unwrap();
    assert_eq!(accepted, Accepting::Checking);
    built.f.put("docs/y.md", "the person's\n");
    built.f.commit(&["docs/y.md"], "mine too");
    let ended = built.once(|work| work.reason != Some(Held::Checking)).await;
    assert!(
        !matches!(ended.reason, Some(Held::Failed { .. })),
        "{:?}",
        ended.reason
    );
    built.f.finish().await;
}

/// Two presses are one run of the checks, and what the person writes meanwhile stays.
#[tokio::test]
async fn an_edit_made_while_the_checks_run_keeps_the_result_out() {
    let slow = |_: &Fixture| cmd(&["git", "-c", "alias.pause=!sleep 2", "pause"]);
    let built = Built::new(slow, &[], "isolated").await;
    built.once(|work| work.state == WorkspaceState::Ready).await;
    built.f.put("docs/x.md", "the person's\n");
    let head = built.f.commit(&["docs/x.md"], "mine");
    let prepared = built.prepared().await;
    let runs = built.f.core.runs();
    let (one, two) = tokio::join!(
        runs.accept("yes".into(), &prepared.id),
        runs.accept("again".into(), &prepared.id)
    );
    let both = (one.unwrap(), two.unwrap());
    assert_eq!(both, (Accepting::Checking, Accepting::Checking));
    built.f.put("backend/app/a.php", "the person's own\n");
    let ended = built.once(|work| work.reason != Some(Held::Checking)).await;
    assert!(matches!(ended.reason, Some(Held::YourEdits { .. })));
    assert_eq!(built.f.head(), head);
    let text = std::fs::read_to_string(built.f.root.join("backend/app/a.php")).unwrap();
    assert_eq!(text, "the person's own\n");
    built.f.finish().await;
}

#[tokio::test]
async fn a_result_that_fails_beside_others_waits_until_the_person_overrules_that_very_run() {
    let built = Built::new(no_web, &[], "isolated").await;
    built.once(|work| work.state == WorkspaceState::Ready).await;
    built.f.put("web/x.js", "the person's\n");
    let head = built.f.commit(&["web/x.js"], "mine");
    let prepared = built.prepared().await;
    let runs = built.f.core.runs();
    let failed = |work: &Workspace| match &work.reason {
        Some(Held::ChecksNotPassed { checks, .. }) => checks == &["c1"],
        _ => false,
    };
    runs.accept("one".into(), &prepared.id).await.unwrap();
    built.once(failed).await;
    assert_eq!(built.f.head(), head, "the branch did not move");
    let first = runs.combined_checks(&built.work).await.unwrap().unwrap();

    // The checks run once more: the first run is not what stands any longer.
    runs.accept("two".into(), &prepared.id).await.unwrap();
    built.once(failed).await;
    let now = runs.combined_checks(&built.work).await.unwrap().unwrap();
    assert_ne!(first.id, now.id);
    let say = |run: &str, commit: &str, reason: &str| DespiteChecks {
        run: run.into(),
        commit: commit.into(),
        reason: reason.into(),
    };
    for (said, code) in [
        (say(&first.id, &first.commit, "I know why"), "prepare_again"),
        (say(&now.id, &head, "I know why"), "prepare_again"),
        (say(&now.id, &now.commit, "  "), "invalid"),
    ] {
        let refused = runs.accept_despite("no".into(), &prepared.id, said).await;
        assert_eq!(refused.unwrap_err().code(), code);
        assert_eq!(built.f.head(), head);
        assert_eq!(built.stands_over().await, Some(StandsOver::Passed));
    }

    let said = say(&now.id, &now.commit, "The folder is new on purpose");
    let taken = runs.accept_despite("yes".into(), &prepared.id, said).await;
    assert!(matches!(taken.unwrap(), Accepting::Applied { .. }));
    let over = built.work().await.accepted_over.unwrap();
    assert_eq!(over.checks, ["c1"]);
    assert_eq!(over.reason, "The folder is new on purpose");
    let message = built.f.git(&["log", "-1", "--format=%B"]);
    assert!(
        message.contains("c1") && message.contains(&over.reason),
        "{message}"
    );
    assert_eq!(built.stands_over().await, Some(StandsOver::NotPassed));
    built.f.finish().await;
}

#[tokio::test]
async fn an_autonomous_result_enters_by_the_policy_only_when_its_acceptance_is_proved() {
    let home = if cfg!(windows) { "C:" } else { "" };
    let away = format!("{home}/of-the-person/notes.txt");
    for (proves, outside) in [(&[1][..], false), (&[], false), (&[1], true)] {
        let built = Built::new(no_web, proves, "autonomous").await;
        let held = built.once(|work| work.reason.is_some()).await;
        let rule = |rule| Some(Held::Policy { rule });
        assert_eq!(held.reason, rule(PolicyRule::NoPolicy), "nobody wrote one");

        // The person writes the policy and the task is judged again under it.
        let policy = Policy {
            max_files: Some(5),
            max_lines: Some(50),
            sensitive: Vec::new(),
            allow_new_dependencies: false,
        };
        let works = built.f.core.workspaces();
        let set = works.set_policy("policy".into(), &built.f.project, Some(policy));
        set.await.unwrap();
        let runs = built.f.core.runs();
        if outside {
            let attempt = AttemptId::from_recorded("attempt-3".into());
            let card = json!({ "wrote_outside": [away] });
            built.f.edited(&attempt, card).await;
        }
        for (command, done) in [("undone", false), ("again", true)] {
            let mark = runs.mark_done(command.into(), &built.f.workflow, 1, 3, done, None);
            mark.await.unwrap();
        }
        if outside {
            let paths = vec![away.clone()];
            let left = rule(PolicyRule::WroteOutside { paths });
            let held = built.once(|work| work.reason == left).await;
            assert_eq!(
                held.state,
                WorkspaceState::Ready,
                "a proof does not cover it"
            );
        } else if proves.is_empty() {
            let items = vec!["The result works".to_string()];
            let unproven = rule(PolicyRule::Unproven { items });
            let held = built.once(|work| work.reason == unproven).await;
            assert_eq!(held.state, WorkspaceState::Ready);
        } else {
            built
                .once(|work| work.state == WorkspaceState::Applied)
                .await;
            assert!(built.f.root.join("backend/app/a.php").is_file());
        }
        built.f.finish().await;
    }
}

#[tokio::test]
async fn an_autonomous_result_that_came_to_need_the_most_care_waits_for_the_person() {
    // Every check passed and proves all that was agreed; the plan named an ordinary file.
    let text = "if (!$user->isAdmin()) { return forbidden(); }\n";
    let built = Built::of(no_web, &[1], "autonomous", text).await;
    let policy = Policy {
        max_files: Some(5),
        max_lines: Some(50),
        sensitive: Vec::new(),
        allow_new_dependencies: false,
    };
    let works = built.f.core.workspaces();
    let set = works.set_policy("policy".into(), &built.f.project, Some(policy));
    set.await.unwrap();
    for (command, done) in [("undone", false), ("again", true)] {
        let runs = built.f.core.runs();
        let mark = runs.mark_done(command.into(), &built.f.workflow, 1, 3, done, None);
        mark.await.unwrap();
    }
    let paths = vec!["backend/app/a.php".to_string()];
    let rule = PolicyRule::RiskGrew { paths };
    let grew = Some(Held::Policy { rule });
    let held = built.once(|work| work.reason == grew).await;
    assert_eq!(held.state, WorkspaceState::Ready);
    built.f.finish().await;
}

#[tokio::test]
async fn a_done_mark_answers_once_the_result_waits_or_the_work_says_why_it_does_not() {
    let built = Built::new(no_web, &[], "isolated").await;
    assert_eq!(built.work().await.state, WorkspaceState::Ready);
    built.prepared().await;

    // Its commit is not found on its branch when it is marked again.
    let (f, runs) = (&built.f, built.f.core.runs());
    let mark = |command: &str, done| {
        let mark = runs.mark_done(command.into(), &f.workflow, 1, 3, done, None);
        async move { assert_eq!(mark.await.unwrap().done, done) }
    };
    mark("undone", false).await;
    let attempts = runs.attempts(&f.workflow, 1, 3).await.unwrap();
    let sha = attempts[0].commit.clone().unwrap();
    commit_is(&built, &f.head()).await;
    mark("lost", true).await;
    let work = built.work().await;
    assert_eq!(work.state, WorkspaceState::Open);
    assert!(matches!(work.reason, Some(Held::Failed { .. })), "{work:?}");
    let ids = std::slice::from_ref(&built.work);
    let refused = runs.prepare_works(&f.project, ids).await;
    assert_eq!(refused.unwrap_err().code(), "wrong_state");

    mark("undone again", false).await;
    commit_is(&built, &sha).await;
    mark("found", true).await;
    let work = built.work().await;
    assert_eq!((work.state, work.reason), (WorkspaceState::Ready, None));
    built.f.finish().await;
}

/// Rewrites which commit the attempt of `built` reported.
async fn commit_is(built: &Built, sha: &str) {
    let set = sqlx::query("UPDATE run_attempts SET commit_sha = ? WHERE workspace_id = ?");
    let set = set.bind(sha).bind(built.work.as_str());
    set.execute(built.f.storage.reader()).await.unwrap();
}

#[tokio::test]
async fn nothing_is_taken_while_an_agent_answers_in_the_work() {
    let built = Built::new(no_web, &[], "isolated").await;
    let (f, runs) = (&built.f, built.f.core.runs());
    let attempt = runs.attempts(&f.workflow, 1, 3).await.unwrap()[0]
        .id
        .clone();
    let turn = recorded_turn(f, &attempt, "answer").await;
    let ids = std::slice::from_ref(&built.work);
    let refused = runs.prepare_works(&f.project, ids).await.unwrap_err();
    assert_eq!(refused.code(), "agent_at_work");
    end_turn(f, &turn).await;
    let prepared = runs.prepare_works(&f.project, ids).await.unwrap();
    assert!(matches!(prepared, Preparing::Ready { .. }), "{prepared:?}");
    built.f.finish().await;
}

#[tokio::test]
async fn a_work_the_person_finished_is_checked_though_no_agent_reported_it() {
    let built = Built::new(no_web, &[], "isolated").await;
    let runs = built.f.core.runs();
    let undone = runs.mark_done("undone".into(), &built.f.workflow, 1, 3, false, None);
    undone.await.unwrap();
    // Its agent stopped before it reported anything.
    let stopped = sqlx::query(
        "UPDATE run_attempts SET state = 'stopped', commit_sha = NULL WHERE workspace_id = ?",
    );
    let stopped = stopped.bind(built.work.as_str());
    stopped.execute(built.f.storage.reader()).await.unwrap();
    let early = runs.ready_work("r0".into(), &built.work, String::new());
    assert_eq!(early.await.unwrap_err().code(), "not_taken_over");
    runs.take_over("t1".into(), &built.work).await.unwrap();

    let folder = PathBuf::from(built.work().await.folder);
    std::fs::create_dir_all(folder.join("web")).unwrap();
    std::fs::write(folder.join("web/x.js"), "by hand\n").unwrap();
    let words = "Wrote the page".to_string();
    let ready = runs.ready_work("r1".into(), &built.work, words.clone());
    let work = ready.await.unwrap().work;
    assert_eq!(work.state, WorkspaceState::Ready);
    assert_eq!(work.made_ready.unwrap().words, words);
    let task = runs.task(&built.f.workflow, 1, 3).await.unwrap();
    assert!(!task.done, "ready is not done");

    let (prepared, head) = (built.prepared().await, built.f.head());
    let accepted = runs.accept("a1".into(), &prepared.id).await.unwrap();
    assert!(matches!(accepted, Accepting::Checking), "{accepted:?}");
    let checks = |work: &Workspace| matches!(work.reason, Some(Held::ChecksNotPassed { .. }));
    built.once(checks).await;
    assert_eq!(built.f.head(), head, "the branch did not move");

    // Taken over again: it goes on from there, and passes.
    runs.take_over("t2".into(), &built.work).await.unwrap();
    std::fs::remove_dir_all(folder.join("web")).unwrap();
    let ready = runs.ready_work("r2".into(), &built.work, String::new());
    ready.await.unwrap();
    let prepared = built.prepared().await;
    runs.accept("a2".into(), &prepared.id).await.unwrap();
    built
        .once(|work| work.state == WorkspaceState::Applied)
        .await;
    assert!(built.f.root.join("backend/app/a.php").is_file());
    built.f.finish().await;
}

#[tokio::test]
async fn what_the_person_finished_is_built_on_and_goes_back_with_their_words() {
    let f = fixture_unasked(true, None, "Web", None).await;
    f.hold();
    let first = f.start_apart("s1", 1).await.unwrap();
    let work = first.workspace_id.clone().unwrap();
    let (runs, works) = (f.core.runs(), f.core.workspaces());
    let taken = runs.take_over("mine".into(), &work).await.unwrap();
    let folder = PathBuf::from(&taken.folder);
    std::fs::create_dir_all(folder.join("lib")).unwrap();
    std::fs::write(folder.join("lib/a.rs"), "by hand\n").unwrap();
    let ready = runs.ready_work("r1".into(), &work, "Wrote the library".into());
    let ready = ready.await.unwrap().work;
    let marked = runs.mark_done("d1".into(), &f.workflow, 1, 1, true, None);
    assert!(marked.await.unwrap().done);
    let now = works.get(&work).await.unwrap();
    assert_eq!(
        (now.state, &now.result),
        (WorkspaceState::Ready, &ready.result)
    );

    // It waits as the person's own, in one row.
    let standing = f.core.project_state().standing().await.unwrap();
    let row = serde_json::to_value(standing).unwrap()["projects"][0].take();
    assert_eq!(row["stopped"], json!([]), "{row:#}");
    let waiting = row["waiting"].as_array().unwrap();
    let waiting = waiting.iter().find(|row| row["kind"] == "result").unwrap();
    assert_eq!(waiting["agent"], json!(null));
    assert_eq!(waiting["at"]["work_id"], work.as_str());

    // The task that needs it stands on it.
    let next = f.start_apart("s6", 6).await.unwrap();
    let above = works
        .get(next.workspace_id.as_ref().unwrap())
        .await
        .unwrap();
    assert_eq!(above.stands_on, std::slice::from_ref(&work));
    let built_on = std::fs::read_to_string(Path::new(&above.folder).join("lib/a.rs"));
    assert_eq!(built_on.unwrap(), "by hand\n");
    runs.stop(&next.id).await.unwrap();

    let words = "Name the module after the customer.";
    let back = |command: &str, words: &str| {
        let (command, words) = (command.to_string(), words.to_string());
        runs.send_back_work(command, &work, words)
    };
    let sent = back("b1", words).await.unwrap();
    assert_eq!(sent.state, WorkspaceState::Open);
    assert!(sent.made_ready.is_none() && sent.taken_over_at.is_none());
    let attempts = runs.attempts(&f.workflow, 1, 1).await.unwrap();
    assert_eq!(attempts[0].state, AttemptState::Running);
    assert_eq!(attempts[0].addition.as_deref(), Some(words));
    assert_eq!(attempts[0].workspace_id.as_ref(), Some(&work));
    assert!(!runs.task(&f.workflow, 1, 1).await.unwrap().done);
    let text = std::fs::read_to_string(folder.join("lib/a.rs")).unwrap();
    assert_eq!(text, "by hand\n", "nothing the person wrote is lost");
    back("b1", words).await.unwrap();
    assert_eq!(runs.attempts(&f.workflow, 1, 1).await.unwrap().len(), 2);
    let other = back("b1", "Something else.").await.unwrap_err();
    assert!(matches!(other, RunsError::CommandConflict), "{other:?}");
    let early = back("b2", words).await.unwrap_err();
    assert_eq!(early.code(), "not_awaiting", "an agent is at it");

    // That try ended with nothing: the person sends it once more.
    runs.stop(&attempts[0].id).await.unwrap();
    back("b2", words).await.unwrap();
    let attempts = runs.attempts(&f.workflow, 1, 1).await.unwrap();
    assert_eq!(
        (attempts.len(), attempts[0].state),
        (3, AttemptState::Running)
    );
    assert_eq!(attempts[0].addition.as_deref(), Some(words));
    f.finish().await;
}

#[tokio::test]
async fn the_person_takes_a_running_work_over_and_a_repeat_stops_no_newer_agent() {
    let f = fixture_unasked(true, None, "Web", None).await;
    f.hold();
    let first = f.start_apart("s1", 3).await.unwrap();
    let work = first.workspace_id.clone().unwrap();
    let runs = f.core.runs();
    let taken = runs.take_over("mine".into(), &work).await.unwrap();
    assert_eq!(f.state_of(&first).await.state, AttemptState::Stopped);
    assert!(Path::new(&taken.folder).is_dir());

    let second = f.start_apart("s2", 3).await.unwrap();
    assert_eq!(second.workspace_id.as_ref(), Some(&work));
    runs.take_over("mine".into(), &work).await.unwrap();
    assert_eq!(f.state_of(&second).await.state, AttemptState::Running);

    let refused = runs.reject_work("no".into(), &work, false).await.unwrap();
    assert_eq!(refused, std::slice::from_ref(&work));
    assert_eq!(f.state_of(&second).await.state, AttemptState::Stopped);
    let deleted = runs.delete_work("gone".into(), &work, false).await;
    deleted.unwrap();
    assert!(!Path::new(&taken.folder).exists());
    f.finish().await;
}
