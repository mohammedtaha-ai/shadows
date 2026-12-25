//! One job: taking finished works into the person's branch, their checks passed first.
//!
//! What was checked is what is applied. When the works together are not the very files each one
//! passed its checks on, the checks run on the combined files, and only then does the branch
//! move. The person alone can take a result over a check that did not pass, by naming that run.
use std::path::Path;

use core_plans::{TaskLabel, WorkflowId};
use core_workspaces::{
    ApplyOutcome, CheckEnd, CheckFact, Despite, Held, Prepared, PreparedId, WorkspaceId,
    WorkspacesError,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::basis::Basis;
use crate::checks::Ran;
use crate::{Attempt, CheckOutcome, ConfirmationState, Runs, RunsError, StandsOver};

/// What accepting a prepared result came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Accepting {
    Applied {
        commit: String,
        works: Vec<WorkspaceId>,
    },
    Held {
        reason: Held,
    },
    /// The combined files are not the ones that were checked: their checks run now. Each work's
    /// own row then says applied, or ready with a reason.
    Checking,
}

/// The person's word over one run of checks that did not all pass.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DespiteChecks {
    /// The run that did not pass, as `combined_checks` names it.
    pub run: String,
    /// The combined commit it ran on.
    pub commit: String,
    /// Why the result is taken all the same, in one line.
    pub reason: String,
}

/// The checks of the works a prepared result takes, run on their files together.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CombinedChecks {
    pub id: String,
    pub prepared: PreparedId,
    pub commit: String,
    /// Those files as one id.
    pub tree: String,
    pub started_at: String,
    /// Null while they run, and for good when Shadows stopped before they ended.
    #[schema(required)]
    pub finished_at: Option<String>,
    pub checks: Vec<CombinedCheck>,
}

