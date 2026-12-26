//! One job: one subscriber's durable replay, handoff and live phase.
//!
//! Every live source is taken BEFORE a single journal row is read (see
//! `Events::subscribe`):
//!
//! - the storage's committed-sequence signal (raised after each
//!   commit that appended to the journal). A commit that lands while the
//!   replay is being read shows up as a pending change, so it cannot fall into
//!   the gap between the replay's last read and the live phase.
//! - the transient bus, for what is never stored: deltas and turn ends;
//!   and beside it the session's options and `/` list and `plan_show`'s
//!   signals.
//!
//! Durable events reach the subscriber only by reading the journal after
//! `last_seq` — in the replay, and again on every signal change in the live
//! phase — so each one is delivered once, in sequence order, and
//! de-duplication by `seq` is structural rather than left to the client. The
//! bus's `Entry` items are therefore not delivered: the same entry arrives as
//! its durable `ThreadEntryAppended` event. Items for another thread are
//! dropped.
//!
//! What a running turn said since its last entry is in neither: it is sent after
//! `caught-up` as the first delta. Two sequences keep each word there once:
//!
//! - the journal's joins the words to the entries. The turn empties its words
//!   before it writes them as an entry, and they are sent only when nothing was
//!   committed since the journal was last read.
//! - the turn's count of what was said joins the words to the bus. `told` is how
//!   far this subscriber has it, in words or in entries, and a queued delta that
//!   ends at or before it is dropped.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use shadows_agent::choices::{Offered, SessionChoices};
use shadows_agent::events::{
    AccountLimits, HarnessEvent, SlashCommand, SubagentCard, TodoItem, ToolLive,
};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};

use super::store::EventsStore;
use super::{EventCursor, StoredEvent};
use core_harness::{BackgroundTask, Harness};
use core_operations::OperationId;
use core_plans::UiSignal;
use core_projects::ProjectId;
use core_threads::ThreadId;
use core_turns::Turns;

/// How many journal rows one read returns; the replay reads until one is empty.
const BATCH: i64 = 500;

/// One frame of a thread's stream, in the order the subscriber must see it.
#[derive(Debug)]
pub enum Delivery {
    /// The open session's background tasks, whole, after `caught-up` when
    /// not empty and after each change. Transient.
    Tasks {
        op: Option<OperationId>,
        tasks: Vec<BackgroundTask>,
    },
    /// One journal event, once each, in `seq` order.
    Durable(StoredEvent),
    /// The replay is over; `seq` is the last one it delivered.
    CaughtUp { seq: i64 },
    /// Streamed text of a running turn. Transient: after `caught-up` what the turn
    /// said since its last entry comes first, as one.
    Delta { op: OperationId, text: String },
    /// A running turn's subagent card, whole, after a change.
    /// Transient: its entry is written when it ends.
    Subagent { op: OperationId, card: SubagentCard },
    /// A running turn's tool call, whole, after a change. Transient: its entry is
    /// written when the call ends; after `caught-up` each open call is sent again.
    Tool { op: OperationId, call: ToolLive },
    /// A running turn's task list, whole, after an update. Transient: sent again
    /// after `caught-up` when the turn has one.
    Todos {
        op: OperationId,
        entries: Vec<TodoItem>,
    },
    /// The harness finished a turn. Transient.
    TurnEnd {
        op: OperationId,
        subtype: &'static str,
        stop_reason: Option<String>,
    },
    /// The session's context use, with the account limits its harness last
    /// reported (`None` when unknown). A `size` of 0 is no window. Transient.
    Usage {
        thread: ThreadId,
        used: u64,
        size: u64,
        limits: Option<AccountLimits>,
    },
    /// The session's choices changed, after the policy. Transient.
    Options {
        thread: ThreadId,
        choices: SessionChoices,
    },
    /// The Planner showed a plan. Its card was delivered first, as a
    /// `Durable` `PlanShown` event. Transient.
    PlanShow(UiSignal),
    /// The harness's `/` list: after `caught-up` when the thread has
    /// one, and on every change. Transient.
    Commands {
        thread: ThreadId,
        commands: Vec<SlashCommand>,
    },
    /// This subscriber fell behind a live source; transient items were
    /// dropped, durable ones were not.
    Lagged,
    /// The journal could not be read. The subscription is over: the next
    /// `next` answers why.
    Fatal(String),
}

