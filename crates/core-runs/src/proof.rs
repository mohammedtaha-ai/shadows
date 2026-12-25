//! One job: what proves each acceptance item of a task, as the project stands now.
//!
//! It runs no check: the newest result of each is compared with the files that stand now.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use core_db::Storage;
use core_plans::{Plan, ResolvedContract, TaskCheck, TaskContent, WorkflowId};
use core_projects::ProjectId;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout_at};

use crate::basis::{Aged, Asked, Basis, FilesNow, StandsOn};
use crate::git::Git;
use crate::{Attempt, CheckOutcome, Runs, RunsError, Witness};

/// What stands behind an acceptance item or a check, the best first: of an item's checks, the
/// worst one is its state.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ProofState {
    /// Its check passed on the files as they are now.
    Proven,
    /// Its check passed, and files it does not stand on changed since.
    ProvenEarlier,
    /// No check names it, or its check has no result.
    NotChecked,
    /// Its check passed, and something it stands on changed since.
    NeedsRecheck,
    /// Its check did not start, did not end in time, or was disturbed.
    CouldNotRun,
    /// Its check ended well and judged nothing.
    ProvedNothing,
    Failed,
}

/// What ran a check last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProofRun {
    /// The confirmation of the task's attempt.
    Attempt,
    Recheck,
    /// The checks a divided task kept, once its parts were done.
    Closing,
    /// The checks on the files of several works together, before they entered the branch.
    Combined,
}

/// One check of the task, by its newest result.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct CheckProof {
    pub id: String,
    pub state: ProofState,
    #[schema(required)]
    pub ran: Option<ProofRun>,
    #[schema(required)]
    pub outcome: Option<CheckOutcome>,
    /// The commit it ran on.
    #[schema(required)]
    pub commit: Option<String>,
    #[schema(required)]
    pub at: Option<String>,
    /// What it stands on and changed since; only when it needs a recheck.
    pub why: Vec<Aged>,
    /// Files it does not stand on that changed since.
    pub others_changed: u32,
    /// What it said without the work when the task's attempt was confirmed. It says that of a
    /// later run too, while the tests are the same: `proved_nothing` then stays its state,
    /// whatever passes. Null when it was not asked, or the tests changed since.
    #[schema(required)]
    pub witness: Option<Witness>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ItemProof {
    pub item: u32,
    pub text: String,
    pub state: ProofState,
    /// The checks that prove it, by id; empty when the plan names none.
    pub checks: Vec<String>,
}

/// What each acceptance item of a task has behind it now.
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct TaskProof {
    pub items: Vec<ItemProof>,
    pub checks: Vec<CheckProof>,
}

/// A finished result of one check, wherever it ran.
pub(crate) struct Judged {
    pub(crate) id: String,
    pub(crate) run: ProofRun,
    pub(crate) outcome: CheckOutcome,
    pub(crate) proved_nothing: bool,
    /// The commit it ran on, for a result recorded before its basis was.
    pub(crate) head: Option<String>,
    pub(crate) basis: Option<Basis>,
    pub(crate) witness: Option<Witness>,
    pub(crate) at: String,
}

/// How many folders are read at once.
const AT_ONCE: usize = 4;

/// Where the results of a task have to hold: a folder, and the commit to read there when the one
/// they were made in is gone.
type Place = (PathBuf, Option<String>);

/// What the files of each place say, or why they could not be read.
type Files = HashMap<Place, Result<FilesNow, String>>;

/// What the results of every task of one project are held against.
struct Home {
    folder: Result<PathBuf, RunsError>,
    /// That of the values saved now.
    stamp: String,
}

/// One task with its results, before they are compared with any file.
struct Behind<'a> {
    content: &'a TaskContent,
    uses: Vec<ResolvedContract>,
    checks: Vec<Last<'a>>,
    place: Place,
    stamp: &'a str,
}

/// One check of a task, by its newest result.
struct Last<'a> {
    check: &'a TaskCheck,
    result: Option<Judged>,
    /// What an earlier result, the attempt's own, said without the work, and what that stood on.
    earlier: Option<(Witness, Basis)>,
}

