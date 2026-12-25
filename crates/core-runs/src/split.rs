//! One job: dividing a task of an approved version while the rest of its plan runs, and
//! closing it once its parts are done.
//!
//! Plans holds the parts and what each promises; Runs knows whether work on the task began,
//! so the command is here. A divided task needs its parts, like any other link, and Start
//! refuses it until they are done.
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::checks::{CheckFor, Holder};
use crate::model::{ClosingCheck, ClosingRun, ConfirmationState};
use crate::place::Ground;
use crate::{AttemptId, DoneBy, Runs, RunsError, TaskRun};
use core_db::{Actor, CommandContext};
use core_grants::Grant;
use core_plans::{Closing, Plan, SplitPart, SplitProposal, TaskCheck, TaskLabel, WorkflowId};

/// How long a caller that marks the last part done waits to hear how the task closed.
const HEARD_WITHIN: Duration = Duration::from_secs(40);

impl Runs {
    /// How `task` would divide by rule; nothing is written.
    pub async fn propose_split(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        count: Option<u32>,
    ) -> Result<SplitProposal, RunsError> {
        self.plan(workflow, version).await?;
        let proposal = self.inner.plans.propose_split(workflow, task, count).await;
        proposal.map_err(RunsError::from_split)
    }

    /// Divides `parts` off task `task`, which nothing has begun, and answers the version with
    /// them. Its parts start on the executor chosen for it.
    pub async fn split_task(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        parts: Vec<SplitPart>,
    ) -> Result<Plan, RunsError> {
        let input = serde_json::json!({
            "workflow": workflow, "version": version, "task": task, "parts": parts,
        });
        let command = CommandContext::user(command, "run.split", input);
        self.change_split(command, workflow, version, task, Some(parts), None)
            .await
    }

