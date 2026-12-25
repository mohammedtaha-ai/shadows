//! One job: the recorded ending of a live Planner turn.
//!
//! Starting one is the neighbouring file's job. `spawn.rs` turns a request
//! into a registered, running operation and hands it here; everything after
//! that — the updates, the ending, the cancellation interlock — is this file.
//! `handles.rs` is the registry of live turns, `Harness` owns the adapter
//! the prompt runs on, and `shutdown.rs` stops every turn when the runtime
//! stops.
//!
//! `Cancelled` means Shadows confirmed the managed execution stopped
//! AND persisted the terminal transition — never only
//! that a user asked for it. There are two confirmations. The harness answering
//! the prompt `cancelled` after `session/cancel` is one: the turn stopped, the
//! adapter lives on for the next turn, and the watcher writes `Cancelled`. If
//! it does not answer within `cancel_wait`, `stop` terminates the adapter's
//! tree, confirms it is gone, and only then writes `Cancelled` itself. If
//! termination cannot be confirmed, nothing terminal is written; the operation
//! is left for a later runtime's recovery (`Operations::recover`, which
//! writes `Interrupted`, never `Cancelled`).
//!
//! **Why the watcher and `stop` live in one file.** They are the two sides of
//! one arbitration. The turn contract requires that exactly one of them writes the terminal
//! transition, and the rule that decides which — claiming the registration in
//! `LiveHandles`, plus the two facts `LiveTurn` carries — is only reviewable if
//! both sides are read together.
//!
use core_db::{Actor, JournalEntry, StorageError};

use super::{
    entries::{Collector, Durable},
    handles::LiveHandles,
    model::{ActivityState, FailureStage, OperationId},
    spawn::OnCompleted,
    steer::SteerRequest,
    store::Heard,
};
use core_harness::{Forget, Harness, OpenSession};
use core_threads::{NewThreadEntry, ThreadEntryKind, ThreadId};
use shadows_agent::{
    connection::{ConnectionError, Prompted, TurnEnd},
    events::{AccountLimits, HarnessEvent, LimitCut, TodoListCard, TodoStatus, TurnObservation},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{broadcast, mpsc},
    time::{Instant, sleep, sleep_until},
};
use tracing::Instrument;

/// The longest that what an agent said stands in memory alone. A turn writes it once in this time
/// at most, however fast the words come, and an answer that is over sooner not at all.
const KEPT_WITHIN: Duration = Duration::from_secs(2);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_turn_keeps_its_session() {
        assert!(keeps_session(&Ok(TurnEnd::Ended)));
        assert!(keeps_session(&Err(ConnectionError::UsageLimit(
            "limit".into()
        ))));
        assert!(!keeps_session(&Err(ConnectionError::Closed)));
    }
}

pub struct PlannerTurn;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopOutcome {
    Cancelled,
    ResolvedByTurn,
    NotLive,
    TerminationFailed,
}

pub(crate) struct TurnWatch {
    pub activity: ActivityState,
    pub heard: super::handles::Heard,
    pub root: Option<std::path::PathBuf>,
    pub op_id: OperationId,
    pub storage: Arc<core_db::Storage>,
    pub handles: Arc<LiveHandles>,
    pub sessions: Arc<Harness>,
    pub opened: OpenSession,
    pub thread_id: ThreadId,
    /// The thread's harness, whose account limits a usage report updates.
    pub harness: String,
    pub blocks: Vec<shadows_agent::acp::PromptBlock>,
    pub turn_end_seen: Arc<AtomicBool>,
    pub cancel_requested: Arc<AtomicBool>,
    /// called after a `Completed` is recorded, and after nothing else.
    pub on_completed: Option<OnCompleted>,
    /// Dropped when the watch ends: the project's idle time starts then. It is told
    /// what the agent's calls wrote, and when the turn settles what changed is
    /// checked against `noted`.
    pub hold: Option<codebase::ActiveHold>,
    /// What the agent left there is put before the person when the turn settles.
    pub own: Option<super::OwnWork>,
    pub noted: super::handles::Noted,
    pub span: tracing::Span,
}