impl ProofState {
    /// What a finished result says by itself, before anything is compared.
    fn of(outcome: CheckOutcome, proved_nothing: bool) -> Self {
        match outcome {
            _ if proved_nothing => Self::ProvedNothing,
            CheckOutcome::Passed => Self::Proven,
            CheckOutcome::Failed => Self::Failed,
            CheckOutcome::TimedOut | CheckOutcome::Inconclusive | CheckOutcome::NotRun => {
                Self::CouldNotRun
            }
        }
    }
}

impl TaskProof {
    fn of(task: &TaskContent, checks: Vec<CheckProof>) -> Self {
        let named: Vec<&TaskCheck> = task.contract.iter().flat_map(|c| &c.checks).collect();
        let items = task.acceptance.iter().map(|item| {
            let proving = named.iter().filter(|c| c.proves.contains(&item.number));
            let proving: Vec<String> = proving.map(|check| check.id.clone()).collect();
            let states = checks.iter().filter(|check| proving.contains(&check.id));
            let worst = states.map(|check| check.state).max();
            ItemProof {
                item: item.number,
                text: item.text.clone(),
                state: worst.unwrap_or(ProofState::NotChecked),
                checks: proving,
            }
        });
        Self {
            items: items.collect(),
            checks,
        }
    }
}

