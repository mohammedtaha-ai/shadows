//! One job: register a Planner prompt before committing Running.
//!
//! The turn command committed the operation `Pending` with the user's entry. This
//! file sets the session to the turn's settings, registers the prompt, and
//! commits `Running`; `turn.rs` takes it from there.
use super::{
    handles::{LiveHandles, LiveTurn},
    model::{FailureStage, OperationId},
    prompt::{Prompt, PromptParts},
    turn::{PlannerTurn, TurnWatch, Work},
};
use core_db::{Actor, StorageError};
use core_harness::{Harness, OpenSession};
use core_runtime::Runtime;
use core_threads::ThreadId;
use shadows_agent::{TurnSettings, events::HarnessEvent};
use std::sync::{Arc, atomic::AtomicBool};
use tokio::sync::{broadcast, mpsc};

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the runtime is stopping and accepts no new turns")]
    RuntimeStopping,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Called once a turn's `Completed` is recorded: sends the thread's
/// next waiting message.
pub type OnCompleted = Arc<dyn Fn(ThreadId) + Send + Sync>;

/// A turn whose operation `TurnsStore::start_turn` has committed `Pending`.
pub struct PlannerTurnRequest {
    pub planning: Result<Option<core_harness::CarriedContext>, String>,
    pub thread_id: ThreadId,
    pub root: Option<std::path::PathBuf>,
    /// The thread's harness as the turn command validated it, so nothing is
    /// read between the commit and the run that could strand it `Pending`.
    pub harness: String,
    pub operation_id: OperationId,
    pub prompt: String,
    pub images: Vec<shadows_agent::acp::ImageBlock>,
    pub settings: TurnSettings,
    /// The focus block, sent after the instructions
    /// block so the person's text stays first.
    pub focus: Option<String>,
    /// The selected plan block, after any focus block.
    pub continue_plan: Option<String>,
    /// The tab that sent the turn, kept in memory only.
    pub client_tab: Option<String>,
    /// The session's events, leased before validation
    /// (`Harness::lease_events`): the turn holds the session from its
    /// checks to its ending, and gives them back.
    pub events: mpsc::UnboundedReceiver<HarnessEvent>,
    /// Sends the thread's next waiting message once this turn completes.
    pub on_completed: Option<OnCompleted>,
    /// Keeps the project active until the turn settles.
    pub hold: Option<codebase::ActiveHold>,
}

impl PlannerTurn {
    pub async fn start(
        runtime: Arc<Runtime>,
        storage: Arc<core_db::Storage>,
        handles: Arc<LiveHandles>,
        sessions: Arc<Harness>,
        opened: OpenSession,
        request: PlannerTurnRequest,
        bus: broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    ) -> Result<OperationId, StartError> {
        let PlannerTurnRequest {
            planning,
            thread_id,
            root,
            harness,
            operation_id: op_id,
            prompt,
            images,
            settings,
            focus,
            continue_plan,
            client_tab,
            events,
            on_completed,
            hold,
        } = request;
        let span = Self::span(&op_id, &thread_id);
        // what changed since the session last heard, read while this
        // turn is still `Pending` and so not yet its thread's latest.
        let facts = match super::Turns::stage_line(&storage, &thread_id).await {
            Ok(stage) => {
                let invocation = if harness == shadows_agent::policy::AYLUL {
                    None
                } else {
                    Some(super::Turns::invocation_context(&storage, &thread_id, &op_id).await)
                };
                sessions.context_facts(&thread_id, invocation, stage).await
            }
            Err(error) => Err(error.into()),
        };
        let call = super::Turns::call_talk(&storage, &thread_id, &op_id).await;
        let prepared: Result<Prompt, String> = async {
            let facts = facts.map_err(|error| error.to_string())?;
            let planning = planning?;
            let call = call.map_err(|error| error.to_string())?;
            let heard = sessions
                .heard_context_digest(&opened.session_id)
                .await
                .map_err(|error| error.to_string())?;
            let planning = planning.filter(|context| heard.as_ref() != Some(&context.digest));
            sessions
                .prepare_turn(&thread_id, &opened, &settings)
                .await?;
            let prompt = Prompt::compose(PromptParts {
                text: prompt,
                images,
                changes: facts.changes,
                stage: facts.stage,
                call,
                focus,
                continue_plan,
                planning: planning.as_ref().map(|context| context.text.clone()),
            });
            if !prompt.withholds
                && let Some(context) = planning
                && let Err(error) = sessions
                    .prepare_context(&op_id, &thread_id, &opened.session_id, &context)
                    .await
            {
                tracing::error!(parent: &span, %error, "planner.context_record_failed");
            }
            Ok(prompt)
        }
        .await;
        let Prompt { blocks, withholds } = match prepared {
            Ok(prompt) => prompt,
            Err(reason) => {
                tracing::info!(parent: &span, %reason, "planner.prepare_refused");
                sessions.give_back_events(&thread_id, &opened, events).await;
                (super::store::TurnsStore {
                    storage: storage.clone(),
                })
                .mark_operation_failed(&op_id, FailureStage::Prepare, &reason)
                .await?;
                return Ok(op_id);
            }
        };
        Launch {
            runtime,
            storage,
            handles,
            sessions,
            opened,
            bus,
            span,
            thread_id,
            root,
            harness,
            operation_id: op_id,
            work: Work::Prompt(blocks),
            withholds: Some(withholds),
            client_tab,
            events,
            on_completed,
            hold,
        }
        .run()
        .await
    }

