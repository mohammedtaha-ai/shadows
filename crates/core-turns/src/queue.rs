//! One job: the waiting messages of a conversation — queueing,
//! listing and removing them, sending the next, and Send now.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::handles::SteerTarget;
use super::spawn::OnCompleted;
use super::steer::SteerRequest;
use super::{
    BegunBy, NewQueued, OperationId, QueueAnswer, SendTurn, Turns, in_name_of, start_command,
};
use crate::TurnsError;
use crate::model::{Notice, Queued, QueuedMessage, QueuedMessageId, SentNow};
use core_db::CommandContext;
use core_threads::{ThreadEntryId, ThreadId};

/// The id of the turn a `turn.queue` starts on an idle thread.
fn idle_start_id(command_id: &str) -> String {
    format!("queue:{command_id}")
}

/// `turn.queue`'s command for `turn` on `thread`, in the notice's name when it is one.
fn queue_command(thread: &ThreadId, turn: &SendTurn, notice: Option<&Notice>) -> CommandContext {
    let mut params = serde_json::json!({
        "thread_id": thread,
        "prompt": turn.prompt,
        "model": turn.model,
        "mode": turn.mode,
        "effort": turn.effort,
        "focus": turn.focus,
        "plan": turn.plan,
    });
    if !turn.attachments.is_empty() {
        params["attachments"] = serde_json::json!(turn.attachments);
    }
    let command = CommandContext::user(turn.command_id.clone(), "turn.queue", params);
    in_name_of(command, notice)
}

impl Turns {
    /// A waiting message on a busy thread; on an idle one, the turn
    /// it starts. A replay answers what the first call answered.
    pub async fn queue(&self, thread: ThreadId, turn: SendTurn) -> Result<Queued, TurnsError> {
        Box::pin(self.queue_with(thread, turn, None)).await
    }

    /// `queue` in the executor's name: the waiting row, and the turn it
    /// starts, carry the notice, and the person cannot remove it. On an idle
    /// thread the row is written and sent at once; a turn that took the
    /// thread meanwhile leaves it waiting. One that `waits` is only written.
    pub async fn queue_notice(
        &self,
        thread: ThreadId,
        turn: SendTurn,
        notice: Notice,
    ) -> Result<Queued, TurnsError> {
        Box::pin(self.queue_with(thread, turn, Some(notice))).await
    }

    /// What the same words, passed on by the person before, came to: the turn they started, or
    /// the message as it waited.
    pub(crate) async fn passed_before(
        &self,
        thread: &ThreadId,
        turn: &SendTurn,
        notice: &Notice,
    ) -> Result<Option<Queued>, TurnsError> {
        let command = queue_command(thread, turn, Some(notice));
        let Some(message) = self.store.replayed_queue(&command, thread).await? else {
            return Ok(None);
        };
        let start = start_command(
            queued_start_id(&message.id),
            thread,
            &queued_turn(&message),
            Some(notice),
        );
        Ok(Some(
            match self.store.replayed_turn(&start, thread).await? {
                Some(started) => Queued::Started {
                    operation_id: started.operation_id,
                },
                None => Queued::Waiting { message },
            },
        ))
    }