impl TurnWatch {
    fn store(&self) -> super::store::TurnsStore {
        super::store::TurnsStore {
            storage: self.storage.clone(),
        }
    }

    fn activity(&self) -> std::sync::MutexGuard<'_, super::model::Activity> {
        (self.activity.lock()).unwrap_or_else(|error| error.into_inner())
    }
}

fn turn_agent(w: &TurnWatch) -> Actor {
    Actor {
        kind: "Agent".into(),
        id: w
            .opened
            .aylul_usage
            .as_ref()
            .map(|usage| usage.agent_slug.clone())
            .unwrap_or_else(|| "Planner".into()),
    }
}

impl PlannerTurn {
    /// Writes the entries in one transaction, in order. A failure is logged
    /// and writes none of them.
    pub(super) async fn persist(w: &TurnWatch, entries: Vec<Durable>) {
        if entries.is_empty() {
            return;
        }
        let mut rows = Vec::with_capacity(entries.len());
        for entry in entries {
            let (kind, author, body, card) = match entry {
                Durable::Message(body) => {
                    (ThreadEntryKind::AgentMessage, turn_agent(w), body, None)
                }
                Durable::TodoList(entries) => {
                    let body = entries
                        .iter()
                        .map(|item| {
                            let mark = if item.status == TodoStatus::Completed {
                                "x"
                            } else {
                                " "
                            };
                            format!("- [{mark}] {}", item.content)
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    let card = serde_json::to_value(TodoListCard { entries }).ok();
                    (ThreadEntryKind::TodoList, turn_agent(w), body, card)
                }

                Durable::Tool { title, card } => (
                    ThreadEntryKind::ToolCall,
                    turn_agent(w),
                    title,
                    serde_json::to_value(&*card).ok(),
                ),
                // Cards are stored as one structured entry, keeping their steps together.
                Durable::Subagent(card) => (
                    ThreadEntryKind::Subagent,
                    turn_agent(w),
                    card.title.clone(),
                    serde_json::to_value(&*card).ok(),
                ),
                Durable::PermissionRefused(body) => (
                    ThreadEntryKind::PermissionRefused,
                    Actor::system(),
                    body,
                    None,
                ),
                Durable::PermissionAsked {
                    request,
                    title,
                    options,
                } => (
                    ThreadEntryKind::PermissionAsked,
                    turn_agent(w),
                    title,
                    Some(serde_json::json!({"request_id":request,"options":options})),
                ),
                Durable::PermissionAnswered {
                    request,
                    option,
                    kind,
                    name,
                } => (
                    ThreadEntryKind::PermissionAnswered,
                    Actor::user("local"),
                    name,
                    Some(serde_json::json!({"request_id":request,"option_id":option,
                        "kind":kind,"by":{"agent":"human","principal":"user:local"}})),
                ),
                Durable::HeldPermissionRefused {
                    request,
                    title,
                    reason,
                } => (
                    ThreadEntryKind::PermissionRefused,
                    Actor::system(),
                    title,
                    Some(serde_json::json!({"request_id":request,"reason":reason})),
                ),
            };
            let permission_change = match kind {
                ThreadEntryKind::PermissionAsked => Some("waiting"),
                ThreadEntryKind::PermissionAnswered => Some("answered"),
                ThreadEntryKind::PermissionRefused if card.is_some() => Some("refused"),
                _ => None,
            }
            .map(|state| {
                serde_json::json!({
                    "request_id":card.as_ref().unwrap()["request_id"], "state":state
                })
            });
            rows.push((kind, author, body, card, permission_change));
        }
        let said = (rows.iter()).any(|(kind, ..)| *kind == ThreadEntryKind::AgentMessage);
        if said {
            // Before the write: whoever reads the words after the entry must not find them twice.
            w.activity().words.clear();
        }
        let (thread, operation) = (w.thread_id.clone(), w.op_id.clone());
        let ts = core_db::Storage::now();
        if let Err(error) = w
            .storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    for (kind, author, body, card, permission_change) in rows {
                        core_threads::Threads::append_entry_in(
                            conn,
                            &thread,
                            NewThreadEntry {
                                kind,
                                author: author.clone(),
                                body: &body,
                                refs: &[],
                                card: card.as_ref(),
                                operation_id: Some(operation.as_str()),
                            },
                            &ts,
                        )
                        .await?;
                        if let Some(payload) = permission_change {
                            let project = core_threads::Threads::get_in(conn, &thread)
                                .await?
                                .project_id;
                            JournalEntry::append_event(
                                conn,
                                JournalEntry::new("PermissionsChanged", author)
                                    .with_project(project.as_str())
                                    .with_thread(thread.as_str())
                                    .with_operation(operation.as_str())
                                    .with_payload(payload),
                                &ts,
                            )
                            .await?;
                        }
                    }
                    if said {
                        super::store::TurnsStore::forget_words_in(conn, &operation).await?;
                    }
                    Ok(())
                })
            })
            .await
        {
            tracing::error!(%error, "planner.append_thread_entry_failed");
        }
    }

    /// Keeps what the agent said that is no entry yet, so that a sudden stop does not lose it.
    /// Answers when to try again, after a failure.
    async fn keep(w: &TurnWatch, words: &str) -> Option<Instant> {
        if words.is_empty() {
            return None;
        }
        let kept = w
            .store()
            .keep_words(&w.op_id, &w.thread_id, turn_agent(w), words.to_owned())
            .await;
        let error = kept.err()?;
        tracing::error!(%error, "planner.keep_words_failed");
        Some(Instant::now() + KEPT_WITHIN)
    }
}

