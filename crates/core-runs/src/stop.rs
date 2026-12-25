//! One job: stopping an attempt and waiting for its turn's confirmed end,
//! for the person, a project agent or Shadows itself.
use crate::model::AttemptState;
use crate::{Attempt, AttemptId, Runs, RunsError};
use core_db::{CommandContext, Storage};
use core_grants::{Grant, GrantKind};
use core_turns::TurnsError;

impl Runs {
    /// Stops the attempt's turn, as the Planner's Stop does, and answers once
    /// the end is confirmed. An attempt that already left `Running` keeps its
    /// state; its session is closed all the same. A session that could not be
    /// terminated or closed keeps its scope held, and the Stop is refused.
    /// Files it left are set aside first; a check running in the folder holds
    /// that up in the background, and the Stop answers without waiting for it.
    pub async fn stop(&self, attempt: &AttemptId) -> Result<Attempt, RunsError> {
        Box::pin(self.stop_by(attempt, Stopper::Person)).await
    }

    /// The same Stop by Shadows itself, for `why`, which the Planner hears at once.
    pub(crate) async fn stop_for_reason(
        &self,
        attempt: &AttemptId,
        why: &'static str,
    ) -> Result<Attempt, RunsError> {
        Box::pin(self.stop_by(attempt, Stopper::Shadows(why))).await
    }

    async fn stop_by(&self, attempt: &AttemptId, by: Stopper) -> Result<Attempt, RunsError> {
        let current = self.inner.store.get(attempt).await?;
        if let Some(operation) = &current.operation_id {
            match self.inner.turns.stop(operation).await {
                Ok(_) => {}
                Err(TurnsError::TerminationFailed) => {
                    return Err(RunsError::Unavailable(
                        "the session could not be terminated".into(),
                    ));
                }
                Err(error) => tracing::info!(%attempt, %error, "runs.stop_not_live"),
            }
        }
        let by_agent = matches!(by, Stopper::Planner | Stopper::External);
        let person = matches!(by, Stopper::Person);
        let why = match by {
            Stopper::Shadows(why) => Some(why),
            _ => None,
        };
        let owed = !by_agent && self.inner.store.finish_owed(attempt, why).await?;
        if !owed {
            let moved = (self.inner.store)
                .finish(attempt, AttemptState::Stopped, why.map(Into::into))
                .await?;
            // An agent's own Stop is answered to that agent, so its notice is settled with
            // nothing to send, or the author's wait would count the attempt pending.
            if moved && by_agent {
                self.inner.store.mark_notice_sent(attempt).await?;
            }
        }
        let thread = &current.thread_id;
        // Before the release, which lets a question that waits be sent.
        let unasked = if person {
            let lock = self.message_lock(thread).await;
            let _held = lock.lock().await;
            self.refuse_questions(thread, &Storage::now()).await?
        } else {
            Vec::new()
        };
        let freed = self.release(attempt, thread).await?;
        let (runs, stopped) = (self.clone(), attempt.clone());
        let then = Box::pin(async move { runs.after_stop(&stopped, owed, person, unasked).await });
        self.once_free(freed, attempt, thread, then).await;
        self.inner.store.get(attempt).await
    }

    /// What a Stop tells once the attempt's files are settled, so a notice says what became
    /// of them, and of the questions that were not asked. For a `person`'s Stop none of it
    /// starts a turn.
    async fn after_stop(
        &self,
        attempt: &AttemptId,
        owed: bool,
        person: bool,
        unasked: Vec<String>,
    ) {
        let now = match self.inner.store.get(attempt).await {
            Ok(now) => now,
            Err(error) => {
                tracing::warn!(%attempt, %error, "runs.notify_due_failed");
                return;
            }
        };
        if owed && let Err(error) = self.notify(&now).await {
            tracing::warn!(%attempt, %error, "runs.notify_due_failed");
        }
        if let Err(error) = self.retry_conflict_notice(&now, person).await {
            tracing::warn!(%attempt, %error, "runs.conflict_notice_pending");
        }
        for id in unasked {
            self.notify_reply_logged(&id).await;
        }
        self.pump(&now.thread_id).await;
    }

    /// A project agent's Stop of `attempt`, a task of its own project's plan: the
    /// same confirmed Stop. A replay of `command_id` answers the attempt as
    /// it stands; the same id for another request is a conflict.
    pub async fn stop_for(
        &self,
        grant: &Grant,
        command_id: String,
        attempt: &AttemptId,
    ) -> Result<Attempt, RunsError> {
        let current = self.inner.store.get(attempt).await?;
        self.planner_plan(grant, &current.workflow_id).await?;
        let (principal_kind, principal_id, stopper) = match grant.kind {
            GrantKind::Thread => {
                let thread = grant.thread_id.as_ref().ok_or(RunsError::NotFound)?;
                ("Thread", thread.to_string(), Stopper::Planner)
            }
            GrantKind::Project => ("Grant", grant.id.to_string(), Stopper::External),
            GrantKind::Executor | GrantKind::Designer | GrantKind::Assistant => {
                return Err(RunsError::NotFound);
            }
        };
        let command = CommandContext {
            agent: None,
            principal_kind: principal_kind.into(),
            principal_id,
            command_id,
            command_kind: "run.stop".into(),
            command_schema_ver: 1,
            request_fingerprint: CommandContext::fingerprint(
                "run.stop",
                &serde_json::json!({ "attempt": attempt }),
            ),
        };
        if self.inner.store.stop_replayed(&command, attempt).await? {
            return self.inner.store.get(attempt).await;
        }
        let stopped = Box::pin(self.stop_by(attempt, stopper)).await?;
        self.inner.store.record_stop(command, attempt).await?;
        Ok(stopped)
    }
}

enum Stopper {
    Person,
    Planner,
    External,
    /// For this reason.
    Shadows(&'static str),
}