    pub(crate) async fn queue_with(
        &self,
        thread: ThreadId,
        turn: SendTurn,
        notice: Option<Notice>,
    ) -> Result<Queued, TurnsError> {
        self.reject_design_focus(&thread, &turn).await?;
        if turn.command_id.starts_with("handoff:") {
            if notice.is_some()
                || !turn.attachments.is_empty()
                || turn.focus.is_some()
                || turn.plan.is_some()
            {
                return Err(core_db::StorageError::CommandConflict.into());
            }
            let ask = serde_json::json!({"command_id":turn.command_id,"prompt":turn.prompt,
                "model":turn.model,"mode":turn.mode,"effort":turn.effort});
            let mut tx = self.storage.reader().begin().await?;
            core_threads::Threads::check_handoff_question_in(&mut tx, &thread, &ask).await?;
        }
        let derived = start_command(idle_start_id(&turn.command_id), &thread, &turn, None);
        if let Some(replay) = self.store.replayed_turn(&derived, &thread).await? {
            return Ok(Queued::Started {
                operation_id: replay.operation_id,
            });
        }
        let command = queue_command(&thread, &turn, notice.as_ref());
        if let Some(message) = self.store.replayed_queue(&command, &thread).await? {
            return Ok(Queued::Waiting { message });
        }
        if !turn.attachments.is_empty() {
            self.images(&thread, &turn.attachments).await?;
            let opened = self.sessions.open_for_images(&thread, true).await?;
            self.sessions.require_images(&opened, true)?;
        }
        let new = || NewQueued {
            prompt: &turn.prompt,
            attachments: &turn.attachments,
            model: &turn.model,
            mode: &turn.mode,
            effort: turn.effort.as_deref(),
            focus: turn.focus.as_ref(),
            plan: turn.plan.as_ref(),
        };
        if let Some(notice) = &notice {
            let store = &self.store;
            let (message, idle) = store
                .queue_notice_message(&command, &thread, new(), notice)
                .await?;
            if !idle || notice.waits {
                return Ok(Queued::Waiting { message });
            }
            return match self.send_queued(&thread, &message, None).await {
                Ok(operation_id) => Ok(Queued::Started { operation_id }),
                Err(TurnsError::ThreadBusy | TurnsError::QueuedMessageGone) => {
                    Ok(Queued::Waiting { message })
                }
                Err(error) => {
                    let reason = error.to_string();
                    store.fail_queued(&thread, &message.id, &reason).await?;
                    if !notice.person {
                        return Err(error);
                    }
                    // The words are in the conversation: an error would say they are nowhere.
                    let last_error = Some(reason);
                    Ok(Queued::Waiting {
                        message: QueuedMessage {
                            last_error,
                            ..message
                        },
                    })
                }
            };
        }
        // Twice at most: a turn may take the thread between `Idle` and the start.
        for _ in 0..2 {
            match self.store.queue_message(&command, &thread, new()).await? {
                QueueAnswer::Waiting(message) => return Ok(Queued::Waiting { message }),
                QueueAnswer::Idle => {
                    let start = SendTurn {
                        command_id: idle_start_id(&turn.command_id),
                        ..turn.clone()
                    };
                    match self.send(thread.clone(), start).await {
                        Err(TurnsError::ThreadBusy) => continue,
                        other => {
                            return other.map(|operation_id| Queued::Started { operation_id });
                        }
                    }
                }
            }
        }
        Err(crate::TurnsError::ThreadBusy)
    }

    /// The thread's waiting messages in `position` order.
    pub async fn queued(&self, thread: &ThreadId) -> Result<Vec<QueuedMessage>, TurnsError> {
        Ok(self.store.queued_messages(thread).await?)
    }

    /// Removes a waiting message; a replay answers as the first did.
    pub async fn unqueue(
        &self,
        thread: &ThreadId,
        id: &QueuedMessageId,
        command_id: String,
    ) -> Result<(), TurnsError> {
        let params = serde_json::json!({ "thread_id": thread, "queued_id": id });
        let command = CommandContext::user(command_id, "turn.unqueue", params);
        self.store.unqueue_message(&command, thread, id).await
    }
}

/// The id of the turn a waiting message starts: the watcher's start
/// and Send now's share it, so the second is a replay.
fn queued_start_id(id: &QueuedMessageId) -> String {
    format!("queued:{}", id.as_str())
}

/// The turn a waiting message starts.
fn queued_turn(row: &QueuedMessage) -> SendTurn {
    SendTurn {
        command_id: queued_start_id(&row.id),
        prompt: row.prompt.clone(),
        attachments: row.attachments.clone(),
        model: row.model.clone(),
        mode: row.mode.clone(),
        effort: row.effort.clone(),
        focus: row.focus.clone(),
        plan: row.plan.clone(),
        client_tab: None,
    }
}

impl Turns {
    /// After a `Completed`, the thread's next waiting message is sent
    /// by a task of its own, run to its end as `send` must be.
    pub(super) fn on_completed(&self) -> OnCompleted {
        let turns = self.clone();
        Arc::new(move |thread| {
            let turns = turns.clone();
            tokio::spawn(async move { turns.send_next(&thread).await });
        })
    }