/// What the watcher keeps of a turn's reports until its ending.
struct Seen {
    first: bool,
    last_usage: Option<HarnessEvent>,
    /// When the limit the provider refused the turn on resets, as last reported.
    rejected_until: Option<i64>,
    /// When what the agent said since the last entry is to be kept.
    keep_at: Option<Instant>,
}

/// Whether the ended turn's session is the thread's from now on. A turn cut by a usage
/// limit ran in it, so the next one must go on there; a connection that closed proves nothing.
fn keeps_session(answer: &Result<TurnEnd, ConnectionError>) -> bool {
    matches!(answer, Ok(_) | Err(ConnectionError::UsageLimit(_)))
}

async fn accept(
    w: &TurnWatch,
    collector: &mut Collector,
    bus: &broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    seen: &mut Seen,
    mut e: HarnessEvent,
) {
    w.heard.mark();
    if seen.first && matches!(e, HarnessEvent::Chunk { .. }) {
        seen.first = false;
        tracing::info!("planner.first_output");
    }
    if let HarnessEvent::Usage { rate_limit, .. } = &e {
        // Recorded before the event is published, so the `usage` frame it
        // becomes carries these limits as the latest.
        let limits = rate_limit
            .as_ref()
            .and_then(|r| AccountLimits::from_report(r, &core_db::Storage::now()));
        if let Some(limits) = limits
            && let Err(error) = w
                .sessions
                .record_limits(&w.harness, w.opened.account.as_ref(), &limits)
                .await
        {
            tracing::error!(%error, "planner.record_limits_failed");
        }
        let rejected = rate_limit.as_ref().and_then(AccountLimits::rejected_until);
        seen.rejected_until = rejected.or(seen.rejected_until);
        seen.last_usage = Some(e.clone());
    }
    if let HarnessEvent::Compacted { trigger } = &e {
        // Before the event is published, so a turn queued behind this one
        // already owes the context.
        let forget = Forget::Compaction {
            operation: w.op_id.clone(),
            trigger: trigger.clone(),
        };
        if let Err(error) = w.sessions.forget_context(&w.thread_id, forget).await {
            tracing::error!(%error, "planner.context_forget_failed");
        }
    }
    // Only these two change what the collector's `live` answers; streamed text does not.
    let moved = matches!(e, HarnessEvent::ToolCall { .. } | HarnessEvent::Todos(_));
    let durable = collector.push(&e);
    let wrote = collector.wrote();
    if let Some(hold) = w.hold.as_ref().filter(|_| !wrote.is_empty()) {
        hold.wrote(&wrote);
    }
    PlannerTurn::persist(w, durable).await;
    if let HarnessEvent::Chunk { text, said, .. } = &mut e {
        (seen.keep_at).get_or_insert_with(|| Instant::now() + KEPT_WITHIN);
        // Before it is published, with its place in all that was said: whoever is given the
        // words so far knows by it which of the published ones they already hold.
        let mut activity = w.activity();
        activity.words.push_str(text);
        activity.said += text.len() as u64;
        *said = activity.said;
    }
    let _ = bus.send((w.thread_id.clone(), w.op_id.clone(), e));
    for card in collector.changed_cards() {
        let _ = bus.send((
            w.thread_id.clone(),
            w.op_id.clone(),
            HarnessEvent::Subagent(card),
        ));
    }
    for call in collector.changed_tools() {
        let _ = bus.send((
            w.thread_id.clone(),
            w.op_id.clone(),
            HarnessEvent::Tool(call),
        ));
    }
    if moved {
        let (tools, todos) = collector.live();
        let mut activity = w.activity();
        (activity.tools, activity.todos) = (tools, todos);
    }
}

