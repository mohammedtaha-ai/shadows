//! Usage of an attempt's own executor turn, rolled up over its plan version.
use std::path::Path;

use core_db::Storage;
use core_grants::Grant;
use core_plans::WorkflowId;
use shadows_agent::Spent;

use crate::{Attempt, AttemptUsage, PlanUsage, Runs, RunsError, TaskUsage};

impl Runs {
    /// Attempt usage in task order, with each task's newest attempt first.
    pub async fn plan_usage(
        &self,
        workflow: &WorkflowId,
        version: i64,
    ) -> Result<PlanUsage, RunsError> {
        let plan = self.plan(workflow, version).await?;
        let cwd = match self.folder(&plan.project_id).await {
            Ok(path) => Some(path),
            Err(RunsError::NotGit) => None,
            Err(error) => return Err(error),
        };
        let mut usage = PlanUsage {
            tasks: Vec::with_capacity(plan.tasks.len()),
            total: Spent::default(),
            partial: false,
            unknown: 0,
        };
        for task in plan.tasks {
            let task = task.content.number;
            let mut attempts = Vec::new();
            for attempt in self.attempts(workflow, version, task).await? {
                let read = self.attempt_usage(attempt, cwd.as_deref()).await?;
                usage.partial |= read.partial;
                if let Some(tokens) = read.spent.tokens {
                    *usage.total.tokens.get_or_insert_default() += tokens;
                    if let Some(calls) = read.spent.tool_calls {
                        let total = usage.total.tool_calls.get_or_insert(0);
                        *total = total.saturating_add(calls);
                    }
                } else {
                    usage.unknown = usage.unknown.saturating_add(1);
                }
                attempts.push(read);
            }
            usage.tasks.push(TaskUsage { task, attempts });
        }
        Ok(usage)
    }

    pub async fn plan_usage_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
    ) -> Result<PlanUsage, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        self.plan_usage(workflow, plan.version).await
    }

    async fn attempt_usage(
        &self,
        attempt: Attempt,
        cwd: Option<&Path>,
    ) -> Result<AttemptUsage, RunsError> {
        let sampled_at = Storage::now();
        let operation = if let Some(id) = &attempt.operation_id {
            self.inner
                .turns
                .operations(&attempt.thread_id)
                .await
                .map_err(|error| RunsError::Unavailable(error.to_string()))?
                .into_iter()
                .find(|op| &op.id == id)
        } else {
            None
        };
        let time = |value: Option<&str>| value.map(Storage::instant).transpose();
        let started = time(operation.as_ref().and_then(|op| op.started_at.as_deref()))?;
        let finished = time(operation.as_ref().and_then(|op| op.finished_at.as_deref()))?;
        let partial = operation.is_some_and(|op| op.status_kind == "Running");
        let spent = match (cwd, started) {
            (Some(cwd), Some(started)) if partial || finished.is_some() => {
                // A later turn can write to this file once the sampled turn ends.
                let until = match finished {
                    Some(finished) => finished,
                    None => Storage::instant(&sampled_at)?,
                };
                self.transcript_usage(&attempt, cwd, started, until).await?
            }
            _ => Spent::default(),
        };
        let checks = self.inner.store.check_results(&attempt.id).await?;
        let mut first_check = None;
        let mut last_check = None;
        let mut unfinished = false;
        for check in checks {
            if let Some(at) = time(check.started_at.as_deref())? {
                first_check = first_check.into_iter().chain([at]).min();
                unfinished |= check.finished_at.is_none();
            }
            if let Some(at) = time(check.finished_at.as_deref())? {
                last_check = last_check.into_iter().chain([at]).max();
            }
        }
        Ok(AttemptUsage {
            attempt_id: attempt.id,
            number: attempt.number,
            spent,
            partial,
            work_seconds: seconds(started, finished),
            check_wait_seconds: seconds(finished, first_check),
            check_seconds: seconds(first_check, last_check.filter(|_| !unfinished)),
        })
    }

    async fn transcript_usage(
        &self,
        attempt: &Attempt,
        cwd: &Path,
        from: i128,
        to: i128,
    ) -> Result<Spent, RunsError> {
        let recorded = self
            .inner
            .threads
            .harness_session_id(&attempt.thread_id)
            .await
            .map_err(|error| RunsError::Unavailable(error.to_string()))?;
        let session = match recorded {
            Some(id) => Some(id),
            None => {
                let live = self.inner.harness.live_session_id(&attempt.thread_id).await;
                if live.is_some() {
                    live
                } else {
                    // The first turn can record the id and close the slot between the reads.
                    self.inner
                        .threads
                        .harness_session_id(&attempt.thread_id)
                        .await
                        .map_err(|error| RunsError::Unavailable(error.to_string()))?
                }
            }
        };
        let Some(session) = session else {
            return Ok(Spent::default());
        };
        let permits = self.inner.transcript_reads.clone();
        let permit = permits
            .acquire_owned()
            .await
            .expect("transcript semaphore stays open");
        let harness = self.inner.harness.clone();
        let kind = attempt.harness.clone();
        let cwd = cwd.to_owned();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            harness
                .transcript(&kind, &cwd, &session)
                .map(|file| file.spent(from, Some(to)))
                .unwrap_or_default()
        })
        .await
        .map_err(|_| RunsError::Unavailable("the transcript read did not finish".into()))
    }
}

fn seconds(start: Option<i128>, finish: Option<i128>) -> Option<u64> {
    let nanos = u128::try_from(finish? - start?).ok()?;
    u64::try_from(nanos / 1_000_000_000).ok()
}
