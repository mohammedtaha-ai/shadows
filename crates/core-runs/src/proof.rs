//! One job: what proves each acceptance item of a task, as the project stands now.
//!
//! It runs no check: the newest result of each is compared with the files that stand now.
use std::path::Path;

use core_db::Storage;
use core_plans::{TaskCheck, TaskContent, WorkflowId};
use core_projects::ProjectId;

use crate::basis::{Aged, Basis, FilesNow, StandsOn};
use crate::git::Git;
use crate::{Attempt, CheckOutcome, Runs, RunsError};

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
    pub(crate) at: String,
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
        let plan = self.plan(workflow, version).await?;
        let content = plan.tasks.iter().find(|row| row.content.number == task);
        let content = &content.ok_or(RunsError::NotFound)?.content;
        let store = &self.inner.store;
        let attempt = match store.newest_committed(workflow, task).await? {
            Some(attempt) => Some(attempt),
            // The person finished the work themselves.
            None => store.last_ended(workflow, task).await?,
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
        let checks = || content.contract.iter().flat_map(|c| &c.checks);
        results.retain(|result| {
            let (then, now) = (
                ran.iter().find(|check| check.id == result.id),
                checks().find(|check| check.id == result.id),
            );
            then.zip(now)
                .is_some_and(|(then, now)| then.run == now.run && then.folder == now.folder)
        });
        results.extend(store.closing_judged(workflow, version, task).await?);
        let mut now = self.files_now(&plan.project_id, attempt.as_ref()).await?;
        let values = self.check_values(&plan.project_id).await;
        let mut proofs = Vec::new();
        for check in checks() {
            let newest = Self::newest(&results, &check.id)?;
            let stands = StandsOn::of(check, &content.writes, &uses);
            let stands = stands.map_err(RunsError::BadScope)?;
            let judged = Self::judge(&check.id, newest, &mut now, &stands, values.stamp());
            proofs.push(judged.await?);
        }
        Ok(TaskProof::of(content, proofs))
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
                at: at.clone(),
            }));
        }
        Ok(results)
    }

    /// The last of `results` that check `id` ended with.
    fn newest<'a>(results: &'a [Judged], id: &str) -> Result<Option<&'a Judged>, RunsError> {
        let mut newest: Option<(i128, &Judged)> = None;
        for result in results.iter().filter(|result| result.id == id) {
            let at = Storage::instant(&result.at)?;
            if newest.is_none_or(|(last, _)| at > last) {
                newest = Some((at, result));
            }
        }
        Ok(newest.map(|(_, result)| result))
    }

    /// Where the results of `attempt` have to hold: the person's folder once it has the work, and
    /// for an attempt that worked there; the work's own folder before that.
    async fn files_now(
        &self,
        project: &ProjectId,
        attempt: Option<&Attempt>,
    ) -> Result<FilesNow, RunsError> {
        let shared = self.folder(project).await?;
        let at = |folder: &Path, commit| FilesNow {
            git: Git::at(folder),
            commit,
            seen: Default::default(),
        };
        let Some((attempt, id)) = attempt.and_then(|a| Some((a, a.workspace_id.as_ref()?))) else {
            return Ok(at(&shared, None));
        };
        let work = self.inner.workspaces.get(id).await?;
        let own = Path::new(&work.folder);
        Ok(match (Self::applied(&work), own.is_dir()) {
            (true, _) => at(&shared, None),
            (false, true) => at(own, None),
            (false, false) => at(&shared, work.result.or_else(|| attempt.commit.clone())),
        })
    }

    async fn judge(
        id: &str,
        newest: Option<&Judged>,
        now: &mut FilesNow,
        stands: &StandsOn<'_>,
        stamp: &str,
    ) -> Result<CheckProof, RunsError> {
        let mut proof = CheckProof {
            id: id.to_string(),
            state: ProofState::NotChecked,
            ran: None,
            outcome: None,
            commit: None,
            at: None,
            why: Vec::new(),
            others_changed: 0,
        };
        let Some(result) = newest else {
            return Ok(proof);
        };
        proof.state = ProofState::of(result.outcome, result.proved_nothing);
        proof.ran = Some(result.run);
        proof.outcome = Some(result.outcome);
        proof.at = Some(result.at.clone());
        let basis = match (&result.basis, &result.head) {
            (Some(basis), _) => Some(basis.clone()),
            (None, Some(head)) => Basis::of_commit(&now.git, head, stamp).await,
            (None, None) => None,
        };
        proof.commit = match &basis {
            Some(basis) => Some(basis.commit.clone()),
            None => result.head.clone(),
        };
        // Only a proof can age: what failed stays failed until it is checked again.
        if proof.state != ProofState::Proven {
            return Ok(proof);
        }
        let Some(basis) = basis else {
            proof.state = ProofState::NeedsRecheck;
            proof.why = vec![Aged::gone()];
            return Ok(proof);
        };
        let since = basis.since(now, stands, stamp).await;
        let since = since.map_err(RunsError::Unavailable)?;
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
