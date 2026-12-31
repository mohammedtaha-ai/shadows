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
        let plan = self.seen_plan(grant, workflow).await?;
        self.plan_usage(workflow, plan.version).await
    }

    async fn attempt_usage(
        &self,
        attempt: Attempt,
        cwd: Option<&Path>,
    ) -> Result<AttemptUsage, RunsError> {
        let sampled_at = Storage::now();
        let mut operations = match &attempt.operation_id {
            Some(_) => (self.inner.turns.operations(&attempt.thread_id).await)
                .map_err(|error| RunsError::Unavailable(error.to_string()))?,
            None => Vec::new(),
        };
        // An executor woken after a background command took more than one turn: they count from
        // the attempt's first to its last.
        operations.retain(|op| op.created_at >= attempt.started_at);
        let last = (operations.iter()).position(|op| Some(&op.id) == attempt.operation_id.as_ref());
        let operation = last.map(|at| operations[at].clone());
        let first = operation.as_ref().and_then(|last| {
            (operations.iter())
                .filter(|op| op.created_at <= last.created_at)
                .filter_map(|op| op.started_at.clone())
                .min()
        });
        let time = |value: Option<&str>| value.map(Storage::instant).transpose();
        let started = time(first.as_deref())?;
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
        let spent = self
            .read_transcript(attempt, cwd, move |file| file.spent(from, Some(to)))
            .await?;
        Ok(spent.unwrap_or_default())
    }
}

fn seconds(start: Option<i128>, finish: Option<i128>) -> Option<u64> {
    let nanos = u128::try_from(finish? - start?).ok()?;
    u64::try_from(nanos / 1_000_000_000).ok()
}