    pub(super) fn span(operation: &OperationId, thread: &ThreadId) -> tracing::Span {
        tracing::info_span!(
            parent: None,
            "planner.turn",
            operation_id = %operation,
            thread_id = %thread
        )
    }
}

/// A `Pending` turn with its session's events, ready to run.
pub(super) struct Launch {
    pub runtime: Arc<Runtime>,
    pub storage: Arc<core_db::Storage>,
    pub handles: Arc<LiveHandles>,
    pub sessions: Arc<Harness>,
    pub opened: OpenSession,
    pub bus: broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    pub span: tracing::Span,
    pub thread_id: ThreadId,
    pub root: Option<std::path::PathBuf>,
    pub harness: String,
    pub operation_id: OperationId,
    pub work: Work,
    /// Whether the prompt left the session's changes waiting; `None` when nothing is sent.
    pub withholds: Option<bool>,
    pub client_tab: Option<String>,
    pub events: mpsc::UnboundedReceiver<HarnessEvent>,
    pub on_completed: Option<OnCompleted>,
    pub hold: Option<codebase::ActiveHold>,
}

impl Launch {
    /// Registers the turn, commits `Running` and hands it to its watcher.
    pub(super) async fn run(self) -> Result<OperationId, StartError> {
        let Launch {
            runtime,
            storage,
            handles,
            sessions,
            opened,
            bus,
            span,
            thread_id,
            root,
            harness,
            operation_id: op_id,
            work,
            withholds,
            client_tab,
            events,
            on_completed,
            hold,
        } = self;
        let activity = Arc::new(std::sync::Mutex::new((Vec::new(), None)));
        let turn_end_seen = Arc::new(AtomicBool::new(false));
        let cancel_requested = Arc::new(AtomicBool::new(false));
        let (steer, steers) = mpsc::unbounded_channel();
        let noted = super::handles::Noted::default();
        if let Err(_turn) = handles
            .register(
                op_id.clone(),
                LiveTurn {
                    thread_id: thread_id.clone(),
                    session: opened.clone(),
                    client_tab,
                    turn_end_seen: turn_end_seen.clone(),
                    cancel_requested: cancel_requested.clone(),
                    steer,
                    span: span.clone(),
                    activity: activity.clone(),
                    noted: noted.clone(),
                },
            )
            .await
        {
            sessions.give_back_events(&thread_id, &opened, events).await;
            (super::store::TurnsStore {
                storage: storage.clone(),
            })
            .request_cancellation(&op_id, Actor::system())
            .await?;
            (super::store::TurnsStore {
                storage: storage.clone(),
            })
            .mark_operation_cancelled(&op_id)
            .await?;
            return Err(StartError::RuntimeStopping);
        }
        // A Stop that came while the turn was `Pending` recorded its request
        // and found nothing registered to cancel. Read after registering, so
        // either that Stop saw the registration or this read sees its request.
        let asked = (super::store::TurnsStore {
            storage: storage.clone(),
        })
        .get_operation(&op_id)
        .await
        .map(|op| op.cancel_requested_at.is_some());
        if !matches!(asked, Ok(false)) {
            let mine = handles.claim(&op_id).await.is_some();
            sessions.give_back_events(&thread_id, &opened, events).await;
            if !mine {
                // A Stop claimed it and records its ending.
                return Ok(op_id);
            }
            return match asked {
                Ok(_) => {
                    tracing::info!(parent: &span, "planner.stopped_before_prompt");
                    (super::store::TurnsStore {
                        storage: storage.clone(),
                    })
                    .mark_operation_cancelled(&op_id)
                    .await?;
                    Ok(op_id)
                }
                Err(e) => {
                    (super::store::TurnsStore {
                        storage: storage.clone(),
                    })
                    .mark_operation_failed(&op_id, FailureStage::Prepare, &e.to_string())
                    .await?;
                    Err(e.into())
                }
            };
        }
        if let Err(e) = (super::store::TurnsStore {
            storage: storage.clone(),
        })
        .mark_operation_started(&op_id, runtime.instance_id())
        .await
        {
            handles.claim(&op_id).await;
            sessions.give_back_events(&thread_id, &opened, events).await;
            (super::store::TurnsStore {
                storage: storage.clone(),
            })
            .mark_operation_failed(&op_id, FailureStage::Prepare, &e.to_string())
            .await?;
            return Err(e.into());
        }
        // Only a started turn counts as heard, so the harness learns here
        // whether this one carried its changes or a command left them waiting.
        if let Some(withholds) = withholds {
            sessions.withhold(&thread_id, withholds);
        }
        PlannerTurn::watch_turn(
            TurnWatch {
                activity,
                root,
                op_id: op_id.clone(),
                storage,
                handles,
                sessions,
                opened,
                thread_id,
                harness,
                work,
                turn_end_seen,
                cancel_requested,
                on_completed,
                hold,
                noted,
                span,
            },
            events,
            steers,
            bus,
        );
        Ok(op_id)
    }
}