impl PlannerTurn {
    pub(super) fn watch_turn(
        w: TurnWatch,
        mut rx: mpsc::UnboundedReceiver<HarnessEvent>,
        mut steers: mpsc::UnboundedReceiver<SteerRequest>,
        bus: broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    ) {
        let span = w.span.clone();
        tokio::spawn(
            async move {
                let mut collector = Collector::new(w.root.clone());
                let mut seen = Seen {
                    first: true,
                    last_usage: None,
                    rejected_until: None,
                    keep_at: None,
                };
                tracing::info!(session_id = %w.opened.session_id, how = w.opened.how,
                      "agent.invocation.start");
                // Notifications between turns belong to neither prompt.
                while let Ok(stale) = rx.try_recv() {
                    tracing::trace!(?stale, "planner.stale_event");
                }
                let answer = {
                    let prompt_future = w
                        .opened
                        .connection()
                        .prompt_blocks(&w.opened.session_id, &w.blocks);
                    tokio::pin!(prompt_future);
                    loop {
                        tokio::select! {
                            biased;
                            result = &mut prompt_future => break result,
                            // Before the events, or words that never pause would put it off.
                            () = sleep_until(seen.keep_at.unwrap_or_else(Instant::now)),
                                if seen.keep_at.is_some() =>
                            {
                                seen.keep_at = PlannerTurn::keep(&w, collector.words()).await;
                            }
                            event = rx.recv() => match event {
                                Some(event) => accept(
                                    &w,
                                    &mut collector,
                                    &bus,
                                    &mut seen,
                                    event,
                                )
                                .await,
                                // The adapter dropped its side: nothing more will
                                // arrive, and polling a closed channel would spin.
                                None => break prompt_future.await,
                            },
                            // Events queued so far came before the steer; the steered
                            // reply's stay unread until the steer is recorded (steer.rs).
                            Some(r) = steers.recv() => {
                                while let Ok(event) = rx.try_recv() {
                                    accept(&w, &mut collector, &bus, &mut seen, event)
                                        .await;
                                }
                                w.steer(&mut collector, r).await;
                            }
                        }
                    }
                };
                let Prompted { end: answer, usage } = answer;
                while let Ok(event) = rx.try_recv() {
                    accept(&w, &mut collector, &bus, &mut seen, event).await;
                }
                let observed = TurnObservation::from_usage(seen.last_usage.as_ref());
                let heard = Heard {
                    usage,
                    model: observed.observed_model.clone(),
                };
                PlannerTurn::persist(&w, collector.finish()).await;
                w.sessions
                    .give_back_events(&w.thread_id, &w.opened, rx)
                    .await;
                w.turn_end_seen.store(true, Ordering::SeqCst);
                let (subtype, stop_reason) = match &answer {
                    Ok(TurnEnd::Ended) => ("success", Some("end_turn".to_string())),
                    Ok(TurnEnd::Cancelled) => ("error", Some("cancelled".to_string())),
                    Ok(TurnEnd::Refused(reason)) => ("error", Some(reason.clone())),
                    Err(_) => ("error", None),
                };
                tracing::info!(
                    subtype,
                    stop_reason = stop_reason.as_deref().unwrap_or(""),
                    "planner.turn_end"
                );
                let _ = bus.send((
                    w.thread_id.clone(),
                    w.op_id.clone(),
                    HarnessEvent::TurnEnd {
                        subtype,
                        stop_reason,
                    },
                ));
                // A new session, or a fork's, is recorded when its first turn ends
                //; a resumed one is already the thread's.
                if keeps_session(&answer) && w.opened.how != "resume" {
                    let (thread, session) = (w.thread_id.clone(), w.opened.session_id.clone());
                    if let Err(error) = w
                        .storage
                        .write_txn(move |conn| {
                            Box::pin(async move {
                                core_threads::Threads::record_harness_session_in(
                                    conn, &thread, &session,
                                )
                                .await
                            })
                        })
                        .await
                    {
                        tracing::error!(%error, "planner.record_session_failed");
                    }
                }
                w.sessions.touch(&w.thread_id).await;
                // Before the ending is claimed, so a Stop's ending is looked at too, and
                // the turn `on_completed` starts next can ask about what was found.
                if let Some(hold) = &w.hold {
                    super::Turns::record_changes(
                        &w.store(),
                        &w.thread_id,
                        &w.op_id,
                        hold,
                        &w.noted,
                        collector.wrote_more(),
                    )
                    .await;
                }
                if let Some(own) = &w.own {
                    own.settle(&w.op_id, &w.noted).await;
                }
                if w.handles.claim(&w.op_id).await.is_none() {
                    return;
                }
                let ended = matches!(answer, Ok(TurnEnd::Ended));
                let result = match answer {
                    // Only a completed turn records an observation: a failed or
                    // cancelled one leaves it NULL, which a client shows as
                    // unavailable.
                    Ok(TurnEnd::Ended) => {
                        let observed = TurnObservation {
                            token_usage: heard.usage,
                            native_session_id: Some(w.opened.session_id.clone()),
                            ..observed
                        };
                        w.store()
                            .mark_operation_completed(
                                &w.op_id,
                                serde_json::json!({ "stop_reason": "end_turn" }),
                                &observed,
                            )
                            .await
                    }
                    Ok(TurnEnd::Cancelled) if w.cancel_requested.load(Ordering::SeqCst) => {
                        w.store()
                            .mark_operation_cancelled_with_usage(&w.op_id, &heard)
                            .await
                    }
                    Ok(TurnEnd::Cancelled) => {
                        w.store()
                            .mark_operation_failed_with_usage(
                                &w.op_id,
                                FailureStage::Run,
                                "the harness cancelled the turn on its own",
                                &heard,
                            )
                            .await
                    }
                    Ok(TurnEnd::Refused(reason)) => {
                        w.store()
                            .mark_operation_failed_with_usage(
                                &w.op_id,
                                FailureStage::Run,
                                &reason,
                                &heard,
                            )
                            .await
                    }
                    Err(ConnectionError::Closed) => {
                        if let Err(error) =
                            w.sessions.terminate_adapter(&w.thread_id, &w.opened).await
                        {
                            tracing::error!(%error, "planner.dead_adapter_cleanup_failed");
                        }
                        w.store()
                            .mark_operation_failed_with_usage(
                                &w.op_id,
                                FailureStage::Run,
                                "the harness exited during the turn",
                                &heard,
                            )
                            .await
                    }
                    Err(ConnectionError::UsageLimit(reason)) => {
                        // Closed, so the next turn resumes under whoever is signed in then.
                        if let Err(error) =
                            w.sessions.terminate_adapter(&w.thread_id, &w.opened).await
                        {
                            tracing::error!(%error, "planner.limited_adapter_cleanup_failed");
                        }
                        let account = w.opened.account.as_ref();
                        let now = time::OffsetDateTime::now_utc().unix_timestamp();
                        let cut = w
                            .sessions
                            .limit_cut(&w.harness, account, seen.rejected_until, now)
                            .await
                            .unwrap_or_else(|error| {
                                tracing::error!(%error, "planner.limit_time_unread");
                                LimitCut {
                                    resets_at: None,
                                    reported: false,
                                    account: account.cloned(),
                                }
                            });
                        w.store()
                            .mark_operation_cut(&w.op_id, &reason, &cut, &heard)
                            .await
                    }
                    Err(error) => {
                        let reason = match error {
                            ConnectionError::Rpc(reason) => reason,
                            other => other.to_string(),
                        };
                        w.store()
                            .mark_operation_failed_with_usage(
                                &w.op_id,
                                FailureStage::Run,
                                &reason,
                                &heard,
                            )
                            .await
                    }
                };
                let completed = ended && result.is_ok();
                if let Err(error) = result {
                    tracing::error!(%error, "planner.terminal_transition_failed");
                }
                if completed && let Some(next) = &w.on_completed {
                    next(w.thread_id.clone());
                }
            }
            .instrument(span),
        );
    }
}

