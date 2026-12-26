//! One job: starting and stopping a Planner turn —
//! the `Turns` service.
//!
//! `send` follows one order: a replay is
//! answered first; the harness is checked, then the thread's busyness, before
//! the session is touched; the session is opened, then its events leased,
//! before any setting changes; the one transaction checks busyness again,
//! atomically; only then does the turn run. `stop` is Stop as the local user.
//!
//! `record` is the checks and the one transaction, `queue` the waiting
//! messages, `changes` the Planner's project changes, looked for when its turn
//! ends and asked about by the next, `weight` how much could go wrong with them. `spawn` registers a committed turn and commits `Running`,
//! `turn` records its ending and arbitrates it with Stop, `handles` is the registry of live
//! turns, `entries` turns harness events into entries, `writes` finds the files a
//! turn's own calls wrote, `subagents` gathers a
//! subagent's calls into its card, `shutdown` stops every
//! turn when the runtime stops, `model` holds the operation types and
//! `store` the turn queries. All are private: a caller starts or stops a turn
//! through `Turns` only.

mod apart;
mod audit;
mod changes;
mod design_context;
mod design_handoff;
pub use design_handoff::{DesignHandoff, HandoffResult};
mod design_brief;
mod design_publication;
mod design_selection;
mod design_session;
pub use design_selection::SetDesignTargets;
mod design_targets;
mod project_conversation;
pub use design_targets::{
    DesignPage, DesignTarget, ProjectRole, RoleCatalog, RoleChoice, TargetFilter, TaskEvidence,
};
pub use project_conversation::CreateThread;
mod entries;
mod error;
mod handles;
mod hunks;
mod model;
mod pass_on;
mod plan_show;
mod planning;
mod prompt;
mod questions;
mod queue;
mod record;
mod recover;
mod remove;
mod shutdown;
mod spawn;
mod stage;
mod standing;
mod steer;
mod store;
mod subagents;
#[cfg(feature = "test-support")]
mod testing;
mod tools;
mod turn;
mod weight;
mod writes;

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use shadows_agent::TurnSettings;

pub use apart::OwnWork;
pub use changes::{ChangeNoted, ChangeNoter};
pub use core_harness::BegunBy;
pub use handles::LiveHandles;
pub use model::{
    Asked, InvocationView, Notice, Operation, OperationId, QuestionId, QuestionOption, Queued,
    QueuedMessage, QueuedMessageId, SentNow,
};
pub use spawn::{OnCompleted, PlannerTurnRequest, StartError};
pub use standing::{OpenQuestion, OpenTool, TurnSign};
pub use store::{NewQueued, QueueAnswer};

use prompt::Prompt;
use record::Turn;
use store::Dequeue;

pub use turn::PlannerTurn;
pub use turn::StopOutcome;

/// A running turn's live harness events, for every live subscriber.
pub type Bus =
    tokio::sync::broadcast::Sender<(ThreadId, OperationId, shadows_agent::events::HarnessEvent)>;
use codebase::Codebase;
use core_db::{Actor, CommandContext, Storage, StorageError};
use core_harness::{Harness, LeaseError};
use core_instructions::Instructions;
use core_plans::{Focus, PlanId};
use core_projects::Projects;
use core_runtime::Runtime;
use core_runtime::StopKind;
use core_standards::Standards;
use core_threads::ThreadId;
use core_workspaces::Workspaces;
pub use error::TurnsError;
pub use model::LiveActivity;

/// What the turn machinery needs for tests that drive it below `Turns`:
/// `shadows_core::testing` re-exports these, and nothing outside the crate
/// reaches them otherwise.
#[cfg(feature = "test-support")]
pub mod for_tests {
    pub use super::model::FailureStage;
    pub use super::spawn::PlannerTurnRequest;
    pub use super::store::{Dequeue, InvocationVersions, NewTurn, StartedTurn};
    pub use super::turn::{PlannerTurn, StopOutcome};
}