impl CombinedChecks {
    /// Whether every check of `work` passed, on the files `tree`.
    fn passed(&self, work: &WorkspaceId, tree: &str) -> bool {
        let of = || self.checks.iter().filter(|check| check.work == *work);
        self.finished_at.is_some()
            && self.tree == tree
            && of().next().is_some()
            && of().all(|check| check.end() == CheckEnd::Passed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CombinedCheck {
    /// The work it judges.
    pub work: WorkspaceId,
    pub workflow_id: WorkflowId,
    /// The task that names it.
    pub task: u32,
    pub id: String,
    pub run: Vec<String>,
    pub outcome: CheckOutcome,
    /// It ended well and judged nothing.
    pub proved_nothing: bool,
    #[schema(required)]
    pub exit_code: Option<i32>,
    pub output: String,
    pub truncated: bool,
    /// Null in a run from before it was kept.
    #[serde(default)]
    #[schema(required)]
    pub basis: Option<Basis>,
}

impl CombinedCheck {
    fn of(attempt: &Attempt, work: &WorkspaceId, ran: Ran) -> Self {
        Self {
            work: work.clone(),
            workflow_id: attempt.workflow_id.clone(),
            task: ran.task,
            id: ran.check.id,
            run: ran.check.run,
            outcome: ran.result.outcome,
            proved_nothing: ran.result.proved_nothing,
            exit_code: ran.result.exit_code,
            output: ran.result.output,
            truncated: ran.result.truncated,
            basis: ran.result.basis,
        }
    }

    fn end(&self) -> CheckEnd {
        match self.outcome {
            // A `contract` check that could not run is stored as one that proved nothing.
            CheckOutcome::NotRun => CheckEnd::NotRun,
            _ if self.proved_nothing => CheckEnd::ProvedNothing,
            CheckOutcome::Passed => CheckEnd::Passed,
            _ => CheckEnd::Failed,
        }
    }

    /// Each check as a held work names it: with its task when checks of several ran.
    pub(crate) fn facts(checks: &[Self]) -> Vec<(WorkspaceId, CheckFact)> {
        let task = |check: &Self| (check.workflow_id.clone(), check.task);
        let several = checks.windows(2).any(|two| task(&two[0]) != task(&two[1]));
        let named = |check: &Self| match several {
            true => format!("{} {}", TaskLabel(check.task), check.id),
            false => check.id.clone(),
        };
        let fact = |check: &Self| {
            let (name, end) = (named(check), check.end());
            (check.work.clone(), CheckFact { name, end })
        };
        checks.iter().map(fact).collect()
    }
}

impl From<ApplyOutcome> for Accepting {
    fn from(outcome: ApplyOutcome) -> Self {
        match outcome {
            ApplyOutcome::Applied { commit, works } => Self::Applied { commit, works },
            ApplyOutcome::Held { reason } => Self::Held { reason },
        }
    }
}

impl Runs {
    /// Takes a prepared result into the person's branch: at once when every work passed its
    /// checks on these very files, else once they pass on them here. Then it answers `Checking`
    /// and goes on alone, and each work's row says what it came to.
    pub async fn accept(&self, command: String, id: &PreparedId) -> Result<Accepting, RunsError> {
        let works = &self.inner.workspaces;
        // Two presses are one run of the checks.
        let deciding = self.inner.accepting.lock().await;
        let prepared = match works.prepared(id).await {
            Ok(prepared) => prepared,
            // Taken already, perhaps by this very command: `apply` answers for both.
            Err(WorkspacesError::PrepareAgain(_)) => {
                return Ok(works.apply(command, id).await?.into());
            }
            Err(error) => return Err(error.into()),
        };
        for work in &prepared.takes {
            if works.get(work).await?.reason == Some(Held::Checking) {
                return Ok(Accepting::Checking);
            }
        }
        let due = self.due_on(&prepared).await?;
        if due.is_empty() {
            return Ok(works.apply(command, id).await?.into());
        }
        for work in &prepared.takes {
            works.hold(work, Held::Checking).await?;
        }
        drop(deciding);
        let this = self.clone();
        tokio::spawn(async move {
            let ended = this.check_together(&prepared, &due).await;
            this.take_checked(command, &prepared, ended).await;
        });
        Ok(Accepting::Checking)
    }

    /// Takes a prepared result although checks did not pass on it, by the person's word. The
    /// word names the run it is over: refused when the checks ran again since, or ran on
    /// another commit.
    pub async fn accept_despite(
        &self,
        command: String,
        id: &PreparedId,
        despite: DespiteChecks,
    ) -> Result<Accepting, RunsError> {
        let _deciding = self.inner.accepting.lock().await;
        let store = &self.inner.store;
        let run = store.combined_run(&despite.run).await?;
        let refuse = |why: &str| Err(WorkspacesError::PrepareAgain(why.into()).into());
        if run.prepared != *id || run.commit != despite.commit {
            return refuse("those checks ran on another combined result");
        }
        if run.finished_at.is_none() {
            return refuse("those checks have not ended");
        }
        let mut works: Vec<WorkspaceId> = Vec::new();
        for check in &run.checks {
            if !works.contains(&check.work) {
                works.push(check.work.clone());
            }
        }
        for work in &works {
            let now = store.combined_of(work).await?;
            if now.is_some_and(|now| now.id != run.id) {
                return refuse("its checks ran again since: look at what they say now");
            }
        }
        let facts = CombinedCheck::facts(&run.checks);
        let checks = works.into_iter().map(|work| {
            let of = facts
                .iter()
                .filter(|(of, fact)| *of == work && fact.end != CheckEnd::Passed);
            let names = of.map(|(_, fact)| fact.name.clone()).collect();
            (work, names)
        });
        let despite = Despite {
            reason: despite.reason,
            checks: checks.collect(),
        };
        // The done marks first: one that says less than was proved is mended here, but nothing
        // would mend one that still reads as proved when Shadows stops in between.
        let before = self.restand(&run).await?;
        let works = &self.inner.workspaces;
        let ended = works.apply_despite(command, id, despite).await;
        if !matches!(ended, Ok(ApplyOutcome::Applied { .. })) {
            for (attempt, over) in &before {
                store.set_stands_over(attempt, *over).await?;
            }
        }
        Ok(ended?.into())
    }

    /// Makes the done mark of each task `run` judged stand over what it came to there. Answers
    /// what they stood over before.
    async fn restand(&self, run: &CombinedChecks) -> Result<Vec<(Attempt, StandsOver)>, RunsError> {
        let store = &self.inner.store;
        let mut before: Vec<(Attempt, StandsOver)> = Vec::new();
        for check in &run.checks {
            let Some(attempt) = store.judged_at(&check.work).await? else {
                continue;
            };
            if before.iter().any(|(known, _)| known.id == attempt.id) {
                continue;
            }
            let of = run.checks.iter().filter(|other| other.work == check.work);
            let ends = of.map(|check| (Some(check.outcome), check.proved_nothing));
            let over = StandsOver::from(ConfirmationState::of(ends));
            let mark = store.mark(&attempt.workflow_id, attempt.version, attempt.task);
            if let Some(mark) = mark.await?.filter(|mark| mark.done) {
                store.set_stands_over(&attempt, over).await?;
                before.push((attempt, mark.stands_over));
            }
        }
        Ok(before)
    }

    /// The newest run of a work's checks on files combined with others; none when there was none.
    pub async fn combined_checks(
        &self,
        work: &WorkspaceId,
    ) -> Result<Option<CombinedChecks>, RunsError> {
        self.inner.workspaces.get(work).await?;
        self.inner.store.combined_of(work).await
    }

    /// The attempts that judge the works `prepared` takes and whose checks must run on it: every
    /// work that did not pass all of them on these very files, alone or in an earlier run.
    pub(crate) async fn due_on(
        &self,
        prepared: &Prepared,
    ) -> Result<Vec<(WorkspaceId, Attempt)>, RunsError> {
        let mut due = Vec::new();
        for id in &prepared.takes {
            let Some(attempt) = self.inner.store.judged_at(id).await? else {
                continue;
            };
            let work = self.inner.workspaces.get(id).await?;
            let own = self.attempt_checks_of(&attempt).await?.confirmation;
            if own.state == ConfirmationState::None {
                continue;
            }
            let alone = work.result_tree.as_deref() == Some(prepared.tree.as_str())
                && own.state == ConfirmationState::Passed
                && own.head == work.result;
            let together = match self.inner.store.combined_of(id).await? {
                Some(run) => run.passed(id, &prepared.tree),
                None => false,
            };
            if !alone && !together {
                due.push((id.clone(), attempt));
            }
        }
        Ok(due)
    }

    /// Runs the checks of `due` on the combined files, one work after another, and keeps what
    /// they said.
    pub(crate) async fn check_together(
        &self,
        prepared: &Prepared,
        due: &[(WorkspaceId, Attempt)],
    ) -> Result<Vec<CombinedCheck>, RunsError> {
        let store = &self.inner.store;
        let run = store.begin_combined(prepared, due).await?;
        let works = &self.inner.workspaces;
        let folder = works.prepared_folder(&prepared.id).await?;
        let ran = self.run_each(due, &folder).await;
        // A build can fill it, and the result is a commit: nobody needs the folder any more.
        if let Err(error) = works.leave_folder(&prepared.id).await {
            tracing::warn!(prepared = %prepared.id, %error, "runs.checked_folder_left");
        }
        let checks = ran?;
        store.finish_combined(&run, &checks).await?;
        Ok(checks)
    }

    async fn run_each(
        &self,
        due: &[(WorkspaceId, Attempt)],
        folder: &Path,
    ) -> Result<Vec<CombinedCheck>, RunsError> {
        let mut checks = Vec::new();
        for (work, attempt) in due {
            let ran = self.checks_on(attempt, folder).await?;
            checks.extend(
                ran.into_iter()
                    .map(|ran| CombinedCheck::of(attempt, work, ran)),
            );
        }
        Ok(checks)
    }

    /// Applies what passed its checks, else writes on every work it takes why it waits.
    async fn take_checked(
        &self,
        command: String,
        prepared: &Prepared,
        ended: Result<Vec<CombinedCheck>, RunsError>,
    ) {
        let failed = |error: String| Held::Failed { message: error };
        let works = &self.inner.workspaces;
        let held = match ended {
            Ok(checks) => {
                let facts = CombinedCheck::facts(&checks).into_iter();
                Held::of_checks(&Vec::from_iter(facts.map(|(_, fact)| fact)))
            }
            Err(error) => Some(failed(error.to_string())),
        };
        let reason = match held {
            Some(reason) => reason,
            None => match works.apply(command, &prepared.id).await {
                // What was in the way is on each work's row already.
                Ok(_) => return,
                Err(WorkspacesError::PrepareAgain(_)) => Held::BranchMoved,
                Err(error) => failed(error.to_string()),
            },
        };
        for work in &prepared.takes {
            self.say_held(work, reason.clone()).await;
        }
    }

    pub(crate) async fn say_held(&self, work: &WorkspaceId, reason: Held) {
        if let Err(error) = self.inner.workspaces.hold(work, reason).await {
            tracing::error!(%work, %error, "runs.reason_not_kept");
        }
    }
}
