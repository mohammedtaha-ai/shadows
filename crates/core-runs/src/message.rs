//! Plain questions use the executor's thread without opening another attempt.
use crate::saved::Freed;
use crate::store::messages::MessageRecord;
use crate::{AgentMessage, AttemptId, AttemptState, Runs, RunsError};
use core_grants::Grant;
use core_grants::TaskScope;
use core_operations::OperationId;
use core_plans::WorkflowId;
use core_threads::ThreadId;
use core_turns::SendTurn;
use std::sync::Arc;
use std::time::Duration;

impl Runs {
    pub async fn message_agent(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        text: String,
    ) -> Result<AgentMessage, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let text = text.trim();
        if text.is_empty() {
            return Err(RunsError::EmptyMessage);
        }
        let attempt = self
            .attempts(workflow, plan.version, task)
            .await?
            .into_iter()
            .next()
            .ok_or(RunsError::NotFound)?;
        let asked_by = self.asked_by(grant).await?;
        let lock = self.message_lock(&attempt.thread_id).await;
        let held = lock.lock().await;
        let (message, _) = self.inner.store.add_message(&attempt, text).await?;
        if let Some(turn) = asked_by {
            self.askers().insert(message.id.to_string(), turn);
        }
        drop(held);
        self.pump(&attempt.thread_id).await;
        self.inner.store.message(message.id.as_str()).await?.view()
    }

    fn askers(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, OperationId>> {
        self.inner
            .askers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) async fn message_lock(&self, thread: &ThreadId) -> Arc<tokio::sync::Mutex<()>> {
        self.inner
            .messaging
            .lock()
            .await
            .entry(thread.clone())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    pub(crate) fn pump(
        &self,
        thread: &ThreadId,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        let (runs, thread) = (self.clone(), thread.clone());
        Box::pin(async move {
            if let Err(error) = runs.pump_messages(&thread).await {
                tracing::warn!(%thread,%error,"runs.message_dispatch_failed");
            }
        })
    }

    async fn pump_messages(&self, thread: &ThreadId) -> Result<(), RunsError> {
        let lock = self.message_lock(thread).await;
        let _held = lock.lock().await;
        loop {
            if self.inner.store.message_in_flight(thread).await?
                || self.inner.store.dispatch_barrier(thread).await?
                || self.thread_busy(thread).await?
            {
                return Ok(());
            }
            let Some(message) = self.inner.store.next_message(thread).await? else {
                return Ok(());
            };
            let asked_by = self.askers().remove(&message.id.to_string());
            match self.send_agent_message(&message, asked_by).await {
                Ok(operation) => {
                    let (runs, message) = (self.clone(), message.clone());
                    tokio::spawn(async move {
                        runs.watch_message(message, operation).await;
                    });
                    return Ok(());
                }
                Err(error) => {
                    self.inner
                        .store
                        .answer_message(&message.id, None, Some(error.to_string()))
                        .await?;
                    self.notify_reply_logged(&message.id).await;
                }
            }
        }
    }

    /// Whether a turn of any kind runs on `thread` now.
    pub(crate) async fn thread_busy(&self, thread: &ThreadId) -> Result<bool, RunsError> {
        Ok(self
            .inner
            .turns
            .operations(thread)
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?
            .iter()
            .any(|op| op.finished_at.is_none()))
    }

    async fn send_agent_message(
        &self,
        message: &MessageRecord,
        asked_by: Option<OperationId>,
    ) -> Result<OperationId, RunsError> {
        let begun_by = self.inner.turns.begun_by(asked_by.as_ref()).await?;
        let attempt = self
            .inner
            .store
            .get(&AttemptId::from_recorded(message.attempt_id.clone()))
            .await?;
        self.keep_person(&attempt).await?;
        self.inner
            .harness
            .open_executor(
                &attempt.thread_id,
                TaskScope {
                    workflow: attempt.workflow_id.as_str().into(),
                    version: attempt.version,
                    task: attempt.task,
                },
                attempt.model.clone(),
                attempt.effort.clone(),
            )
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?;
        let operation = self
            .inner
            .turns
            .send_with_default_effort(
                attempt.thread_id.clone(),
                SendTurn {
                    command_id: format!("message-{}", message.id),
                    prompt: format!(
                        "You are asked, about task {}, without changing it:\n{}\n\
                Answer in plain words. Change no file and make no commit for this.",
                        core_plans::TaskLabel(attempt.task),
                        message.message
                    ),
                    attachments: vec![],
                    model: attempt.model,
                    mode: Self::executor_mode(&attempt.harness),
                    effort: attempt.effort,
                    focus: None,
                    plan: None,
                    client_tab: None,
                },
                begun_by,
            )
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?;
        self.inner
            .store
            .set_message_sent(&message.id, &operation)
            .await?;
        Ok(operation)
    }

    async fn watch_message(&self, message: MessageRecord, operation: OperationId) {
        let thread = ThreadId::from_recorded(message.thread_id.clone());
        let settled = loop {
            match self.inner.turns.operations(&thread).await {
                Ok(operations) => {
                    if let Some(ended) = operations
                        .into_iter()
                        .find(|op| op.id == operation && op.finished_at.is_some())
                    {
                        let lost = "the agent gave no reply";
                        match self.keep_answer(&message, Some(&ended), lost).await {
                            Ok(settled) => break settled,
                            Err(error) => {
                                tracing::warn!(id=%message.id,%error,"runs.reply_save_failed");
                                return;
                            }
                        }
                    }
                }
                Err(error) => tracing::warn!(id=%message.id,%error,"runs.reply_read_failed"),
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        // Asked to change nothing, it may have all the same.
        match (self.inner.store)
            .get(&AttemptId::from_recorded(message.attempt_id.clone()))
            .await
        {
            Ok(attempt) => self.keep_left(&attempt).await,
            Err(error) => tracing::warn!(id=%message.id,%error,"runs.keep_failed"),
        }
        for id in settled {
            self.notify_reply_logged(&id).await;
        }
        if let Err(error) = self.close_if_idle(&message).await {
            tracing::warn!(id=%message.id,%error,"runs.reply_close_failed");
        }
        self.pump(&thread).await;
    }

    /// Settles `message` by the end of its turn: the reply, or why there is none, `lost` when
    /// nothing says it. Whoever stops the agent as it answers does not ask for the next question
    /// to begin, so those that wait behind it are refused first: this one bars them until it is
    /// settled. Answers what has a notice to send, in order.
    async fn keep_answer(
        &self,
        message: &MessageRecord,
        ended: Option<&core_turns::Operation>,
        lost: &str,
    ) -> Result<Vec<String>, RunsError> {
        let thread = ThreadId::from_recorded(message.thread_id.clone());
        let mut settled = vec![message.id.clone()];
        let (mut reply, mut reason) = (None, None);
        if let Some(op) = ended.filter(|op| op.finished_at.is_some()) {
            if op.status_kind == "Completed" {
                reply = self.last_message(&thread, &op.id).await;
            } else if op.status_kind == "Cancelled" && op.stop_cause.is_none() {
                let until = op.finished_at.as_deref().unwrap_or_default();
                settled.extend(self.refuse_questions(&thread, until).await?);
                reason = Some(MessageRecord::UNFINISHED.to_string());
            } else {
                reason = op.failure_reason.clone();
            }
        }
        if reply.is_none() && reason.is_none() {
            reason = Some(lost.into());
        }
        (self.inner.store)
            .answer_message(&message.id, reply, reason)
            .await?;
        Ok(settled)
    }

    /// The questions that waited on `thread` as the person stopped its agent are not sent any
    /// more. Answers them in order: each is told by `notify_reply_logged`.
    pub(crate) async fn refuse_questions(
        &self,
        thread: &ThreadId,
        until: &str,
    ) -> Result<Vec<String>, RunsError> {
        let refused = self.inner.store.refuse_waiting(thread, until).await?;
        for id in &refused {
            self.askers().remove(id);
        }
        Ok(refused)
    }

    pub(crate) async fn notify_reply_logged(&self, id: &str) {
        let result = async {
            let message = self.inner.store.message(id).await?;
            self.notify_reply(&message).await
        }
        .await;
        if let Err(error) = result {
            tracing::warn!(%id,%error,"runs.reply_notice_pending");
        }
    }

    async fn close_if_idle(&self, message: &MessageRecord) -> Result<(), RunsError> {
        let thread = ThreadId::from_recorded(message.thread_id.clone());
        let lock = self.message_lock(&thread).await;
        let held = lock.lock().await;
        let id = AttemptId::from_recorded(message.attempt_id.clone());
        // An answer's turn can write as well.
        self.note_outside(&id).await;
        let attempt = self.inner.store.get(&id).await?;
        // An ended attempt that still holds its scope bars the thread itself: the next question
        // waits for this release, not the other way.
        let ended = !matches!(
            attempt.state,
            AttemptState::Running | AttemptState::Committed
        ) && self.inner.store.holds_scope(&attempt.id).await?;
        if self.thread_busy(&thread).await?
            || (!ended
                && (self.inner.store.dispatch_barrier(&thread).await?
                    || self.inner.store.next_message(&thread).await?.is_some()))
        {
            return Ok(());
        }
        self.inner
            .harness
            .release_executor(&thread)
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?;
        let mark = self
            .inner
            .store
            .mark(&attempt.workflow_id, attempt.version, attempt.task)
            .await?;
        if mark.is_some_and(|m| m.done) || attempt.state != AttemptState::Committed {
            let freed = self.free_scope(&attempt.id).await?;
            drop(held);
            if freed == Freed::Waiting {
                self.free_when_checks_end(&attempt.id, &thread).await?;
            }
        }
        Ok(())
    }

    pub(crate) async fn release_after_mark(&self, attempt: &AttemptId, thread: &ThreadId) {
        let result = async {
            let lock = self.message_lock(thread).await;
            let _held = lock.lock().await;
            let current = self.inner.store.get(attempt).await?;
            if !self
                .inner
                .store
                .pending_for_task(&current.workflow_id, current.version, current.task)
                .await?
            {
                self.release_locked(attempt, thread).await?;
            }
            Ok::<_, RunsError>(())
        }
        .await;
        if let Err(error) = result {
            tracing::warn!(%attempt,%error,"runs.release_failed");
        }
    }

    pub(crate) async fn recover_messages(&self) -> Result<(), RunsError> {
        for message in self.inner.store.unfinished_messages().await? {
            let thread = ThreadId::from_recorded(message.thread_id.clone());
            match message.state.as_str() {
                "sent" => {
                    let operations = self
                        .inner
                        .turns
                        .operations(&thread)
                        .await
                        .map_err(|e| RunsError::Unavailable(e.to_string()))?;
                    let ended = operations
                        .into_iter()
                        .find(|op| Some(op.id.as_str()) == message.operation_id.as_deref());
                    let lost = "the reply turn was interrupted";
                    for id in self.keep_answer(&message, ended.as_ref(), lost).await? {
                        self.notify_reply_logged(&id).await;
                    }
                }
                "replied" | "failed" => self.notify_reply_logged(&message.id).await,
                "waiting" => self.pump(&thread).await,
                _ => {}
            }
            self.close_if_idle(&message).await?;
            self.pump(&thread).await;
        }
        Ok(())
    }
}
