//! Shared apparatus: starting a Planner turn without HTTP, the way the turn
//! route does — the operation is committed by
//! `Storage::start_turn`, then `PlannerTurn::start` runs it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use core_db::CommandContext;
use core_harness::Harness;
use core_runtime::Runtime;
use core_standards::{Standards, StandardsPin, StructureVersion};
use core_threads::ThreadId;
use core_turns::for_tests::{NewTurn, PlannerTurn, PlannerTurnRequest};
use core_turns::{LiveHandles, OperationId, StartError};
use shadows_agent::TurnSettings;
use shadows_agent::events::HarnessEvent;

/// The fake's own settings, which every turn can run with.
pub fn default_turn_settings() -> TurnSettings {
    TurnSettings {
        model: "fake-large".into(),
        mode: "acceptEdits".into(),
        effort: Some("high".into()),
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(1);

pub fn turn_command(id: &str, thread: &ThreadId, prompt: &str, s: &TurnSettings) -> CommandContext {
    let params = serde_json::json!({
        "thread_id": thread, "prompt": prompt, "model": s.model, "mode": s.mode, "effort": s.effort,
    });
    CommandContext {
        agent: None,
        principal_kind: "User".into(),
        principal_id: "local".into(),
        command_id: id.into(),
        command_kind: "turn.start".into(),
        command_schema_ver: 1,
        request_fingerprint: CommandContext::fingerprint("turn.start", &params),
    }
}

/// What a project that chose no structure is held to.
fn shipped_standards() -> &'static StandardsPin {
    static PIN: OnceLock<StandardsPin> = OnceLock::new();
    PIN.get_or_init(|| StandardsPin {
        version: Some(StructureVersion {
            id: Standards::DEFAULT.into(),
            number: Standards::base().version,
        }),
        ..StandardsPin::default()
    })
}

pub fn new_turn<'a>(
    thread: &'a ThreadId,
    runtime: &'a Runtime,
    prompt: &'a str,
    settings: &'a TurnSettings,
) -> NewTurn<'a> {
    NewTurn {
        aylul_usage: None,
        account: None,
        thread_id: thread,
        runtime: runtime.instance_id(),
        prompt,
        attachments: &[],
        role: "Planner",
        harness_kind: "claude-code",
        harness_path: "fake-adapter/dist/index.js",
        harness_version: "fake-adapter-1",
        agent_path: "fake_acp",
        agent_version: "fake-claude-1",
        settings,
        prompt_version: Some(core_harness::Harness::prompt_version()),
        instructions_version: None,
        standards: shipped_standards(),
        focus: None,
        dequeue: None,
        begun_by: core_harness::BegunBy::Person,
    }
}

/// Opens the thread's session, commits the turn, and starts it with the
/// fake's default settings. A stopped runtime answers `RuntimeStopping`.
pub async fn start_direct(
    runtime: &Arc<Runtime>,
    handles: &Arc<LiveHandles>,
    sessions: &Arc<Harness>,
    bus: &tokio::sync::broadcast::Sender<(ThreadId, OperationId, HarnessEvent)>,
    thread: &ThreadId,
    prompt: &str,
) -> Result<OperationId, crate::CoreError> {
    let opened = sessions.open(thread).await.unwrap();
    let events = sessions.lease_events(thread, &opened).await.unwrap();
    let settings = default_turn_settings();
    let id = format!("direct-{}", NEXT.fetch_add(1, Ordering::SeqCst));
    let command = turn_command(&id, thread, prompt, &settings);
    let started = match crate::Turns::start_turn_for_test(
        &runtime.storage_for_test(),
        &command,
        new_turn(thread, runtime, prompt, &settings),
    )
    .await
    {
        Ok(started) => started,
        Err(e) => {
            sessions.give_back_events(thread, &opened, events).await;
            if handles.is_closed().await {
                return Err(StartError::RuntimeStopping.into());
            }
            return Err(e.into());
        }
    };
    PlannerTurn::start(
        runtime.clone(),
        runtime.storage_for_test(),
        handles.clone(),
        sessions.clone(),
        opened,
        PlannerTurnRequest {
            planning: Ok(None),
            root: None,
            thread_id: thread.clone(),
            harness: "claude-code".into(),
            operation_id: started.operation_id,
            prompt: prompt.into(),
            images: Vec::new(),
            settings,
            focus: None,
            continue_plan: None,
            client_tab: None,
            events,
            on_completed: None,
            hold: None,
            own: None,
        },
        bus.clone(),
    )
    .await
    .map_err(Into::into)
}
