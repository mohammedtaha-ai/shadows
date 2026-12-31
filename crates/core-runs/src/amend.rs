//! One job: carrying an attempt on with the Planner's addition.
//!
//! An addition is a new attempt on the same executor thread: the committed
//! attempt waiting for the Planner's judgment is released into it, and its
//! turn runs through the same `run_turn` Start uses. The plan version never
//! changes. A task takes `ADDITIONS` additions after its Start; the next one
//! stops the task, which goes back to the person.
use crate::git::Git;
use crate::store::Continued;
use crate::{Attempt, Runs, RunsError};
use core_grants::Grant;
use core_plans::WorkflowId;

/// How many additions a task takes after its Start; the next one stops it.
pub(crate) const ADDITIONS: u32 = 3;

/// The turn an addition sends the executor.
const ADDITION: &str = "The Planner reviewed your commit {sha} for task {n} and asks for more:

{addition}

This addition is a new attempt with its own saved context: call task_brief first. Do it inside \
the task's writes, then commit again as before: {commit}";

impl Runs {
    /// Sends the executor of task `task` the Planner's `addition`: the
    /// committed attempt waiting for judgment carries on as a new attempt in
    /// the same session. The fourth addition after a Start stops the task.
    pub async fn amend(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        addition: String,
    ) -> Result<Attempt, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let addition = addition.trim().to_string();
        if addition.is_empty() {
            return Err(RunsError::EmptyAddition);
        }
        let asked_by = self.asked_by(grant).await?;
        let begun_by = self.inner.turns.begun_by(asked_by.as_ref()).await?;
        self.carries_on(grant, workflow).await?;
        let thread = self
            .attempts(workflow, plan.version, task)
            .await?
            .into_iter()
            .next()
            .map(|a| a.thread_id);
        let lock = match &thread {
            Some(thread) => Some(self.message_lock(thread).await),
            None => None,
        };
        let held = match &lock {
            Some(lock) => Some(lock.lock().await),
            None => None,
        };
        if self
            .inner
            .store
            .pending_for_task(workflow, plan.version, task)
            .await?
        {
            return Err(RunsError::AgentAnswering { task });
        }
        let (awaiting, _) = self
            .inner
            .store
            .awaiting(workflow, plan.version, task)
            .await?
            .ok_or(RunsError::NotAwaiting { task })?;
        let spent = self
            .inner
            .store
            .additions_since_start(workflow, plan.version, task)
            .await?;
        if spent >= ADDITIONS {
            drop(held);
            let stopped = self.stop(&awaiting).await?;
            tracing::info!(%workflow, task, "runs.additions_spent");
            self.record_lesson(&plan, &stopped).await;
            return Err(RunsError::AdditionsSpent { task });
        }
        let previous = self.inner.store.get(&awaiting).await?;
        let start_head = Git::at(&self.attempt_folder(&previous).await?).head().await;
        let next = self
            .inner
            .store
            .continue_attempt(
                &awaiting,
                Continued {
                    origin: crate::AttemptOrigin::Planner,
                    command_id: format!("amend-{}", crate::AttemptId::generate()),
                    addition: addition.clone(),
                    start_head,
                },
            )
            .await?;
        let prompt = ADDITION
            .replace("{commit}", crate::COMMIT)
            .replace("{sha}", previous.commit.as_deref().unwrap_or_default())
            .replace("{n}", &core_plans::TaskLabel(task).to_string())
            .replace("{addition}", &addition);
        drop(held);
        self.run_turn(next, prompt, begun_by).await
    }
}
