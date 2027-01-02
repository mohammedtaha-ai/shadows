//! One job: settling an attempt when its turn ends. A committed attempt keeps
//! its scope until its task is judged; a session that could not be closed
//! keeps it too. A turn that ends while its session still runs a command in the
//! background does not end the attempt: the executor goes on by itself when the command ends,
//! and Shadows wakes it only when it did not.
use std::time::Duration;

use crate::model::{Attempt, AttemptId, AttemptState};
use crate::saved::Freed;
use crate::{Runs, RunsError};
use core_operations::OperationId;
use core_threads::ThreadId;
use core_turns::{BegunBy, Operation};

/// The longest the turn's operation goes unread while it runs. A commit wakes
/// the watcher sooner; this bound covers a signal it did not see.
const RECHECK: Duration = Duration::from_secs(1);
/// The longest an attempt waits for what its session runs in the background, and how many
/// times it is woken: a server left running must not hold a task for ever.
const BACKGROUND_WAIT: Duration = Duration::from_secs(2 * 60 * 60);
const WAKES_MAX: u32 = 20;
/// How long an executor has to go on by itself after its last background command ended.
const GOES_ON_WAIT: Duration = Duration::from_secs(5);

/// The turn that wakes an executor when its background command ended.
const BACKGROUND_ENDED: &str = "Nothing you started in the background runs any more. Read what \
    it printed and go on with your task: fix what failed, commit as your instructions say and \
    call task_report. If you already reported, say so and end.";

impl Runs {
    /// Follows the turn in the background until it ends; `hold` keeps the
    /// project active until then.
    pub(crate) fn watch(
        &self,
        attempt: AttemptId,
        thread: ThreadId,
        operation: OperationId,
        hold: codebase::ActiveHold,
    ) {
        let runs = self.clone();
        tokio::spawn(async move {
            runs.observe(attempt, thread, operation).await;
            drop(hold);
        });
    }

    /// The turn once it has ended.
    async fn turn_end(
        &self,
        attempt: &AttemptId,
        thread: &ThreadId,
        operation: &OperationId,
    ) -> Operation {
        let mut warned = false;
        // Taken before the first read: an ending committed between a read and
        // the wait is already a pending change.
        let mut committed = self.inner.store.committed();
        loop {
            // A failed read proves nothing about the turn: the scope stays held
            // and the turn is looked at again.
            let operations = match self.inner.turns.operations(thread).await {
                Ok(operations) => operations,
                Err(error) => {
                    if !std::mem::replace(&mut warned, true) {
                        tracing::warn!(%attempt, %error, "runs.watch_read_failed");
                    }
                    tokio::time::sleep(RECHECK).await;
                    continue;
                }
            };
            match operations
                .into_iter()
                .find(|op| op.id.as_str() == operation.as_str())
            {
                Some(op) if op.finished_at.is_some() => return op,
                _ => {
                    // A closed signal answers at once: wait the bound instead.
                    if let Ok(Err(_)) = tokio::time::timeout(RECHECK, committed.changed()).await {
                        tokio::time::sleep(RECHECK).await;
                    }
                }
            }
        }
    }