impl PlannerTurn {
    pub async fn stop(
        storage: Arc<core_db::Storage>,
        handles: Arc<LiveHandles>,
        sessions: Arc<Harness>,
        op_id: &OperationId,
        requester: Actor,
    ) -> Result<StopOutcome, StorageError> {
        let store = super::store::TurnsStore { storage };
        store.request_cancellation(op_id, requester).await?;
        let Some((thread_id, session, flag, ended, span)) = ({
            let r = handles.0.lock().await;
            r.turns.get(op_id).map(|t| {
                (
                    t.thread_id.clone(),
                    t.session.clone(),
                    t.cancel_requested.clone(),
                    t.turn_end_seen.clone(),
                    t.span.clone(),
                )
            })
        }) else {
            tracing::info!(operation_id = %op_id, "planner.stop: not live, nothing to cancel");
            return Ok(StopOutcome::NotLive);
        };
        tracing::info!(parent: &span, "planner.stop");
        flag.store(true, Ordering::SeqCst);
        session.connection().cancel(&session.session_id);
        let deadline = Instant::now() + sessions.cancel_wait();
        while Instant::now() < deadline {
            if !handles.contains_internal(op_id).await {
                tracing::info!(parent: &span, "planner.stop: the turn named its own ending");
                return Ok(StopOutcome::ResolvedByTurn);
            }
            sleep(Duration::from_millis(10)).await;
        }
        // The prompt has answered and the watcher is recording its ending:
        // that ending stands, and the adapter it ran on is still sound.
        if ended.load(Ordering::SeqCst) {
            return Ok(StopOutcome::ResolvedByTurn);
        }
        let Some(turn) = handles.claim(op_id).await else {
            return Ok(StopOutcome::ResolvedByTurn);
        };
        if let Err(error) = sessions.terminate_adapter(&thread_id, &session).await {
            tracing::error!(parent: &turn.span, %error, "planner.stop_termination_failed");
            handles.restore(op_id.clone(), turn).await;
            return Ok(StopOutcome::TerminationFailed);
        }
        tracing::info!(parent: &span, "planner.stop: the harness did not confirm; tree reaped");
        store.mark_operation_cancelled(op_id).await?;
        Ok(StopOutcome::Cancelled)
    }
}