/// The live sources, taken before the replay is read.
pub(super) struct Live {
    since: i64,
    committed: watch::Receiver<i64>,
    /// A thread stream's live sources; a project stream reads the committed watch only,
    /// so it holds none and no thread sender keeps history for it.
    thread: Option<ThreadLive>,
}

impl Live {
    pub(super) fn capture(
        committed: watch::Receiver<i64>,
        subscribe: impl FnOnce() -> Option<ThreadLive>,
    ) -> Self {
        // A message can commit while the receivers are being installed. Its
        // deltas may already be queued, so replay must include it in told_by.
        // Release the watch borrow before installing any receiver.
        let since = *committed.borrow();
        let thread = subscribe();
        Self {
            since,
            committed,
            thread,
        }
    }
}

/// What only a thread stream reads live, taken before its replay.
pub(super) struct ThreadLive {
    pub(super) bus: broadcast::Receiver<(ThreadId, OperationId, HarnessEvent)>,
    pub(super) options: broadcast::Receiver<(ThreadId, Offered)>,
    pub(super) commands: broadcast::Receiver<(ThreadId, Vec<SlashCommand>)>,
    pub(super) signals: broadcast::Receiver<UiSignal>,
    pub(super) tasks: broadcast::Receiver<(ThreadId, u64, Vec<BackgroundTask>)>,
}

pub(super) enum Scope {
    Thread(ThreadId),
    Project(ProjectId),
}

/// One subscriber's replay-then-live stream, filtered by its scope.
pub struct Subscription {
    scope: Scope,
    store: EventsStore,
    harness: Arc<Harness>,
    /// Where a thread stream reads its running turn's activity; a project
    /// stream has none.
    turns: Option<Turns>,
    live: Live,
    /// The highest `seq` delivered, starting at the client's `after`.
    last_seq: i64,
    /// Journal rows read and not yet delivered, in `seq` order.
    read: VecDeque<StoredEvent>,
    /// The journal may hold rows after `last_seq`: true for the replay, and
    /// again each time the committed-sequence signal moves.
    reading: bool,
    caught_up: bool,
    /// `caught-up` was just sent on a thread stream: the `/` list follows.
    commands_due: bool,
    /// `caught-up` was just sent on a thread stream: the running turn's words
    /// since its last entry, open calls and task list follow, before the `/` list.
    activity_due: bool,
    /// `caught-up` was just sent on a thread stream: the session's task list
    /// follows when it is not empty, before the running turn's activity.
    tasks_due: bool,
    /// The revision of the list last sent; a queued older change is skipped.
    task_revision: u64,
    /// Activity frames read and not yet delivered.
    activity: VecDeque<Delivery>,
    /// The newest commit known of as the live sources were taken: what was said before a later
    /// one may still be on the bus.
    since: i64,
    /// How much of what a turn said this subscriber has, for each turn it has not seen end.
    told: HashMap<OperationId, u64>,
    /// What woke while the journal held rows that were committed before it: they go first.
    held: Option<Woke>,
    /// Why the stream is over, once it is.
    over: Option<&'static str>,
}

impl Subscription {
    pub(super) fn new(
        scope: Scope,
        after: i64,
        store: EventsStore,
        harness: Arc<Harness>,
        turns: Option<Turns>,
        live: Live,
    ) -> Self {
        let since = live.since;
        Self {
            scope,
            store,
            harness,
            turns,
            live,
            last_seq: after,
            read: VecDeque::new(),
            reading: true,
            caught_up: false,
            commands_due: false,
            activity_due: false,
            tasks_due: false,
            task_revision: 0,
            activity: VecDeque::new(),
            since,
            told: HashMap::new(),
            held: None,
            over: None,
        }
    }

