//! One job: scoped grant calls on a project's tasks.
//!
//! The Planner starts a task and marks it done through the same `start` and
//! `mark_done` the HTTP routes call; only its grant is checked here. After a
//! done mark it hears which group of tasks may start next, and starts them on
//! its own.
use crate::diff::MAX_LINES;
use crate::model::{Attempt, AttemptFile, AttemptId, DoneMark, FileDiff};
use crate::{Runs, RunsError};
use core_grants::{Grant, GrantKind};
use core_operations::OperationId;
use core_plans::{Plan, WorkflowId};

impl Runs {
    /// Lists held scopes throughout the plan's version history.
    pub async fn live_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
    ) -> Result<Vec<crate::LiveAttempt>, RunsError> {
        let plan = self.seen_plan(grant, workflow).await?;
        let versions = self
            .inner
            .plans
            .plan(&plan.plan_id)
            .await
            .map_err(RunsError::from_plans)?;
        let workflows = versions
            .versions
            .into_iter()
            .map(|v| v.workflow_id)
            .collect::<Vec<_>>();
        let mut live = Vec::new();
        for (attempt, conflict) in self.inner.store.live(&workflows).await? {
            let version = self.read_plan(&attempt.workflow_id).await?;
            live.push(crate::LiveAttempt {
                title: version
                    .tasks
                    .iter()
                    .find(|task| task.content.number == attempt.task)
                    .map(|task| task.content.title.clone())
                    .unwrap_or_else(|| format!("{}", core_plans::TaskLabel(attempt.task))),
                attempt_id: attempt.id,
                workflow_id: attempt.workflow_id,
                version: attempt.version,
                task: attempt.task,
                number: attempt.number,
                state: attempt.state,
                commit: attempt.commit,
                conflict,
                started_at: attempt.started_at,
            });
        }
        Ok(live)
    }

    /// The newest committed attempt, after the same project grant check as Start.
    async fn planner_commit(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<AttemptId, RunsError> {
        let plan = self.seen_plan(grant, workflow).await?;
        self.attempts(workflow, plan.version, task)
            .await?
            .into_iter()
            .find(|attempt| attempt.commit.is_some())
            .map(|attempt| attempt.id)
            .ok_or(RunsError::NotFound)
    }

    /// The route's diff, with a total patch budget for the Planner's answer.
    pub async fn diff_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Vec<FileDiff>, RunsError> {
        let attempt = self.planner_commit(grant, workflow, task).await?;
        let mut files = self.diff(&attempt).await?;
        let mut kept = 0;
        let mut full = false;
        for file in &mut files {
            let lines = file.patch.lines().count();
            if full || kept + lines > MAX_LINES {
                full = true;
                file.patch = "[not shown: read it with task_file]".into();
            } else {
                kept += lines;
            }
        }
        Ok(files)
    }

    /// Any file inside the task's writes as its latest committed attempt holds it.
    pub async fn file_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        path: &str,
    ) -> Result<AttemptFile, RunsError> {
        let attempt = self.planner_commit(grant, workflow, task).await?;
        self.file(&attempt, path).await
    }

    /// The plan version `workflow` for whoever may look at it: a Planner, an external agent, or
    /// the person's assistant.
    pub(crate) async fn seen_plan(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
    ) -> Result<Plan, RunsError> {
        if grant.kind != GrantKind::Assistant {
            return self.planner_plan(grant, workflow).await;
        }
        let plan = self.read_plan(workflow).await?;
        if plan.project_id != grant.project_id {
            return Err(RunsError::NotFound);
        }
        Ok(plan)
    }

    /// The plan version `workflow` for a Planner or external project grant.
    pub(crate) async fn planner_plan(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
    ) -> Result<Plan, RunsError> {
        if !matches!(grant.kind, GrantKind::Thread | GrantKind::Project) {
            return Err(RunsError::NotFound);
        }
        let plan = self.read_plan(workflow).await?;
        if plan.project_id != grant.project_id {
            return Err(RunsError::NotFound);
        }
        Ok(plan)
    }

    /// Reads Start's answer for one task of a plan in the Planner's project.
    pub async fn start_status_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<crate::StartAnswer, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        if !plan.tasks.iter().any(|item| item.content.number == task) {
            return Err(RunsError::NotFound);
        }
        self.start_answer(&plan, task).await
    }

    /// The Planner conversation behind `grant` now carries the plan version on, so it hears how
    /// its tasks end.
    pub(crate) async fn carries_on(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
    ) -> Result<(), RunsError> {
        match (&grant.kind, &grant.thread_id) {
            (GrantKind::Thread, Some(thread)) => self.inner.store.conduct(workflow, thread).await,
            _ => Ok(()),
        }
    }

    /// Starts the task on its saved choice, using Start's admission checks.
    pub async fn start_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<Attempt, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let command = format!("planner-start-{}", AttemptId::generate());
        let asked_by = self.asked_by(grant).await?;
        let begun_by = self.inner.turns.begun_by(asked_by.as_ref()).await?;
        self.carries_on(grant, workflow).await?;
        self.start_with(command, workflow, plan.version, task, false, begun_by)
            .await
    }

    /// The Planner's running turn that makes this call; an external agent has no turn of ours.
    pub(crate) async fn asked_by(&self, grant: &Grant) -> Result<Option<OperationId>, RunsError> {
        match (&grant.kind, &grant.thread_id) {
            (GrantKind::Thread, Some(thread)) => {
                Ok(self.inner.operations.running_for(thread).await?)
            }
            _ => Ok(None),
        }
    }

    /// One executor for every task of `tasks`, under the caller's `command_id`: a retry with the
    /// same tasks and choice replays them all, other tasks or another choice is CommandConflict.
    pub async fn set_executor_for(
        &self,
        grant: &Grant,
        command_id: String,
        workflow: &WorkflowId,
        tasks: &[u32],
        input: crate::ExecutorInput,
    ) -> Result<Vec<crate::ExecutorChoice>, RunsError> {
        self.planner_plan(grant, workflow).await?;
        self.inner.store.grant_live(grant).await?;
        self.save_executors(command_id, workflow, tasks, input, Some(grant))
            .await
            .map_err(|error| match error {
                RunsError::Superseded => RunsError::NotFound,
                other => other,
            })
    }

    /// The newest committed attempt's checks and where its confirmation stands, for its
    /// Planner. What a passed check printed is left out: it says nothing more to judge by.
    pub async fn checks_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
    ) -> Result<crate::AttemptChecks, RunsError> {
        let plan = self.seen_plan(grant, workflow).await?;
        let id = self
            .inner
            .store
            .latest_committed(workflow, plan.version, task)
            .await?
            .ok_or(RunsError::NotFound)?;
        let mut checks = self.attempt_checks(&id).await?;
        for check in &mut checks.checks {
            if check.outcome == Some(crate::CheckOutcome::Passed) {
                check.output = None;
            }
        }
        Ok(checks)
    }

    /// Starts a recheck of the project of a plan in the grant's project; its result goes to
    /// the asker: the Planner's thread, or the external agent's report rows.
    pub async fn recheck_project_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
    ) -> Result<crate::ProjectRecheck, RunsError> {
        self.planner_plan(grant, workflow).await?;
        let command = format!("planner-recheck-{}", AttemptId::generate());
        let (asker, asker_grant) = match grant.kind {
            GrantKind::Thread => (grant.thread_id.clone(), None),
            GrantKind::Project => (None, Some(grant.id.clone())),
            GrantKind::Executor
            | GrantKind::Designer
            | GrantKind::Reader
            | GrantKind::Assistant => (None, None),
        };
        self.ask_project_recheck(command, workflow, asker, asker_grant)
            .await
    }

    /// Marks a task for the Planner and answers the group that may start next.
    pub async fn mark_done_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        done: bool,
        reason: Option<String>,
    ) -> Result<DoneMark, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let command = format!("planner-mark-{}", AttemptId::generate());
        let mut run = self
            .mark_done(command, workflow, plan.version, task, done, reason)
            .await?;
        self.carries_on(grant, workflow).await?;
        // The Planner just read them in the notice.
        if let Some(latest) = &mut run.latest {
            latest.report = None;
            latest.addition = None;
        }
        let whole = if done {
            self.closed_by(workflow, plan.version, task).await?
        } else {
            None
        };
        let next = if done {
            self.ready_group(&plan).await?
        } else {
            Vec::new()
        };
        Ok(DoneMark {
            task: run,
            next,
            whole,
            started: Vec::new(),
        })
    }

    /// Marks a task done and starts what that freed, each start with its own admission: one
    /// that is refused says why and stops no other.
    pub async fn mark_done_and_go_on(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        reason: Option<String>,
    ) -> Result<DoneMark, RunsError> {
        let mut mark = (self.mark_done_for(grant, workflow, task, true, reason)).await?;
        for next in &mark.next {
            let started = self.start_for(grant, workflow, next.task).await;
            mark.started.push(crate::StartedTask {
                task: next.task,
                refused: started.as_ref().err().map(ToString::to_string),
                attempt_id: started.ok().map(|attempt| attempt.id),
            });
        }
        Ok(mark)
    }
}