    /// The turn that follows `last` once the session went on by itself; or, when all it ran in
    /// the background ended and it did not, the turn that wakes it. `None` when nothing ran or
    /// the attempt ended.
    async fn turn_after_background(
        &self,
        attempt: &AttemptId,
        thread: &ThreadId,
        last: &OperationId,
        wakes: u32,
    ) -> Result<Option<OperationId>, RunsError> {
        let harness = &self.inner.harness;
        // One that ended just before the turn did may still set the agent going.
        let mut ran = harness.runs_in_background(thread);
        let ago = |at: u64| (std::time::UNIX_EPOCH + Duration::from_millis(at)).elapsed();
        let just_ended = (harness.tasks_of(thread).iter())
            .filter_map(|task| task.ended_at)
            .any(|at| ago(at).is_ok_and(|ago| ago < GOES_ON_WAIT));
        if !ran && !just_ended && !harness.goes_on(thread) {
            return Ok(None);
        }
        tracing::info!(%attempt, "runs.waits_for_background");
        let until = tokio::time::Instant::now() + BACKGROUND_WAIT;
        let mut quiet_since = None;
        loop {
            let went_on = (self.inner.turns.went_on_after(thread, last).await)
                .map_err(|error| RunsError::Unavailable(error.to_string()))?;
            if let Some(next) = went_on {
                self.inner.store.set_operation(attempt, &next).await?;
                self.stop_if_over(attempt, &next).await?;
                return Ok(Some(next));
            }
            let now = tokio::time::Instant::now();
            // Its work has begun and its turn is being recorded.
            let going = harness.goes_on(thread);
            if !going && self.inner.store.get(attempt).await?.state != AttemptState::Running {
                return Ok(None);
            }
            let runs = harness.runs_in_background(thread);
            ran |= runs;
            if going || runs {
                quiet_since = None;
                if now >= until {
                    return Ok(None);
                }
            } else if now >= *quiet_since.get_or_insert(now) + GOES_ON_WAIT {
                break;
            }
            tokio::time::sleep(RECHECK).await;
        }
        // Woken only for a command that ended after its turn, never twice for one.
        if !ran || wakes >= WAKES_MAX {
            return Ok(None);
        }
        let now = self.inner.store.get(attempt).await?;
        if now.state != AttemptState::Running {
            return Ok(None);
        }
        let command = format!("run-{attempt}-wake-{}", wakes + 1);
        let turn = Self::executor_turn(&now, command, BACKGROUND_ENDED.into());
        let operation = (self.inner.turns)
            .send_with_default_effort(thread.clone(), turn, BegunBy::Shadows)
            .await
            .map_err(|error| RunsError::Unavailable(error.to_string()))?;
        self.inner.store.set_operation(attempt, &operation).await?;
        self.stop_if_over(attempt, &operation).await?;
        Ok(Some(operation))
    }

    /// A Stop that came before the attempt knew this turn saw none: it is stopped here.
    async fn stop_if_over(
        &self,
        attempt: &AttemptId,
        operation: &OperationId,
    ) -> Result<(), RunsError> {
        let state = self.inner.store.get(attempt).await?.state;
        if !matches!(state, AttemptState::Running | AttemptState::Committed)
            && let Err(error) = self.inner.turns.stop(operation).await
        {
            tracing::warn!(%attempt, %error, "runs.late_stop_failed");
        }
        Ok(())
    }

