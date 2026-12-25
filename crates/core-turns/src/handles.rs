//! One job: register live turns for watcher/stop arbitration.
use super::{
    model::{ActivityState, LiveActivity, OperationId},
    steer::SteerRequest,
};
use core_harness::OpenSession;
use core_threads::ThreadId;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, mpsc};

pub(crate) struct LiveTurn {
    pub(crate) thread_id: ThreadId,
    /// The session the prompt runs on: Stop cancels on it, and terminates
    /// its adapter — never one that replaced it.
    pub(crate) session: OpenSession,
    /// The tab that sent the turn: transport state, kept here only,
    /// never stored.
    pub(crate) client_tab: Option<String>,
    pub(crate) turn_end_seen: Arc<AtomicBool>,
    pub(crate) cancel_requested: Arc<AtomicBool>,
    /// Where Send now hands the watcher a message the adapter took.
    pub(crate) steer: mpsc::UnboundedSender<SteerRequest>,
    pub(crate) span: tracing::Span,
    pub(crate) activity: ActivityState,
    pub(crate) heard: Heard,
    /// The project paths the Planner said why it changed in this turn.
    pub(crate) noted: Noted,
}

/// When a turn's agent last reported anything, in Unix seconds, shared by the turn's
/// registration and its watcher. Begins at the registration.
#[derive(Clone)]
pub(crate) struct Heard(Arc<AtomicI64>);

impl Heard {
    pub(crate) fn begin() -> Self {
        Self(Arc::new(AtomicI64::new(Self::now())))
    }

    pub(crate) fn mark(&self) {
        self.0.store(Self::now(), Ordering::Relaxed);
    }

    pub(crate) fn at(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }

    fn now() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    }
}

/// The paths a turn's `project_change_note`s named, shared by its registration
/// and its watcher, which compares them with what changed when the turn settles.
pub(crate) type Noted = Arc<std::sync::Mutex<std::collections::BTreeSet<String>>>;

/// What Send now needs of the running turn of a thread.
pub(crate) struct SteerTarget {
    pub(crate) cancel_requested: Arc<AtomicBool>,
    pub(crate) steer: mpsc::UnboundedSender<SteerRequest>,
}
#[derive(Default)]
pub(crate) struct Registry {
    pub(crate) turns: HashMap<OperationId, LiveTurn>,
    closed: bool,
}
#[derive(Default)]
pub struct LiveHandles(pub(crate) Mutex<Registry>);
impl LiveHandles {
    pub(crate) async fn activity_for(&self, thread: &ThreadId) -> Option<LiveActivity> {
        let registry = self.0.lock().await;
        let (op, turn) = registry
            .turns
            .iter()
            .find(|(_, turn)| &turn.thread_id == thread)?;
        let activity = turn
            .activity
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        Some(LiveActivity {
            op: op.clone(),
            tools: activity.tools.clone(),
            todos: activity.todos.clone(),
            words: activity.words.clone(),
            said: activity.said,
        })
    }
    pub(crate) async fn register(
        &self,
        op: OperationId,
        turn: LiveTurn,
    ) -> Result<(), Box<LiveTurn>> {
        let mut r = self.0.lock().await;
        if r.closed {
            return Err(Box::new(turn));
        }
        r.turns.insert(op, turn);
        Ok(())
    }
    pub(crate) async fn claim(&self, op: &OperationId) -> Option<LiveTurn> {
        self.0.lock().await.turns.remove(op)
    }
    pub(crate) async fn contains_internal(&self, op: &OperationId) -> bool {
        self.0.lock().await.turns.contains_key(op)
    }
    pub(crate) async fn restore(&self, op: OperationId, turn: LiveTurn) {
        self.0.lock().await.turns.insert(op, turn);
    }
    pub(crate) async fn close(&self) -> Vec<OperationId> {
        let mut r = self.0.lock().await;
        r.closed = true;
        r.turns.keys().cloned().collect()
    }
    /// The turn running on `thread`, if one is: what the Planner's
    /// `draft_start` anchors its derived command id to.
    #[cfg(feature = "test-support")]
    pub async fn running_for(&self, thread: &ThreadId) -> Option<OperationId> {
        self.running_turn(thread).await.map(|(op, _)| op)
    }
    /// As `running_for`, with the tab that sent the turn: whom `plan_show`
    /// signals.
    #[cfg(feature = "test-support")]
    pub async fn running_turn(&self, thread: &ThreadId) -> Option<(OperationId, Option<String>)> {
        let r = self.0.lock().await;
        r.turns
            .iter()
            .find(|(_, turn)| &turn.thread_id == thread)
            .map(|(op, turn)| (op.clone(), turn.client_tab.clone()))
    }
    /// The running turn of `thread`, as Send now reaches it.
    pub(crate) async fn steer_target(&self, thread: &ThreadId) -> Option<SteerTarget> {
        let r = self.0.lock().await;
        r.turns
            .iter()
            .find(|(_, t)| &t.thread_id == thread)
            .map(|(_, t)| SteerTarget {
                cancel_requested: t.cancel_requested.clone(),
                steer: t.steer.clone(),
            })
    }
    /// The noted paths of the turn running on `thread`, if one is.
    pub(crate) async fn noted_for(&self, thread: &ThreadId) -> Option<Noted> {
        let r = self.0.lock().await;
        r.turns
            .values()
            .find(|t| &t.thread_id == thread)
            .map(|t| t.noted.clone())
    }
    pub async fn is_closed(&self) -> bool {
        self.0.lock().await.closed
    }
    #[cfg(feature = "test-support")]
    pub async fn contains(&self, op: &OperationId) -> bool {
        self.0.lock().await.turns.contains_key(op)
    }
    /// What shutdown does first: closes the registry to new turns.
    #[cfg(feature = "test-support")]
    pub async fn close_for_test(&self) {
        self.close().await;
    }
}

impl LiveHandles {
    pub(crate) async fn client_tab_for(&self, op: &OperationId) -> Option<String> {
        self.0
            .lock()
            .await
            .turns
            .get(op)
            .and_then(|turn| turn.client_tab.clone())
    }
}