/// Turns: what storage holds, the runtime that owns their operations, the
/// sessions they prompt on, the registry of live turns, the bus their live
/// events go out on, the code index a turn's project is touched in, and the
/// code record a Planner's context carries.
#[derive(Clone)]
pub struct Turns {
    storage: Arc<Storage>,
    store: store::TurnsStore,
    operations: core_operations::Operations,
    runtime: Arc<Runtime>,
    sessions: Arc<Harness>,
    handles: Arc<LiveHandles>,
    bus: Bus,
    code: Codebase,
    instructions: Instructions,
    standards: Standards,
    projects: Projects,
    plans: core_plans::Plans,
    design: core_design::Design,
    /// Read for the code record layer of a Planner's context.
    code_record: code_record::CodeRecord,
    ui: tokio::sync::broadcast::Sender<core_plans::UiSignal>,
    /// Where a Planner writes its own changes.
    workspaces: Workspaces,
}

/// A person's turn, as the route received it.
#[derive(Clone)]
pub struct SendTurn {
    /// The idempotency key.
    pub command_id: String,
    pub prompt: String,
    pub attachments: Vec<core_threads::AttachmentId>,
    pub model: String,
    pub mode: String,
    pub effort: Option<String>,
    /// The task the person points at; part of the command.
    pub focus: Option<Focus>,
    /// The plan the person chose to continue; part of the command.
    pub plan: Option<PlanId>,
    /// The sending tab, kept in memory for the turn only; not part of the
    /// command, never stored.
    pub client_tab: Option<String>,
}

/// The waiting message a turn sends: its row, Send now's own command, and
/// the notice the row is, if it is one.
type Dequeued = (QueuedMessageId, Option<CommandContext>, Option<Notice>);

/// `turn.start`'s command for `turn` on `thread`: `send` asks its
/// replay first, and `queue` asks the replay of the start it derived. A
/// notice's turn is the executor's command, the notice part of it.
fn start_command(
    command_id: String,
    thread: &ThreadId,
    turn: &SendTurn,
    notice: Option<&Notice>,
) -> CommandContext {
    let mut params = serde_json::json!({
        "thread_id": thread,
        "prompt": turn.prompt,
        "model": turn.model,
        "mode": turn.mode,
        "effort": turn.effort,
    });
    // Omit absent focus from the fingerprint so plain-turn retries keep their identity.
    if let Some(focus) = &turn.focus {
        params["focus"] = serde_json::json!(focus);
    }
    if let Some(plan) = &turn.plan {
        params["plan"] = serde_json::json!(plan);
    }
    if !turn.attachments.is_empty() {
        params["attachments"] = serde_json::json!(turn.attachments);
    }
    in_name_of(
        CommandContext::user(command_id, "turn.start", params),
        notice,
    )
}

/// `command` as the notice's executor sends it, the notice joined to its
/// fingerprint; unchanged for the person's.
fn in_name_of(mut command: CommandContext, notice: Option<&Notice>) -> CommandContext {
    let Some(notice) = notice else {
        return command;
    };
    command.request_fingerprint = CommandContext::fingerprint(
        &command.command_kind,
        &serde_json::json!({ "request": command.request_fingerprint, "notice": notice }),
    );
    let actor = notice.actor();
    command.principal_kind = actor.kind;
    command.principal_id = actor.id;
    command
}

