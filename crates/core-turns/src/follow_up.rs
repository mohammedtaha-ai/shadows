//! One job: what an agent goes on to do by itself is a turn of its thread.
//!
//! Claude Code answers by itself when a command it left in the background ends. The adapter
//! says when that work begins and ends, so it is recorded, shown, stopped and counted as any
//! other turn, and the thread is busy meanwhile.
use std::sync::atomic::Ordering;
use std::time::Duration;

use core_db::StorageError;
use core_threads::{ThreadId, Threads};
use shadows_agent::connection::{ConnectionError, PromptResult, TurnEnd};
use shadows_agent::events::{FollowUp, HarnessEvent, TurnUsage};
use tokio::sync::{broadcast::error::RecvError, mpsc};
use tokio::time::Instant;

use super::entries::Collector;
use super::model::OperationId;
use super::spawn::Launch;
use super::steer::SteerRequest;
use super::turn::{PlannerTurn, Seen, TurnWatch, Work, accept};
use super::{Bus, Turns, TurnsError};

/// The longest the turn before it may take to record its ending.
const TURN_BEFORE: Duration = Duration::from_secs(60);
/// The adapter reports the context and the cost right after it says the work ended.
const LAST_REPORT: Duration = Duration::from_secs(2);

/// Follows every session for as long as it is kept.
pub struct FollowUps(tokio::task::JoinHandle<()>);

impl Drop for FollowUps {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Turns {
    /// Begins a turn whenever a session goes on by itself.
    pub fn follow_sessions(&self) -> FollowUps {
        let (turns, mut began) = (self.clone(), self.sessions.watch_follow_ups());
        FollowUps(tokio::spawn(async move {
            loop {
                match began.recv().await {
                    Ok(thread) => {
                        let turns = turns.clone();
                        tokio::spawn(async move {
                            if let Err(error) = turns.follow(&thread).await {
                                tracing::error!(thread_id = %thread, %error, "follow_up.not_begun");
                            }
                        });
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::error!(missed, "follow_up.signals_lost");
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        }))
    }

    async fn follow(&self, thread: &ThreadId) -> Result<(), TurnsError> {
        let Some((opened, events, why)) = self.sessions.lease_follow_up(thread, TURN_BEFORE).await
        else {
            return Ok(());
        };
        let recorded = self.record_follow_up(thread, &why).await;
        let (operation, context) = match recorded {
            Ok(recorded) => recorded,
            Err(error) => {
                self.sessions
                    .give_back_events(thread, &opened, events)
                    .await;
                return Err(error);
            }
        };
        let hold = self.code.hold_comparing(&context.project_id).await;
        Launch {
            runtime: self.runtime.clone(),
            storage: self.storage.clone(),
            handles: self.handles.clone(),
            sessions: self.sessions.clone(),
            opened,
            bus: self.bus.clone(),
            span: PlannerTurn::span(&operation, thread),
            thread_id: thread.clone(),
            root: context.project_directory,
            harness: context.harness,
            operation_id: operation,
            work: Work::Own,
            withholds: None,
            client_tab: None,
            events,
            on_completed: Some(self.on_completed()),
            hold: Some(hold),
        }
        .run()
        .await?;
        Ok(())
    }

    /// Waits while the turn before it records its ending: its events were given back first.
    async fn record_follow_up(
        &self,
        thread: &ThreadId,
        why: &str,
    ) -> Result<(OperationId, core_threads::TurnContext), TurnsError> {
        let mut conn = (self.storage.reader().acquire().await).map_err(StorageError::from)?;
        let context = Threads::turn_context_in(&mut conn, thread).await?;
        drop(conn);
        let deadline = Instant::now() + TURN_BEFORE;
        loop {
            let runtime = self.runtime.instance_id();
            match self.store.start_follow_up(thread, runtime, why).await {
                Err(TurnsError::ThreadBusy) if Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                begun => return Ok((begun?, context)),
            }
        }
    }

    /// The newest turn the agent began by itself after `turn`, as its continuation.
    pub async fn went_on_after(
        &self,
        thread: &ThreadId,
        turn: &OperationId,
    ) -> Result<Option<OperationId>, TurnsError> {
        Ok(self.store.went_on_after(thread, turn).await?)
    }
}

/// Reads the session's own work until the adapter says it ended.
pub(super) async fn read(
    w: &TurnWatch,
    collector: &mut Collector,
    bus: &Bus,
    seen: &mut Seen,
    rx: &mut mpsc::UnboundedReceiver<HarnessEvent>,
    steers: &mut mpsc::UnboundedReceiver<SteerRequest>,
) -> Result<PromptResult, ConnectionError> {
    let work = w.opened.connection().own_work(&w.opened.session_id);
    let mut usage: Option<TurnUsage> = None;
    let mut ended: Option<(String, Instant)> = None;
    loop {
        let last = ended.as_ref().map(|(_, until)| *until);
        tokio::select! {
            biased;
            event = rx.recv() => match event {
                None => return Err(ConnectionError::Closed),
                Some(HarnessEvent::FollowUp(FollowUp::Ended { state })) => {
                    ended = Some((state, Instant::now() + LAST_REPORT));
                }
                Some(HarnessEvent::Spent(more)) => add(&mut usage, more),
                Some(event) => {
                    let reported = matches!(event, HarnessEvent::Usage { .. });
                    accept(w, collector, bus, seen, event).await;
                    if reported && ended.is_some() {
                        break;
                    }
                }
            },
            Some(asked) = steers.recv() => w.steer(collector, asked).await,
            _ = tokio::time::sleep_until(last.unwrap_or_else(Instant::now)), if last.is_some() => break,
        }
    }
    let cost = work.finish().await;
    if let Some(usage) = &mut usage {
        usage.cost = cost;
    }
    let state = ended.map_or_else(String::new, |(state, _)| state);
    let end = match state.as_str() {
        _ if w.cancel_requested.load(Ordering::SeqCst) => TurnEnd::Cancelled,
        "stopped" => TurnEnd::Cancelled,
        "failed" => TurnEnd::Refused("the agent's own work failed".into()),
        _ => TurnEnd::Ended,
    };
    Ok(PromptResult { end, usage })
}

/// One stretch of work may have several answers.
fn add(sum: &mut Option<TurnUsage>, more: TurnUsage) {
    let Some(sum) = sum else {
        *sum = Some(more);
        return;
    };
    sum.input_tokens += more.input_tokens;
    sum.output_tokens += more.output_tokens;
    sum.cached_read_tokens += more.cached_read_tokens;
    sum.cached_write_tokens += more.cached_write_tokens;
    sum.total_tokens += more.total_tokens;
}
