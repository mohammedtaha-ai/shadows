//! A finished work's way into the person's branch: what is checked again, what the person can
//! overrule, and what a policy lets in by itself.
use super::checks::cmd;
use super::*;
use core_runs::{Accepting, DespiteChecks, StandsOver};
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
        std::fs::write(folder.join("backend/app/a.php"), "one\n").unwrap();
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
    let own = Built::new(no_web, &[], "isolated").await;
    own.once(|work| work.state == WorkspaceState::Ready).await;
    let prepared = own.prepared().await;
    let runs = own.f.core.runs();
    let accepted = runs.accept("yes".into(), &prepared.id).await.unwrap();
    assert!(
        matches!(accepted, Accepting::Applied { .. }),
        "{accepted:?}"
    );
    assert!(runs.combined_checks(&own.work).await.unwrap().is_none());
    assert!(own.f.root.join("backend/app/a.php").is_file());
    own.f.finish().await;

    let beside = Built::new(no_web, &[], "isolated").await;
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
    beside.f.finish().await;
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
    for proves in [&[1][..], &[]] {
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
        for (command, done) in [("undone", false), ("again", true)] {
            let mark = runs.mark_done(command.into(), &built.f.workflow, 1, 3, done, None);
            mark.await.unwrap();
        }
        if proves.is_empty() {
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
    assert_eq!(refused, [work.clone()]);
    assert_eq!(f.state_of(&second).await.state, AttemptState::Stopped);
    let deleted = runs.delete_work("gone".into(), &work, false).await;
    deleted.unwrap();
    assert!(!Path::new(&taken.folder).exists());
    f.finish().await;
}
