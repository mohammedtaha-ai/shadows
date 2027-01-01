//! One job: what each attempt's own turns spent, as the harness gave it at their end, rolled up
//! over its plan version.
use core_db::Storage;
use core_grants::Grant;
use core_plans::WorkflowId;
use shadows_agent::{Spent, Tokens};

use crate::{Attempt, AttemptUsage, PlanUsage, Runs, RunsError, TaskUsage};

impl Runs {
    /// Attempt usage in task order, with each task's newest attempt first.
    pub async fn plan_usage(
        &self,
        workflow: &WorkflowId,
        version: i64,
    ) -> Result<PlanUsage, RunsError> {
        let plan = self.plan(workflow, version).await?;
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
                let read = self.attempt_usage(attempt).await?;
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

    async fn attempt_usage(&self, attempt: Attempt) -> Result<AttemptUsage, RunsError> {
        // Its Start and each wake after a background command; a question on the thread is none.
        let turns = (self.inner.turns)
            .spent(&attempt.thread_id, &format!("run-{}", attempt.id))
            .await
            .map_err(|error| RunsError::Unavailable(error.to_string()))?;
        let time = |value: Option<&str>| value.map(Storage::instant).transpose();
        let partial = turns.iter().any(|turn| turn.status_kind == "Running");
        let mut tokens = (!turns.is_empty()).then(Tokens::default);
        let (mut finished, mut work) = (None, None);
        for turn in turns.iter().filter(|turn| turn.status_kind != "Running") {
            // One ended turn without a number makes the whole unknown, not smaller.
            tokens = tokens.zip(turn.tokens).map(|(mut sum, turn)| {
                sum += turn;
                sum
            });
            let ended = time(turn.finished_at.as_deref())?;
            if let Some((from, to)) = time(turn.started_at.as_deref())?.zip(ended) {
                work = Some(work.unwrap_or(0) + (to - from));
            }
            finished = finished.max(ended);
        }
        if partial {
            (finished, work) = (None, None);
            tokens = tokens.filter(|sum| *sum != Tokens::default());
        }
        let calls = turns.iter().map(|turn| turn.tool_calls);
        let spent = Spent {
            tokens,
            tool_calls: (!turns.is_empty()).then(|| calls.fold(0, u32::saturating_add)),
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
            work_seconds: seconds(Some(0), work),
            check_wait_seconds: seconds(finished, first_check),
            check_seconds: seconds(first_check, last_check.filter(|_| !unfinished)),
        })
    }
}

fn seconds(start: Option<i128>, finish: Option<i128>) -> Option<u64> {
    let nanos = u128::try_from(finish? - start?).ok()?;
    u64::try_from(nanos / 1_000_000_000).ok()
}