impl Turns {
    /// Return the current activity for a running turn on this thread.
    pub async fn live_activity(&self, thread: &ThreadId) -> Option<LiveActivity> {
        self.handles.activity_for(thread).await
    }
    // One argument for each service it calls: the constructor is its dependency list.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        storage: Arc<Storage>,
        operations: core_operations::Operations,
        runtime: Arc<Runtime>,
        sessions: Arc<Harness>,
        handles: Arc<LiveHandles>,
        bus: Bus,
        code: Codebase,
        instructions: Instructions,
        standards: Standards,
        projects: Projects,
        plans: core_plans::Plans,
        design: core_design::Design,
        code_record: code_record::CodeRecord,
        ui: tokio::sync::broadcast::Sender<core_plans::UiSignal>,
        workspaces: Workspaces,
    ) -> Self {
        Self {
            store: store::TurnsStore::with_storage(storage.clone()),
            storage,
            operations,
            runtime,
            sessions,
            handles,
            bus,
            code,
            instructions,
            standards,
            projects,
            plans,
            design,
            code_record,
            ui,
            workspaces,
        }
    }

    /// Starts a Planner turn: "turn.start", params
    /// { "thread_id", "prompt", "model", "mode", "effort" }, and "focus" when
    /// one is given. Order: a replay first, answered before anything
    /// else; then every check, before any write; then the one transaction;
    /// then the run.
    pub async fn send(
        &self,
        thread_id: ThreadId,
        turn: SendTurn,
    ) -> Result<OperationId, TurnsError> {
        self.send_with(thread_id, turn, None, BegunBy::Person).await
    }

    /// An automatic delivery uses the selected model's current effort. `begun_by` is who
    /// it acts for, which the caller alone knows.
    pub async fn send_with_default_effort(
        &self,
        thread_id: ThreadId,
        turn: SendTurn,
        begun_by: BegunBy,
    ) -> Result<OperationId, TurnsError> {
        // Boxed here and in `send_with`: a turn's future is large, and callers hold it in theirs.
        Box::pin(self.send_inner(thread_id, turn, None, true, begun_by)).await
    }

    /// Who the work asked for inside turn `asked_by` acts for: whom that turn does. With no
    /// turn behind it, an external agent's or Shadows' own.
    pub async fn begun_by(&self, asked_by: Option<&OperationId>) -> Result<BegunBy, StorageError> {
        let Some(op) = asked_by else {
            return Ok(BegunBy::Shadows);
        };
        let mut conn = self.storage.reader().acquire().await?;
        Harness::begun_by_in(&mut conn, op).await
    }

    /// `send`, and when `dequeue` names a waiting message, the turn that takes
    /// it from the queue in its own transaction.
    pub async fn send_with(
        &self,
        thread_id: ThreadId,
        turn: SendTurn,
        dequeue: Option<Dequeued>,
        begun_by: BegunBy,
    ) -> Result<OperationId, TurnsError> {
        Box::pin(self.send_inner(thread_id, turn, dequeue, false, begun_by)).await
    }

    async fn send_inner(
        &self,
        thread_id: ThreadId,
        turn: SendTurn,
        dequeue: Option<Dequeued>,
        default_effort: bool,
        begun_by: BegunBy,
    ) -> Result<OperationId, TurnsError> {
        self.reject_design_focus(&thread_id, &turn).await?;
        let notice = dequeue.as_ref().and_then(|(_, _, notice)| notice.as_ref());
        let mut command = start_command(turn.command_id.clone(), &thread_id, &turn, notice);
        if default_effort {
            command.request_fingerprint = CommandContext::fingerprint(
                "turn.start",
                &serde_json::json!({
                    "request": command.request_fingerprint,
                    "default_effort": true,
                }),
            );
        }
        let SendTurn {
            command_id: _,
            prompt,
            attachments,
            model,
            mode,
            effort,
            focus,
            plan,
            client_tab,
        } = turn;
        if let Some(replay) = self.store.replayed_turn(&command, &thread_id).await? {
            return Ok(replay.operation_id);
        }
        if self.handles.is_closed().await {
            return Err(TurnsError::RuntimeStopping);
        }
        let images = self.images(&thread_id, &attachments).await?;
        let mut settings = TurnSettings {
            model,
            mode,
            effort,
        };
        let context = core_threads::Threads::turn_context_in(
            &mut *self
                .storage
                .reader()
                .begin()
                .await
                .map_err(core_db::StorageError::from)?,
            &thread_id,
        )
        .await?;
        let continue_plan = match &plan {
            Some(plan_id) => Some(
                self.plans
                    .list(&context.project_id, true)
                    .await?
                    .into_iter()
                    .find(|plan| &plan.plan_id == plan_id)
                    .map(|plan| Prompt::continue_plan_block(&plan))
                    .ok_or_else(|| {
                        crate::TurnsError::InvalidCommand(
                            "the plan is not in this conversation's project".into(),
                        )
                    })?,
            ),
            None => None,
        };
        self.sessions.check_idle(&thread_id, &context).await?;
        // The checks passed: a turn starts in this project, which it keeps active
        // until it settles. Only a Planner is asked why a file changed, so only its turn
        // needs to know what the files held; one that works in a folder of its own changes
        // none of the project's.
        let hold = if context.kind == core_threads::ThreadKind::Planning
            && context.harness != shadows_agent::policy::AYLUL
            && !context.apart
        {
            self.code.hold_comparing(&context.project_id).await
        } else {
            self.code.hold(&context.project_id).await
        };
        let opened = self
            .sessions
            .open_for_images(&thread_id, !attachments.is_empty())
            .await?;
        self.sessions
            .require_images(&opened, !attachments.is_empty())?;
        let (opened, offered, previous) = self
            .sessions
            .offer_for_model(&thread_id, &opened, &settings.model)
            .await?;
        if default_effort {
            settings.effort = offered.current.effort.clone();
        }
        self.sessions
            .require_images(&opened, !attachments.is_empty())?;
        // The turn holds the session from here: a second start, or a model or
        // effort change, cannot change or prompt it until this turn gives it back.
        let events =
            (self.sessions.lease_events(&thread_id, &opened).await).map_err(|e| match e {
                LeaseError::Busy => TurnsError::ThreadBusy,
                LeaseError::Closed => TurnsError::HarnessStartFailed(e.to_string()),
            })?;
        // A concurrent pick may finish between model settlement and this lease.
        if self.sessions.offered(&thread_id).await != Some(offered.clone()) {
            self.sessions
                .give_back_events(&thread_id, &opened, events)
                .await;
            return Err(TurnsError::ThreadBusy);
        }
        let personal = notice.is_none_or(|notice| notice.person) && !default_effort;
        let planning = if context.design_origin.is_some() {
            self.designer_context(&thread_id, &opened.session_id)
                .await
                .map_err(|error| error.to_string())
        } else {
            self.planner_delivery_context(
                &thread_id,
                &context.project_id,
                dequeue.as_ref().map(|d| &d.0),
                personal,
            )
            .await
            .map_err(|error| error.to_string())
        };
        let review = if personal
            && context.design_origin.is_none()
            && context.folder.is_some()
            && audit::requested(&prompt)
        {
            Some(audit::brief(&self.code, &context.project_id).await)
        } else {
            None
        };
        let own = self.begin_own_work(&thread_id, &context).await;
        let turn = Turn {
            command: &command,
            attachments: &attachments,
            prompt: &prompt,
            settings: &settings,
            focus: focus.as_ref(),
            dequeue: dequeue.as_ref().map(|(id, also, _)| Dequeue {
                id,
                also: also.as_ref(),
            }),
            begun_by,
        };
        let started = match self
            .record(&thread_id, &opened, &context, turn, &offered)
            .await
        {
            Ok(started) if !started.replayed => started,
            other => {
                (self.sessions)
                    .give_back_events(&thread_id, &opened, events)
                    .await;
                if let Some(previous) = previous {
                    self.sessions
                        .set_model_back(&thread_id, &opened, &offered, &previous)
                        .await;
                }
                return other.map(|replay| replay.operation_id);
            }
        };
        Ok(PlannerTurn::start(
            self.runtime.clone(),
            self.storage.clone(),
            self.handles.clone(),
            self.sessions.clone(),
            opened,
            PlannerTurnRequest {
                planning,
                root: context.folder.clone(),
                thread_id,
                harness: context.harness,
                operation_id: started.operation_id,
                images,
                prompt,
                settings,
                focus: match (
                    focus
                        .zip(started.focus_task)
                        .map(|(focus, (number, title))| {
                            Prompt::focus_block(&focus, number, &title)
                        }),
                    review,
                ) {
                    (Some(task), Some(brief)) => Some(format!("{task}\n{brief}")),
                    (task, brief) => task.or(brief),
                },
                continue_plan,
                client_tab,
                events,
                on_completed: Some(self.on_completed()),
                hold: Some(hold),
                own,
            },
            self.bus.clone(),
        )
        .await?)
    }

    /// Stops a turn as the local user, then answers the
    /// operation as it now stands. A tree that could not be terminated is
    /// `TerminationFailed`, and the operation is not `Cancelled`.
    pub async fn stop(&self, op: &OperationId) -> Result<Operation, TurnsError> {
        let outcome = PlannerTurn::stop(
            self.storage.clone(),
            self.handles.clone(),
            self.sessions.clone(),
            op,
            Actor::user("local"),
        )
        .await?;
        if outcome == StopOutcome::TerminationFailed {
            return Err(TurnsError::TerminationFailed);
        }
        Ok(self.store.get_operation(op).await?)
    }

    /// Stops every running turn and closes every adapter before recording shutdown.
    /// Answers the stop kind recorded.
    pub async fn shut_down(
        &self,
        bound: Duration,
        second_signal: impl Future<Output = ()>,
    ) -> Result<StopKind, StorageError> {
        PlannerTurn::shut_down(
            self.runtime.clone(),
            self.storage.clone(),
            self.operations.clone(),
            self.handles.clone(),
            self.sessions.clone(),
            bound,
            second_signal,
        )
        .await
    }
}