    /// Puts task `task` back together, while none of its parts has begun.
    pub async fn unsplit_task(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Plan, RunsError> {
        let input = serde_json::json!({
            "workflow": workflow, "version": version, "task": task,
        });
        let command = CommandContext::user(command, "run.unsplit", input);
        self.change_split(command, workflow, version, task, None, None)
            .await
    }

    /// `split_task` for a grant: the parts it names, or by rule in `count` parts.
    pub async fn split_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        count: Option<u32>,
        parts: Vec<SplitPart>,
    ) -> Result<Plan, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let parts = if parts.is_empty() {
            let proposal = self.inner.plans.propose_split(workflow, task, count).await;
            proposal.map_err(RunsError::from_split)?.parts
        } else {
            parts
        };
        let command = self.grant_command("run.split", workflow, &plan, task);
        self.change_split(
            command,
            workflow,
            plan.version,
            task,
            Some(parts),
            Some(grant.clone()),
        )
        .await
    }

    /// `unsplit_task` for a grant.
    pub async fn unsplit_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Plan, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let command = self.grant_command("run.unsplit", workflow, &plan, task);
        self.change_split(
            command,
            workflow,
            plan.version,
            task,
            None,
            Some(grant.clone()),
        )
        .await
    }

    /// An agent's call names no id: a second split of what is already divided is refused by
    /// what the task still holds.
    fn grant_command(
        &self,
        kind: &str,
        workflow: &WorkflowId,
        plan: &Plan,
        task: u32,
    ) -> CommandContext {
        CommandContext::user(
            format!("planner-split-{}", AttemptId::generate()),
            kind,
            serde_json::json!({ "workflow": workflow, "version": plan.version, "task": task }),
        )
    }

    async fn change_split(
        &self,
        command: CommandContext,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        parts: Option<Vec<SplitPart>>,
        grant: Option<Grant>,
    ) -> Result<Plan, RunsError> {
        self.inner
            .store
            .change_split(command, workflow.clone(), version, task, parts, grant)
            .await?;
        self.read_plan(workflow).await
    }

    /// Closes the divided task `part` belongs to when every part is done: marked done when
    /// nothing is left of it or its own checks pass. What an executor must still do waits for one.
    pub(crate) async fn part_done(&self, workflow: &WorkflowId, version: i64, part: u32) {
        let Some((task, _)) = TaskLabel(part).part_of() else {
            return;
        };
        if let Err(error) = self.close_split(workflow, version, task).await {
            tracing::warn!(%workflow, task, %error, "runs.split_not_closed");
        }
    }

    /// Runs the checks task `task` kept again, or marks it done when it kept nothing.
    pub fn close_split<'a>(
        &'a self,
        workflow: &'a WorkflowId,
        version: i64,
        task: u32,
    ) -> Pin<Box<dyn Future<Output = Result<TaskRun, RunsError>> + Send + 'a>> {
        // Boxed: marking the task done comes back here for a part's mark.
        Box::pin(async move {
            let plan = self.plan(workflow, version).await?;
            let Some(closing) = plan.closing(task) else {
                return Err(RunsError::SplitRefused(format!(
                    "{} was not divided",
                    TaskLabel(task)
                )));
            };
            let waits = (self.needs(&plan, task).await?.iter()).any(|need| !need.done);
            let done = self.inner.store.mark(workflow, version, task).await?;
            if waits || done.is_some_and(|mark| mark.done) {
                return self.task(workflow, version, task).await;
            }
            match closing {
                Closing::Work => {}
                Closing::Nothing => {
                    self.mark_closed(&plan, task, "its parts are done").await?;
                }
                Closing::Checks(checks) => {
                    let begun = (self.inner.store)
                        .begin_closing(workflow, version, task, &checks)
                        .await?;
                    if begun {
                        let runs = self.clone();
                        tokio::spawn(async move { runs.run_closing(plan, task, checks).await });
                    }
                }
            }
            self.task(workflow, version, task).await
        })
    }

    async fn mark_closed(&self, plan: &Plan, task: u32, reason: &str) -> Result<(), RunsError> {
        self.mark(
            format!("split-close-{}", AttemptId::generate()),
            &plan.id,
            plan.version,
            task,
            true,
            Some(reason.into()),
            (DoneBy::Shadows, Actor::system()),
        )
        .await
        .map(|_| ())
    }

    async fn check_closing(
        &self,
        plan: &Plan,
        ground: &Ground,
        task: u32,
        checks: &[TaskCheck],
    ) -> Result<(), RunsError> {
        let work = CheckFor::Closing { plan, task };
        self.wait_for_quiet(&work, ground).await?;
        let lock = self.checking_lock(&plan.project_id).await;
        let _held = lock.lock().await;
        let _holding = self.hold_checks(&plan.project_id, Holder::Task(task));
        for (ordinal, check) in checks.iter().enumerate() {
            let result = self.run_check(&work, ground, task, ordinal, check).await?;
            (self.inner.store)
                .finish_closing(plan, task, &check.id, result)
                .await?;
        }
        Ok(())
    }

    async fn run_closing(&self, plan: Plan, task: u32, checks: Vec<TaskCheck>) {
        let ended = async {
            let (ground, made) = self.closing_ground(&plan, task).await?;
            let checked = self.check_closing(&plan, &ground, task, &checks).await;
            if let Some(made) = made
                && let Err(error) = self.inner.workspaces.discard(&made).await
            {
                tracing::warn!(prepared = %made, %error, "runs.closing_folder_left");
            }
            checked?;
            let ended = (self.inner.store)
                .closing_checks(&plan.id, plan.version, task)
                .await?;
            let reason = match Self::closing_state(&ended) {
                ConfirmationState::NotPassed => return Ok(()),
                ConfirmationState::ProvedNothing => {
                    "its parts are done; its own checks ended well and ran no test"
                }
                ConfirmationState::PartlyProved => {
                    "its parts are done and no check of its own failed; some ran no test"
                }
                _ => "its parts are done and its own checks passed",
            };
            // The checks took a while: a part may be open again, or the task judged already.
            let waits = (self.needs(&plan, task).await?.iter()).any(|need| !need.done);
            let mark = self.inner.store.mark(&plan.id, plan.version, task).await?;
            if !waits && !mark.is_some_and(|mark| mark.done) {
                self.mark_closed(&plan, task, reason).await?;
            }
            Ok::<(), RunsError>(())
        };
        if let Err(error) = ended.await {
            tracing::warn!(workflow = %plan.id, task, %error, "runs.split_closing_failed");
            let why = error.to_string();
            if let Err(error) = self.inner.store.abandon_closing(&plan, task, &why).await {
                tracing::warn!(%error, "runs.split_abandon_failed");
            }
        }
    }

    /// Where the checks a divided task kept stand, from their rows.
    pub(crate) fn closing_state(checks: &[ClosingCheck]) -> ConfirmationState {
        if checks.is_empty() {
            ConfirmationState::Waiting
        } else if checks.iter().any(|check| check.outcome.is_none()) {
            ConfirmationState::Running
        } else {
            let ended = checks.iter();
            ConfirmationState::of(ended.map(|c| (c.outcome, c.proved_nothing == Some(true))))
        }
    }

    /// Runs again the closing checks a stopped daemon left unfinished.
    pub(crate) async fn recover_closings(&self) {
        let left = match self.inner.store.unfinished_closings().await {
            Ok(left) => left,
            Err(error) => {
                tracing::warn!(%error, "runs.recover_closings_failed");
                return;
            }
        };
        for (workflow, version, task) in left {
            if let Err(error) = self.close_split(&workflow, version, task).await {
                tracing::warn!(%workflow, task, %error, "runs.recover_closing_failed");
            }
        }
    }

    /// Where the checks a divided task kept stand; none for a task that kept no check alone.
    pub(crate) async fn closing_run(
        &self,
        plan: &Plan,
        task: u32,
    ) -> Result<Option<ClosingRun>, RunsError> {
        let Some(Closing::Checks(_)) = plan.closing(task) else {
            return Ok(None);
        };
        let checks = (self.inner.store)
            .closing_checks(&plan.id, plan.version, task)
            .await?;
        let state = Self::closing_state(&checks);
        Ok(Some(ClosingRun { state, checks }))
    }

    /// Whether Shadows closes `task` itself, so no executor is wanted for it.
    pub(crate) async fn closes_itself(&self, plan: &Plan, task: u32) -> Result<bool, RunsError> {
        Ok(match plan.closing(task) {
            None | Some(Closing::Work) => false,
            Some(Closing::Nothing) => true,
            Some(Closing::Checks(_)) => (self.closing_run(plan, task).await?)
                .is_none_or(|run| run.state != ConfirmationState::NotPassed),
        })
    }

    /// The divided task `part` belongs to once all its parts are done, waiting a short while
    /// for its own checks to end.
    pub(crate) async fn closed_by(
        &self,
        workflow: &WorkflowId,
        version: i64,
        part: u32,
    ) -> Result<Option<TaskRun>, RunsError> {
        let Some((task, _)) = TaskLabel(part).part_of() else {
            return Ok(None);
        };
        let until = tokio::time::Instant::now() + HEARD_WITHIN;
        loop {
            let run = self.task(workflow, version, task).await?;
            if run.needs.iter().any(|need| !need.done) {
                return Ok(None);
            }
            let running = (run.closing.as_ref())
                .is_some_and(|closing| closing.state == ConfirmationState::Running);
            if run.done || !running || tokio::time::Instant::now() > until {
                return Ok(Some(run));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
}