    /// The next frame, or `Err(why)` once over, `why` being the text
    /// `sse.closed` logs.
    ///
    /// The journal is drained before any live source is polled, and the live
    /// sources are polled `biased`, journal first: a publisher commits
    /// (raising the signal) before it sends the transient item that follows,
    /// so a turn's `TurnEnd` stays behind the durable entry it ends. An item
    /// that woke all the same as the signal was raised is held until the
    /// journal is read.
    pub async fn next(&mut self) -> Result<Delivery, &'static str> {
        loop {
            if let Some(why) = self.over {
                return Err(why);
            }
            if let Some(event) = self.read.pop_front() {
                self.last_seq = event.seq;
                if event.seq > self.since {
                    self.told_by(&event).await;
                }
                return Ok(Delivery::Durable(event));
            }
            if self.reading {
                if let Some(fatal) = self.read_journal().await {
                    return Ok(fatal);
                }
                if !self.read.is_empty() {
                    continue;
                }
                self.reading = false;
                if !self.caught_up {
                    self.caught_up = true;
                    self.commands_due = matches!(self.scope, Scope::Thread(_));
                    self.activity_due = self.commands_due;
                    self.tasks_due = self.commands_due;
                    return Ok(Delivery::CaughtUp { seq: self.last_seq });
                }
                continue;
            }
            if self.tasks_due {
                self.tasks_due = false;
                if let Scope::Thread(thread) = &self.scope {
                    let (revision, tasks) = self.harness.task_snapshot(thread);
                    self.task_revision = revision;
                    if !tasks.is_empty() {
                        let op = match &self.turns {
                            Some(turns) => turns.live_activity(thread).await.map(|a| a.op),
                            None => None,
                        };
                        return Ok(Delivery::Tasks { op, tasks });
                    }
                }
            }
            if self.activity_due {
                self.load_activity().await;
                if self.committed_since_read() {
                    // The entry that those words follow may be among the new rows.
                    self.activity.clear();
                    continue;
                }
                self.activity_due = false;
            }
            if let Some(delivery) = self.activity.pop_front() {
                return Ok(delivery);
            }
            if self.commands_due {
                self.commands_due = false;
                if let Scope::Thread(thread) = &self.scope
                    && let Some(commands) = self.harness.commands_of(thread)
                {
                    let thread = thread.clone();
                    return Ok(Delivery::Commands { thread, commands });
                }
            }
            if let Some(delivery) = self.live().await {
                return delivery;
            }
        }
    }

    /// Whether something was committed since the signal was last seen; the journal is then read
    /// next.
    fn committed_since_read(&mut self) -> bool {
        // A closed signal is not a commit: `live` ends the stream for it.
        let moved = self.live.committed.has_changed().unwrap_or(false);
        if moved {
            self.live.committed.mark_unchanged();
            self.reading = true;
        }
        moved
    }

    /// Moves `told` for a message that became an entry: what was said up to it is in the
    /// journal, and the bus may still hold it as deltas.
    async fn told_by(&mut self, event: &StoredEvent) {
        let (Scope::Thread(thread), Some(turns), Some(op)) =
            (&self.scope, &self.turns, &event.operation_id)
        else {
            return;
        };
        let message = event.kind == "ThreadEntryAppended"
            && serde_json::from_str::<serde_json::Value>(&event.payload_json)
                .is_ok_and(|entry| entry["kind"] == "AgentMessage");
        if !message {
            return;
        }
        let entered = match turns.live_activity(thread).await {
            Some(live) if live.op == *op => live.said - live.words.len() as u64,
            // It is over, and all that it said was written before that.
            _ => u64::MAX,
        };
        let told = self.told.entry(op.clone()).or_default();
        *told = entered.max(*told);
    }

    /// Queues what the running turn said since its last entry, then its open calls, then its
    /// task list, if it has any.
    async fn load_activity(&mut self) {
        let (Scope::Thread(thread), Some(turns)) = (&self.scope, &self.turns) else {
            return;
        };
        let Some(activity) = turns.live_activity(thread).await else {
            return;
        };
        let op = activity.op;
        self.told.insert(op.clone(), activity.said);
        if !activity.words.is_empty() {
            self.activity.push_back(Delivery::Delta {
                op: op.clone(),
                text: activity.words,
            });
        }
        for call in activity.tools {
            self.activity.push_back(Delivery::Tool {
                op: op.clone(),
                call,
            });
        }
        if let Some(entries) = activity.todos {
            self.activity.push_back(Delivery::Todos { op, entries });
        }
    }

    /// Reads the journal after `last_seq` into `read`. `Some(Fatal)` when it
    /// could not be read, which ends the subscription.
    async fn read_journal(&mut self) -> Option<Delivery> {
        let cursor = EventCursor(self.last_seq);
        let batch = match &self.scope {
            Scope::Thread(thread) => self.store.read_events_after(cursor, thread, BATCH).await,
            Scope::Project(project) => {
                self.store
                    .read_project_events_after(cursor, project, BATCH)
                    .await
            }
        };
        match batch {
            Ok(batch) => {
                self.read.extend(batch);
                None
            }
            Err(e) => {
                // The cause is logged here; the client is told only
                // what it needs to know — that the stream is over.
                tracing::error!(error = %e, "sse.replay_failed");
                self.over = Some("error: journal read failed");
                Some(Delivery::Fatal("the journal could not be read".into()))
            }
        }
    }

    /// Waits for one live source to wake, with committed events first, then bus,
    /// options, signals. `None` when it woke for nothing to deliver: the
    /// journal moved (it is read next), or the item is another thread's.
    async fn live(&mut self) -> Option<Result<Delivery, &'static str>> {
        // Project notifications are durable only, on the same committed watch.
        if matches!(self.scope, Scope::Project(_)) {
            return match self.live.committed.changed().await {
                Ok(()) => {
                    self.reading = true;
                    None
                }
                Err(_) => Some(self.end("shutdown: storage closed")),
            };
        }
        // The select only decides which source woke; acting on it happens
        // after, so no borrowed `watch::Ref` is held across an await.
        let Some(thread) = self.live.thread.as_mut() else {
            return Some(self.end("shutdown: a thread stream without its live sources"));
        };
        let woke = match self.held.take() {
            Some(held) => held,
            None => {
                let woke = tokio::select! {
                    biased;
                    changed = self.live.committed.changed() => Woke::Committed(changed.is_ok()),
                    received = thread.bus.recv() => Woke::Bus(received),
                    offered = thread.options.recv() => Woke::Options(offered),
                    listed = thread.commands.recv() => Woke::Commands(listed),
                    tasks = thread.tasks.recv() => Woke::Tasks(tasks),
                    signal = thread.signals.recv() => Woke::Signal(signal),
                };
                if !matches!(woke, Woke::Committed(_)) && self.committed_since_read() {
                    self.held = Some(woke);
                    return None;
                }
                woke
            }
        };
        match woke {
            Woke::Committed(true) => {
                self.reading = true;
                None
            }
            Woke::Committed(false) => Some(self.end("shutdown: storage closed")),
            Woke::Bus(Ok((thread, op, item)))
                if matches!(
                    &self.scope,
                    Scope::Thread(own) if own == &thread
                ) =>
            {
                self.transient(thread, op, item).await.map(Ok)
            }
            Woke::Options(Ok((thread, offered)))
                if matches!(
                    &self.scope,
                    Scope::Thread(own) if own == &thread
                ) =>
            {
                // `None` when the thread's policy cannot be read; the next
                // opening answers.
                let choices = self.harness.choices(&thread, &offered).await.ok()?;
                Some(Ok(Delivery::Options { thread, choices }))
            }
            Woke::Signal(Ok(signal))
                if matches!(
                    &self.scope,
                    Scope::Thread(own) if own == &signal.thread_id
                ) =>
            {
                // The card's durable event was committed before the signal
                // was sent, so the journal has already delivered it.
                Some(Ok(Delivery::PlanShow(signal)))
            }
            Woke::Commands(Ok((thread, commands)))
                if matches!(
                    &self.scope,
                    Scope::Thread(own) if own == &thread
                ) =>
            {
                Some(Ok(Delivery::Commands { thread, commands }))
            }
            Woke::Tasks(Ok((thread, revision, tasks)))
                if matches!(
                    &self.scope,
                    Scope::Thread(own) if own == &thread
                ) =>
            {
                if revision <= self.task_revision {
                    return None;
                }
                self.task_revision = revision;
                let op = match &self.turns {
                    Some(turns) => turns.live_activity(&thread).await.map(|a| a.op),
                    None => None,
                };
                Some(Ok(Delivery::Tasks { op, tasks }))
            }
            Woke::Bus(Ok(_))
            | Woke::Options(Ok(_))
            | Woke::Commands(Ok(_))
            | Woke::Tasks(Ok(_))
            | Woke::Signal(Ok(_)) => None,
            // Spec A subscriber falling behind or disconnecting
            // never cancels work. It resubscribes with its last seq.
            Woke::Bus(Err(RecvError::Lagged(_)))
            | Woke::Options(Err(RecvError::Lagged(_)))
            | Woke::Commands(Err(RecvError::Lagged(_)))
            | Woke::Tasks(Err(RecvError::Lagged(_)))
            | Woke::Signal(Err(RecvError::Lagged(_))) => Some(Ok(Delivery::Lagged)),
            Woke::Bus(Err(RecvError::Closed)) => Some(self.end("shutdown: bus closed")),
            Woke::Options(Err(RecvError::Closed)) => Some(self.end("shutdown: options closed")),
            Woke::Commands(Err(RecvError::Closed)) => Some(self.end("shutdown: commands closed")),
            Woke::Tasks(Err(RecvError::Closed)) => Some(self.end("shutdown: tasks closed")),
            Woke::Signal(Err(RecvError::Closed)) => Some(self.end("shutdown: signals closed")),
        }
    }

    /// A bus item of this thread as a frame, or `None` for one this stream
    /// does not deliver: entries arrive durable, options through the options
    /// watch, and text it has been told already is not said again.
    async fn transient(
        &mut self,
        thread: ThreadId,
        op: OperationId,
        item: HarnessEvent,
    ) -> Option<Delivery> {
        Some(match item {
            HarnessEvent::Usage { used, size, .. } => Delivery::Usage {
                limits: self.harness.limits_of(&thread).await,
                thread,
                used,
                size,
            },
            HarnessEvent::Chunk { text, said, .. } => {
                if (self.told.get(&op)).is_some_and(|until| said <= *until) {
                    return None;
                }
                Delivery::Delta { op, text }
            }
            HarnessEvent::Subagent(card) => Delivery::Subagent { op, card },
            HarnessEvent::Tool(call) => Delivery::Tool { op, call },
            HarnessEvent::Todos(entries) => Delivery::Todos { op, entries },
            HarnessEvent::TurnEnd {
                subtype,
                stop_reason,
            } => {
                self.told.remove(&op);
                Delivery::TurnEnd {
                    op,
                    subtype,
                    stop_reason,
                }
            }
            _ => return None,
        })
    }

    fn end(&mut self, why: &'static str) -> Result<Delivery, &'static str> {
        self.over = Some(why);
        Err(why)
    }
}

/// Which live source woke, and what it held.
enum Woke {
    Committed(bool),
    Bus(Result<(ThreadId, OperationId, HarnessEvent), RecvError>),
    Options(Result<(ThreadId, Offered), RecvError>),
    Commands(Result<(ThreadId, Vec<SlashCommand>), RecvError>),
    Tasks(Result<(ThreadId, u64, Vec<BackgroundTask>), RecvError>),
    Signal(Result<UiSignal, RecvError>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_during_subscription_is_new_for_delta_deduplication() {
        let (writer, committed) = watch::channel(10);
        let live = Live::capture(committed, || {
            writer.send_replace(11);
            None
        });
        assert_eq!(live.since, 10);
        assert_eq!(*live.committed.borrow(), 11);
        assert!(live.committed.has_changed().unwrap());
    }
}