impl Turns {
    pub async fn operations(&self, thread: &ThreadId) -> Result<Vec<Operation>, TurnsError> {
        Ok(self.store.list_operations_for_thread(thread).await?)
    }
}

impl Turns {
    pub async fn stop_running(&self, thread: &ThreadId) -> Result<StopOutcome, StorageError> {
        // A turn commits Pending before it registers a live handle. Removal
        // must also stop that gap, and wait for the durable terminal write
        // when a live watcher is still finishing after Stop answers.
        let mut conn = self.storage.reader().acquire().await?;
        let Some(op) =
            core_operations::Operations::pending_or_running_in(&mut conn, thread).await?
        else {
            return Ok(StopOutcome::NotLive);
        };
        drop(conn);
        let mut committed = self.storage.watch_committed();
        let outcome = PlannerTurn::stop(
            self.storage.clone(),
            self.handles.clone(),
            self.sessions.clone(),
            &op,
            Actor::user("local"),
        )
        .await?;
        if outcome == StopOutcome::TerminationFailed {
            return Ok(outcome);
        }
        while self.store.get_operation(&op).await?.finished_at.is_none() {
            committed.changed().await.map_err(|_| {
                StorageError::Unavailable("storage closed while stopping a turn".into())
            })?;
        }
        Ok(outcome)
    }
    pub fn subscribe_live(
        &self,
    ) -> tokio::sync::broadcast::Receiver<(
        ThreadId,
        OperationId,
        shadows_agent::events::HarnessEvent,
    )> {
        self.bus.subscribe()
    }
}

impl Turns {
    pub(crate) async fn images(
        &self,
        thread: &ThreadId,
        ids: &[core_threads::AttachmentId],
    ) -> Result<Vec<shadows_agent::acp::ImageBlock>, TurnsError> {
        Self::images_in_storage(&self.storage, thread, ids).await
    }

    pub(crate) async fn images_in_storage(
        storage: &Arc<Storage>,
        thread: &ThreadId,
        ids: &[core_threads::AttachmentId],
    ) -> Result<Vec<shadows_agent::acp::ImageBlock>, TurnsError> {
        store::TurnsStore::with_storage(storage.clone())
            .images(thread, ids)
            .await
    }
}

use core_grants::Grant;

#[cfg(feature = "test-support")]
pub use entries::{Collector as TestCollector, Durable as TestDurable};
#[cfg(feature = "test-support")]
pub use planning::Planning as TestPlanning;
#[cfg(feature = "test-support")]
pub use prompt::{Prompt as TestPrompt, PromptParts as TestPromptParts};

use core_harness::AylulUsageSnapshot;