    /// Into the running turn when the adapter takes it; as a turn of
    /// its own when none runs; refused while a Stop is pending.
    pub async fn send_now(
        &self,
        thread: &ThreadId,
        id: &QueuedMessageId,
        command_id: String,
        attachments: Vec<core_threads::AttachmentId>,
    ) -> Result<SentNow, TurnsError> {
        let mut params = serde_json::json!({ "thread_id": thread, "queued_id": id });
        if !attachments.is_empty() {
            params["attachments"] = serde_json::json!(attachments);
        }
        let command = CommandContext::user(command_id, "turn.send_now", params);
        if let Some(replay) = self.store.replayed_send_now(&command, thread).await? {
            return Ok(replay);
        }
        let row = self
            .store
            .queued_message(thread, id)
            .await?
            .ok_or(crate::TurnsError::QueuedMessageGone)?;
        self.images(thread, &attachments).await?;
        if row.attachments != attachments {
            return Err(TurnsError::InvalidCommand(
                "The attachments must match the queued message in order".into(),
            ));
        }
        if let Some(target) = self.handles.steer_target(thread).await {
            if target.cancel_requested.load(Ordering::SeqCst) {
                return Err(crate::TurnsError::ThreadBusy);
            }
            if let Some(entry_id) = Self::steer_in(&target, &command, &row.id).await? {
                return Ok(SentNow::Steered { entry_id });
            }
        }
        let operation_id = self.send_queued(thread, &row, Some(command)).await?;
        Ok(SentNow::Started { operation_id })
    }

    /// Asks the turn's watcher to steer `row` in. `None` is "no prompt
    /// runs": the adapter said so, or the watcher is already gone.
    async fn steer_in(
        target: &SteerTarget,
        command: &CommandContext,
        row: &QueuedMessageId,
    ) -> Result<Option<ThreadEntryId>, TurnsError> {
        let (reply, answer) = tokio::sync::oneshot::channel();
        let request = SteerRequest {
            command: command.clone(),
            row: row.clone(),
            reply,
        };
        if target.steer.send(request).is_err() {
            return Ok(None);
        }
        answer.await.unwrap_or(Ok(None))
    }

    /// Starts `row` as a turn, taking it from the queue in the turn's own
    /// transaction.
    pub async fn send_queued(
        &self,
        thread: &ThreadId,
        row: &QueuedMessage,
        also: Option<CommandContext>,
    ) -> Result<OperationId, TurnsError> {
        let turn = queued_turn(row);
        // Send now is the person's own act, whatever the row is; a notice sent by itself is
        // Shadows', unless it is the person's words.
        let begun_by = match (&also, &row.notice) {
            (None, Some(notice)) if !notice.person => BegunBy::Shadows,
            _ => BegunBy::Person,
        };
        let dequeue = Some((row.id.clone(), also, row.notice.clone()));
        self.send_with(thread.clone(), turn, dequeue, begun_by)
            .await
    }

    /// The first waiting message, unless it carries an error and so
    /// waits for the person. `ThreadBusy` is not a failure: the turn that took
    /// the thread sends it when it completes. A gone row was sent by Send now.
    /// News that waits for a turn is passed over: it starts none.
    pub async fn send_next(&self, thread: &ThreadId) {
        let first = match self.store.queued_messages(thread).await {
            Ok(list) => list.into_iter().find(|message| !message.waits()),
            Err(error) => {
                tracing::error!(%error, thread_id = %thread, "queue.read_failed");
                return;
            }
        };
        let Some(row) = first.filter(|row| row.last_error.is_none()) else {
            return;
        };
        match self.send_queued(thread, &row, None).await {
            Ok(_) => {}
            Err(TurnsError::ThreadBusy | TurnsError::QueuedMessageGone) => {}
            Err(error) => {
                let message = error.to_string();
                if let Err(e) = self.store.fail_queued(thread, &row.id, &message).await {
                    tracing::error!(error = %e, "queue.fail_record_failed");
                }
            }
        }
    }
}