    async fn observe(&self, attempt: AttemptId, thread: ThreadId, operation: OperationId) {
        let mut ended = self.turn_end(&attempt, &thread, &operation).await;
        let mut turns = 0;
        while ended.status_kind == "Completed" {
            let last = ended.id.clone();
            match (self.turn_after_background(&attempt, &thread, &last, turns)).await {
                Ok(Some(next)) => {
                    turns += 1;
                    ended = self.turn_end(&attempt, &thread, &next).await;
                }
                Ok(None) => break,
                Err(error) => {
                    tracing::warn!(%attempt, %error, "runs.wake_failed");
                    break;
                }
            }
        }
        // A stopped turn is Stop's to record; a daemon stop leaves the attempt
        // to recovery.
        let outcome = match ended.status_kind.as_str() {
            "Completed" => Some("ended without a commit".to_string()),
            "Failed" => Some(
                ended
                    .failure_reason
                    .unwrap_or_else(|| "the turn failed".to_string()),
            ),
            _ => None,
        };
        let told = outcome.is_some();
        // One write decides the end: `Stopped` on an accepted conflict,
        // otherwise `Failed`. `Some` when this watcher moved it.
        let mut settled_here = None;
        if let Some(reason) = outcome {
            match self.inner.store.settle_ended(&attempt, reason).await {
                Ok(moved) => settled_here = moved,
                Err(error) => tracing::error!(%attempt, %error, "runs.finish_failed"),
            }
        }
        let now = match self.inner.store.get(&attempt).await {
            Ok(now) => now,
            Err(error) => {
                tracing::error!(%attempt, %error, "runs.watch_read_failed");
                self.release_settled(&attempt, &thread).await;
                return;
            }
        };
        match self.is_repair(&now).await {
            Ok(true) => {
                if told || settled_here.is_some() {
                    self.release_settled(&attempt, &thread).await;
                    self.after_repair_logged(&now).await;
                }
                self.pump(&thread).await;
                return;
            }
            Ok(false) => {}
            Err(error) => tracing::error!(%attempt, %error, "runs.watch_read_failed"),
        }
        match now.state {
            // A committed attempt waits, holding its scope, for the Planner's
            // judgment; a cancelled turn was Stop's, which released it.
            AttemptState::Committed => {
                if told {
                    let runs = self.clone();
                    tokio::spawn(async move {
                        runs.confirm(&now).await;
                    });
                }
            }
            // A conflict's notice was resolved when it was accepted: this
            // only retries it while pending, never a second, generic one.
            AttemptState::Failed | AttemptState::Stopped if settled_here.is_some() => {
                self.release_settled(&attempt, &thread).await;
                self.notify_logged(&now).await;
            }
            _ => self.release_settled(&attempt, &thread).await,
        }
        self.pump(&thread).await;
    }

    /// The session cannot write any more: close it, set the files it left
    /// aside, then free the scope. A session that could not be closed may
    /// still write, so its scope stays held and the failure is answered.
    /// `Freed::Waiting` leaves the save to `free_when_checks_end`.
    pub(crate) async fn release(
        &self,
        attempt: &AttemptId,
        thread: &ThreadId,
    ) -> Result<Freed, RunsError> {
        let lock = self.message_lock(thread).await;
        let _held = lock.lock().await;
        self.release_locked(attempt, thread).await
    }

    pub(crate) async fn release_locked(
        &self,
        attempt: &AttemptId,
        thread: &ThreadId,
    ) -> Result<Freed, RunsError> {
        if self.inner.store.message_in_flight(thread).await? {
            return Ok(Freed::Done);
        }
        if let Err(error) = self.inner.harness.release_executor(thread).await {
            tracing::warn!(%attempt, %error, "runs.session_close_failed");
            return Err(RunsError::Unavailable(format!(
                "the executor's session could not be closed: {error}"
            )));
        }
        self.free_scope(attempt).await
    }

    /// `release` where no caller waits for its answer.
    pub(crate) async fn release_logged(&self, attempt: &AttemptId, thread: &ThreadId) -> Freed {
        match self.release(attempt, thread).await {
            Ok(freed) => freed,
            Err(error) => {
                tracing::error!(%attempt, %error, "runs.release_failed");
                Freed::Done
            }
        }
    }

    /// `release_logged` that also waits for a save a running check holds up.
    async fn release_settled(&self, attempt: &AttemptId, thread: &ThreadId) {
        if self.release_logged(attempt, thread).await == Freed::Waiting
            && let Err(error) = self.free_when_checks_end(attempt, thread).await
        {
            tracing::error!(%attempt, %error, "runs.release_failed");
        }
    }

    pub(crate) async fn after_repair_logged(&self, attempt: &Attempt) {
        if let Err(error) = self.after_repair(attempt).await {
            tracing::warn!(attempt = %attempt.id, %error, "runs.after_repair_failed");
        }
    }

    /// `notify` where no caller waits for its answer.
    async fn notify_logged(&self, attempt: &Attempt) {
        if let Err(error) = self.notify(attempt).await {
            tracing::warn!(attempt = %attempt.id, %error, "runs.notify_failed");
        }
    }
}