impl Runs {
    /// What stands behind each acceptance item of `task` now. Only the results of the task's own
    /// checks count, by the attempt that is its work: a check that reads otherwise in this version
    /// than the one that ran has no result.
    pub async fn proof(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<TaskProof, RunsError> {
        let asked = [(workflow.clone(), version, task)];
        let proof = self.proofs(&asked, None).await.pop();
        proof.unwrap_or(Err(RunsError::NotFound))
    }

    /// `proof` of each of `tasks`, in their order. A folder is read once for all the tasks that
    /// have to hold there, so a program is started for each folder and none for each task. Files
    /// that are not read `within` that time are an error of the tasks that need them only.
    pub async fn proofs(
        &self,
        tasks: &[(WorkflowId, i64, u32)],
        within: Option<Duration>,
    ) -> Vec<Result<TaskProof, RunsError>> {
        let until = within.map(|within| Instant::now() + within);
        let mut plans = HashMap::new();
        let mut homes: HashMap<ProjectId, Home> = HashMap::new();
        for (workflow, version, _) in tasks {
            if plans.contains_key(&(workflow, *version)) {
                continue;
            }
            let plan = self.plan(workflow, *version).await;
            if let Ok(plan) = &plan
                && !homes.contains_key(&plan.project_id)
            {
                let project = &plan.project_id;
                let home = Home {
                    folder: self.folder(project).await,
                    stamp: self.check_values(project).await.stamp().to_string(),
                };
                homes.insert(project.clone(), home);
            }
            plans.insert((workflow, *version), plan);
        }
        let mut all = Vec::with_capacity(tasks.len());
        let mut asked: HashMap<Place, (ProjectId, Asked)> = HashMap::new();
        for (workflow, version, task) in tasks {
            let behind = match &plans[&(workflow, *version)] {
                Ok(plan) => self.behind(plan, &homes[&plan.project_id], *task).await,
                Err(error) => Err(Self::again(error)),
            };
            if let (Ok(behind), Ok(plan)) = (&behind, &plans[&(workflow, *version)]) {
                let new = || (plan.project_id.clone(), Asked::default());
                behind.ask(&mut asked.entry(behind.place.clone()).or_insert_with(new).1);
            }
            all.push(behind);
        }
        let files = self.read_all(asked, until).await;
        let proofs = all.into_iter().map(|behind| behind?.proof(&files));
        proofs.collect()
    }

    async fn read_all(
        &self,
        asked: HashMap<Place, (ProjectId, Asked)>,
        until: Option<Instant>,
    ) -> Files {
        let gate = Arc::new(Semaphore::new(AT_ONCE));
        let mut reads = JoinSet::new();
        for (place, (project, asked)) in asked {
            let (gate, runs) = (gate.clone(), self.clone());
            reads.spawn(async move {
                let _turn = gate.acquire_owned().await;
                let git = match place.1 {
                    // A commit is read without a look at the folder's files.
                    Some(_) => Ok(Git::at(&place.0)),
                    None => runs.git_on(&project, &place.0).await,
                };
                let read = match git {
                    Ok(git) => asked.read(&git, place.1.as_deref()).await,
                    Err(error) => Err(error.to_string()),
                };
                (place, read)
            });
        }
        let mut files = Files::new();
        let all = async {
            while let Some(read) = reads.join_next().await {
                files.extend(read.ok());
            }
        };
        match until {
            // Whoever has not answered by then is dropped with the set.
            Some(until) => drop(timeout_at(until, all).await),
            None => all.await,
        }
        files
    }

    /// One failed read, told of the next task that needed it.
    fn again(error: &RunsError) -> RunsError {
        match error {
            RunsError::NotFound => RunsError::NotFound,
            RunsError::NotGit => RunsError::NotGit,
            other => RunsError::Unavailable(other.to_string()),
        }
    }

    async fn behind<'a>(
        &self,
        plan: &'a Plan,
        home: &'a Home,
        task: u32,
    ) -> Result<Behind<'a>, RunsError> {
        let content = plan.tasks.iter().find(|row| row.content.number == task);
        let content = &content.ok_or(RunsError::NotFound)?.content;
        let store = &self.inner.store;
        let attempt = match store.newest_committed(&plan.id, task).await? {
            Some(attempt) => Some(attempt),
            // The person finished the work themselves.
            None => store.last_ended(&plan.id, task).await?,
        };
        let (mut uses, mut ran) = (Vec::new(), Vec::new());
        if let Some(attempt) = &attempt
            && let Some((context, _)) = store.context(&attempt.id).await?
        {
            uses = context.contracts;
            ran = context.task.contract.map_or(Vec::new(), |c| c.checks);
        }
        let mut results = match &attempt {
            Some(attempt) => self.judged_of(attempt).await?,
            None => Vec::new(),
        };
        let named = || content.contract.iter().flat_map(|c| &c.checks);
        results.retain(|result| {
            let (then, now) = (
                ran.iter().find(|check| check.id == result.id),
                named().find(|check| check.id == result.id),
            );
            then.zip(now)
                .is_some_and(|(then, now)| then.run == now.run && then.folder == now.folder)
        });
        results.extend(store.closing_judged(&plan.id, plan.version, task).await?);
        let mut checks = Vec::new();
        for check in named() {
            let result = Self::newest(&mut results, &check.id)?;
            let mut own =
                (results.iter()).filter(|r| r.id == check.id && r.run == ProofRun::Attempt);
            let earlier = own.find_map(|own| Some((own.witness.clone()?, own.basis.clone()?)));
            checks.push(Last {
                check,
                result,
                earlier,
            });
        }
        let folder = home.folder.as_ref().map_err(Self::again)?;
        Ok(Behind {
            content,
            uses,
            checks,
            place: self.place_of(folder, attempt.as_ref()).await?,
            stamp: &home.stamp,
        })
    }

    /// Every finished result of the checks of `attempt`'s own task.
    async fn judged_of(&self, attempt: &Attempt) -> Result<Vec<Judged>, RunsError> {
        let mut results = self.inner.store.attempt_judged(attempt).await?;
        // A run on several works' files together says what the branch took, so only one of a work
        // that entered it counts.
        if let Some(id) = &attempt.workspace_id
            && Self::applied(&self.inner.workspaces.get(id).await?)
            && let Some(run) = self.inner.store.combined_of(id).await?
            && let Some(at) = &run.finished_at
        {
            let own = run.checks.iter();
            let own = own.filter(|check| check.work == *id && check.task == attempt.task);
            results.extend(own.map(|check| Judged {
                id: check.id.clone(),
                run: ProofRun::Combined,
                outcome: check.outcome,
                proved_nothing: check.proved_nothing,
                head: Some(run.commit.clone()),
                basis: check.basis.clone(),
                witness: None,
                at: at.clone(),
            }));
        }
        Ok(results)
    }

    /// Takes the last of `results` that check `id` ended with.
    fn newest(results: &mut Vec<Judged>, id: &str) -> Result<Option<Judged>, RunsError> {
        let mut newest: Option<(i128, usize)> = None;
        for (at, result) in results.iter().enumerate().filter(|(_, r)| r.id == id) {
            let ended = Storage::instant(&result.at)?;
            if newest.is_none_or(|(last, _)| ended > last) {
                newest = Some((ended, at));
            }
        }
        Ok(newest.map(|(_, at)| results.swap_remove(at)))
    }

    /// Where the results of `attempt` have to hold: the person's folder once it has the work, and
    /// for an attempt that worked there; the work's own folder before that.
    async fn place_of(&self, shared: &Path, attempt: Option<&Attempt>) -> Result<Place, RunsError> {
        let shared = shared.to_path_buf();
        let Some((attempt, id)) = attempt.and_then(|a| Some((a, a.workspace_id.as_ref()?))) else {
            return Ok((shared, None));
        };
        let work = self.inner.workspaces.get(id).await?;
        let own = PathBuf::from(&work.folder);
        // While a check is tried there without the work, the folder's files are not the work's.
        let whole = own.is_dir() && !self.inner.workspaces.is_lent(id);
        Ok(match (Self::applied(&work), whole) {
            (true, _) => (shared, None),
            (false, true) => (own, None),
            (false, false) => (shared, work.result.or_else(|| attempt.commit.clone())),
        })
    }
}

