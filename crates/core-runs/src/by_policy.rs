//! One job: letting a finished work enter the person's branch by the policy they wrote.
//!
//! Only a work that started in Autonomous asks. Every fact comes from a row Shadows wrote about
//! this very result, never from the agent's word or the done mark alone; one that is not known
//! keeps the result waiting, with the reason on it.
use std::slice::from_ref;

use core_workspaces::{
    CheckEnd, CheckFact, Facts, Held, Judged, Judgment, Mode, Prepared, Preparing, Workspace,
    WorkspacesError,
};

use crate::accept::CombinedCheck;
use crate::checks::CONTRACT_CHECK;
use crate::{Attempt, CheckOutcome, CheckResult, Runs, RunsError, StandsOver};

/// How often a result is combined anew when the person's branch moves while its checks run.
const TRIES: u32 = 3;

impl Runs {
    /// The result of `attempt` was sent on. In Autonomous it is applied when the project's
    /// policy allows it, without anybody waiting for the answer.
    pub(crate) fn ask_policy(&self, attempt: &Attempt) {
        if attempt.mode != Mode::Autonomous {
            return;
        }
        let (runs, attempt) = (self.clone(), attempt.clone());
        tokio::spawn(async move {
            let Some(work) = &attempt.workspace_id else {
                return;
            };
            if let Err(error) = runs.apply_by_policy(&attempt).await {
                let message = error.to_string();
                runs.say_held(work, Held::Failed { message }).await;
            }
        });
    }

    async fn apply_by_policy(&self, attempt: &Attempt) -> Result<(), RunsError> {
        let (works, project) = (&self.inner.workspaces, &attempt.project_id);
        let Some(id) = &attempt.workspace_id else {
            return Ok(());
        };
        for _ in 0..TRIES {
            let prepared = match works.prepare(project, from_ref(id)).await? {
                Preparing::Ready { prepared } => prepared,
                // It is on the work's row already.
                Preparing::Conflict { .. } => return Ok(()),
            };
            let work = works.get(id).await?;
            // What no check can change is said before one runs.
            let judged = self.judged(attempt, &work, &prepared).await?;
            let named = self.inner.store.check_specs(&attempt.id).await?.into_iter();
            let mut ends: Vec<_> = named.map(|(_, _, c)| (c.id, CheckEnd::Passed)).collect();
            let waits = self.waits(&prepared, &ends, judged.clone()).await?;
            if let Some(reason) = waits {
                return self.let_wait(&prepared, &work, reason).await;
            }
            let due = self.due_on(&prepared).await?;
            if !due.is_empty() {
                works.hold(id, Held::Checking).await?;
                let ran = self.check_together(&prepared, &due).await?;
                let facts = CombinedCheck::facts(&ran).into_iter();
                ends = facts.map(|(_, fact)| (fact.name, fact.end)).collect();
            }
            if let Some(reason) = self.waits(&prepared, &ends, judged).await? {
                return self.let_wait(&prepared, &work, reason).await;
            }
            let command = format!("policy:{}", prepared.id);
            match works.apply(command, &prepared.id).await {
                // Applied, or held with what is in the way on the work's row.
                Ok(_) => return Ok(()),
                Err(WorkspacesError::PrepareAgain(_)) => works.discard(&prepared.id).await?,
                Err(error) => return Err(error.into()),
            }
        }
        let message = "the branch moved each time its checks ran".to_string();
        self.say_held(id, Held::Failed { message }).await;
        Ok(())
    }

    async fn let_wait(
        &self,
        prepared: &Prepared,
        work: &Workspace,
        reason: Held,
    ) -> Result<(), RunsError> {
        // The person can take a result over its checks only while it stands as it was checked.
        let checked = matches!(reason, Held::ChecksNotPassed { .. });
        self.say_held(&work.id, reason).await;
        if !checked {
            self.inner.workspaces.discard(&prepared.id).await?;
        }
        Ok(())
    }

    /// Why the policy keeps the result waiting, its checks ended as `ends` says; none when it
    /// may enter. Only a command vouches: the check of names never stands alone.
    async fn waits(
        &self,
        prepared: &Prepared,
        ends: &[(String, CheckEnd)],
        judged: Option<Judged>,
    ) -> Result<Option<Held>, RunsError> {
        let command = ends.iter().any(|(name, _)| name != CONTRACT_CHECK);
        let fact = |(name, end): &(String, CheckEnd)| CheckFact {
            name: name.clone(),
            end: *end,
        };
        let checks = match command {
            true => ends.iter().map(fact).collect(),
            false => Vec::new(),
        };
        let facts = Facts::of(prepared, checks, judged);
        let works = &self.inner.workspaces;
        Ok(match works.judge(&prepared.project_id, &facts).await? {
            Judgment::Allowed => None,
            Judgment::Waits { reason } => Some(reason),
        })
    }

    /// How the work was judged, from the rows of its attempts, its mark and its own contract.
    /// None when one of them is missing.
    async fn judged(
        &self,
        attempt: &Attempt,
        work: &Workspace,
        prepared: &Prepared,
    ) -> Result<Option<Judged>, RunsError> {
        let store = &self.inner.store;
        let mark = store.mark(&attempt.workflow_id, attempt.version, attempt.task);
        let Some(mark) = mark.await?.filter(|mark| mark.done) else {
            return Ok(None);
        };
        let Some((context, _)) = store.context(&attempt.id).await? else {
            return Ok(None);
        };
        // An addition's range begins where the attempt before it ended.
        let mut tests_changed = Vec::new();
        for attempt in store.accepted_all_at(&work.id).await? {
            let Some(range) = attempt.range.filter(|range| range.whole) else {
                return Ok(None);
            };
            tests_changed.extend(range.changed_tests.into_iter().map(|test| test.path));
        }
        tests_changed.sort();
        tests_changed.dedup();
        let Some(risk_grew) = self.risk_grew(attempt).await else {
            return Ok(None);
        };
        // The done mark can come before the watcher has read what the agent's last turn wrote.
        self.note_outside(&attempt.id).await;
        let rows = store.check_results(&attempt.id).await?;
        let checks = context.task.contract.map(|contract| contract.checks);
        let proving = checks.unwrap_or_default().into_iter().filter(|check| {
            let of = |row: &&CheckResult| row.for_task == attempt.task && row.id == check.id;
            rows.iter().find(of).is_some_and(|row| {
                row.outcome == Some(CheckOutcome::Passed) && row.proved_nothing == Some(false)
            })
        });
        let proved: Vec<u32> = proving.flat_map(|check| check.proves).collect();
        let unproven = context.task.acceptance.into_iter();
        let unproven = unproven.filter(|item| !proved.contains(&item.number));
        Ok(Some(Judged {
            others: prepared
                .takes
                .iter()
                .filter(|id| **id != work.id)
                .cloned()
                .collect(),
            wrote_outside: store.outside_of(attempt).await?,
            changed_after_report: work.result != attempt.commit,
            unproven: unproven.map(|item| item.text).collect(),
            tests_changed,
            risk_grew,
            // A check that failed, or never ran, is not made good by a reason. One that proved
            // nothing runs again on the combined files, and says so there.
            done_over_failure: matches!(
                mark.stands_over,
                StandsOver::NotPassed
                    | StandsOver::Unchecked
                    | StandsOver::NoCommit
                    | StandsOver::Unknown
            ),
        }))
    }
}