impl Judged {
    /// What it stood on; for a result recorded before its basis was, the commit it ran on.
    fn stood_on(&self, stamp: &str) -> Option<Basis> {
        let of_commit = || Some(Basis::of_commit(self.head.as_deref()?, stamp));
        self.basis.clone().or_else(of_commit)
    }

    /// Whether files can take its proof away: what failed stays failed until it is checked again.
    fn can_age(&self) -> bool {
        ProofState::of(self.outcome, self.proved_nothing) == ProofState::Proven
    }
}

impl Behind<'_> {
    /// Adds to `asked` what its results have to be compared with.
    fn ask(&self, asked: &mut Asked) {
        for last in &self.checks {
            let Some(result) = last.result.as_ref().filter(|result| result.can_age()) else {
                continue;
            };
            if let Some(basis) = result.stood_on(self.stamp) {
                asked.add(&basis);
            }
            if let Some((_, basis)) = &last.earlier {
                asked.add(basis);
            }
        }
    }

    fn proof(&self, files: &Files) -> Result<TaskProof, RunsError> {
        let mut proofs = Vec::with_capacity(self.checks.len());
        for last in &self.checks {
            let stands = StandsOn::of(last.check, &self.content.writes, &self.uses);
            let stands = stands.map_err(RunsError::BadScope)?;
            proofs.push(self.judge(last, files, &stands)?);
        }
        Ok(TaskProof::of(self.content, proofs))
    }

    fn judge(
        &self,
        last: &Last<'_>,
        files: &Files,
        stands: &StandsOn<'_>,
    ) -> Result<CheckProof, RunsError> {
        let mut proof = CheckProof {
            id: last.check.id.clone(),
            state: ProofState::NotChecked,
            ran: None,
            outcome: None,
            commit: None,
            at: None,
            why: Vec::new(),
            others_changed: 0,
            witness: None,
        };
        let Some(result) = &last.result else {
            return Ok(proof);
        };
        proof.witness = result.witness.clone();
        proof.state = ProofState::of(result.outcome, result.proved_nothing);
        proof.ran = Some(result.run);
        proof.outcome = Some(result.outcome);
        proof.at = Some(result.at.clone());
        let basis = result.stood_on(self.stamp);
        proof.commit = basis.as_ref().map(|basis| basis.commit.clone());
        if !result.can_age() {
            return Ok(proof);
        }
        let Some(basis) = basis else {
            proof.state = ProofState::NeedsRecheck;
            proof.why = vec![Aged::gone()];
            return Ok(proof);
        };
        let now = match files.get(&self.place) {
            Some(Ok(now)) => now,
            Some(Err(error)) => return Err(RunsError::Unavailable(error.clone())),
            None => {
                return Err(RunsError::Unavailable(
                    "the files were not read in time".into(),
                ));
            }
        };
        if let Some((witness, then)) = &last.earlier
            && !now.changed(then, &witness.tests)
        {
            proof.witness = Some(witness.clone());
            if witness.proves_nothing() {
                proof.state = ProofState::ProvedNothing;
                return Ok(proof);
            }
        }
        let since = basis.since(now, stands, self.stamp);
        proof.others_changed = since.others;
        proof.state = match (since.why.is_empty(), since.others) {
            (false, _) => ProofState::NeedsRecheck,
            (true, 0) => ProofState::Proven,
            (true, _) => ProofState::ProvenEarlier,
        };
        proof.why = since.why;
        Ok(proof)
    }
}
