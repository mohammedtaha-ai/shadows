//! One job: the durable-replay-then-live stream, framed as SSE.
//!
//! `Events` (`shadows-core`) owns what is delivered and in what order; this
//! file owns the framing: each `Delivery` becomes today's frame, with its
//! event name and JSON body, over a bounded channel, and the `sse.*` lines.

use std::convert::Infallible;

use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, Sse};
use tokio::sync::mpsc::Sender;
use tokio_stream::wrappers::ReceiverStream;
use tracing::Instrument;

use super::failure::ErrorBody;
use super::{AppState, Failure};
use shadows_core::{Delivery, ProjectId, StoredEvent, Subscription, ThreadId};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct ProjectSubscribeQuery {
    /// Resume after the last durable sequence delivered; 0 replays all project plan/design events.
    #[serde(default)]
    pub after: i64,
}

/// A project's plan/design notifications, replayed then live on the same
/// journal tail as `/api/subscribe`. `durable` carries `{seq, kind,
/// operation_id, thread_id, payload: {plan_id, workflow_id}}`, no plan content.
/// Archive notifications name the plan's latest version to refetch.
/// ProjectDesignChanged carries project_id, revision, changed_parts,
/// changed_outcomes and vision_changed, never the vision content.
/// PermissionsChanged names a request_id and waiting/answered/refused state on
/// the AYLUL project; clients refetch GET /api/aylul/permissions for current options.
/// PersonQuestionChanged names a question_id and its asked/answered state, never its text.
/// OperationCreated says a turn began, and the kinds that end one say how it ended.
/// MessageAdded carries a group_id and group-local seq in its payload.
/// Use the outer durable seq to resume the project stream.
#[utoipa::path(
    get, path = "/api/projects/{id}/events", tag = "stream",
    params(("id" = ProjectId, Path, description = "The project"), ProjectSubscribeQuery),
    responses(
        (status = 200, content_type = "text/event-stream", body = String),
        (status = 404, description = "Unknown or removed project", body = ErrorBody),
    )
)]
pub(super) async fn subscribe_project(
    State(state): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(q): Query<ProjectSubscribeQuery>,
) -> Result<Sse<ReceiverStream<Result<Event, Infallible>>>, Failure> {
    let sub = state
        .core
        .events()
        .subscribe_project(project.clone(), q.after)
        .await?;
    let (tx, rx) = tokio::sync::mpsc::channel(1024);
    let span = tracing::debug_span!("sse", project_id = %project);
    tracing::debug!(parent: &span, after = q.after, "sse.subscribe");
    tokio::spawn(
        async move {
            let why = stream(state, sub, tx).await;
            tracing::debug!(why, "sse.closed");
        }
        .instrument(span),
    );
    Ok(Sse::new(ReceiverStream::new(rx)))
}

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct SubscribeQuery {
    /// The thread to watch.
    pub thread_id: ThreadId,
    /// The last durable sequence this client has already applied; 0 replays
    /// the thread from its start.
    #[serde(default)]
    pub after: i64,
}

/// Durable replay, then a no-gap handoff to live, then
/// de-duplication by durable sequence.
///
/// Two live sources, both taken BEFORE a single journal row is read:
///
/// - the storage's committed-sequence signal (raised after each
///   commit that appended to the journal). A commit that lands while the
///   replay is being read shows up as a pending change, so it cannot fall into
///   the gap between the replay's last read and the live phase.
/// - the transient bus, for what is never stored: deltas and turn ends;
///   and beside it the session's options and `plan_show`'s signals.
///
/// Durable events reach the client only by reading the journal after
/// `last_seq` — in the replay, and again on every signal change in the live
/// phase — so each one is sent once, in sequence order, and de-duplication by
/// `seq` is structural rather than left to the client. The bus's `Entry` items
/// are therefore not forwarded: the same entry arrives as its durable
/// `ThreadEntryAppended` event. Bus items for another thread are dropped.
#[utoipa::path(
    get,
    path = "/api/subscribe",
    tag = "stream",
    params(SubscribeQuery),
    responses((
        status = 200,
        content_type = "text/event-stream",
        body = String,
        description = STREAM_DESCRIPTION,
    ))
)]
pub(super) async fn subscribe(
    State(state): State<AppState>,
    Query(q): Query<SubscribeQuery>,
) -> Sse<ReceiverStream<Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(1024);
    // Every live source is taken here, before the replay is read; see above.
    let sub = state.core.events().subscribe(q.thread_id.clone(), q.after);
    let span = tracing::debug_span!("sse", thread_id = %q.thread_id);
    tracing::debug!(parent: &span, after = q.after, "sse.subscribe");

    tokio::spawn(
        async move {
            let why = stream(state, sub, tx).await;
            tracing::debug!(why, "sse.closed");
        }
        .instrument(span),
    );

    Sse::new(ReceiverStream::new(rx))
}

/// Sends one subscriber's deliveries as frames until the subscription ends,
/// the client leaves, or the daemon stops (see `AppState::shutdown`); the
/// client resubscribes with its last seq like after any other disconnect.
/// Returns why the stream ended, for the `sse.closed` line.
async fn stream(
    state: AppState,
    mut sub: Subscription,
    tx: Sender<Result<Event, Infallible>>,
) -> &'static str {
    let mut shutdown = state.shutdown.clone();
    loop {
        let delivery = tokio::select! {
            biased;
            _ = shutdown.wait_for(|stopping| *stopping) => return "shutdown",
            d = sub.next() => d,
        };
        let Ok(delivery) = delivery else {
            return delivery.unwrap_err();
        };
        let wire = frame(delivery);
        let fatal = wire.event == "fatal";
        if tx.send(Ok(wire.legacy())).await.is_err() {
            return CLIENT_GONE;
        }
        if fatal {
            return "fatal";
        }
    }
}

#[derive(Default)]
pub(super) struct WireFrame {
    pub event: &'static str,
    pub data: String,
}
impl WireFrame {
    pub fn event(mut self, event: &'static str) -> Self {
        self.event = event;
        self
    }
    pub fn data(mut self, data: impl Into<String>) -> Self {
        self.data = data.into();
        self
    }
    pub fn legacy(self) -> Event {
        Event::default().event(self.event).data(self.data)
    }
}

const CLIENT_GONE: &str = "client gone";

/// OpenAPI cannot type the frames of an event stream, so the document
/// describes them here, next to the code that sends them.
const STREAM_DESCRIPTION: &str = "Server-sent events for one thread: \
the durable journal after `after`, then `caught-up`, then live. Each frame's \
`event:` names its kind and its `data:` is JSON unless stated.\n\n\
- `durable` — `{seq, kind, operation_id, thread_id, payload}`: one journal event. \
`operation_id` and `thread_id` are the ids it names, `null` where it names none; \
`payload` is the event's JSON object. Sent once each, in `seq` order, in the \
replay and live alike; remember the highest `seq` and resubscribe with it as `after`.\n\
- `caught-up` — `{seq}`: the last replayed `seq`. The replay is over.\n\
- `delta` — `{op, text}`: streamed text of a running turn. After `caught-up`, what the \
turn said since its last entry is sent as one, and what follows goes on from it. Transient.\n\
- `subagent` — `{op, card}`: a running turn's subagent card, whole, after each \
change: `{id, title, agent_type, model, status, prompt, steps, report, \
duration_ms, tokens, tool_count}`. Its entry, kind `Subagent` with this `card`, is written when \
it ends. Transient.\n\
- `tool` — `{op, id, tool, kind, title, target, lines, status, started_at}`: a running \
turn's tool call, whole, after each change; `status` is `pending`, `in_progress`, \
`completed` or `failed`. Its entry, kind `ToolCall` with the card, is written when it \
ends. After `caught-up`, each call still open is sent again. Transient.\n\
- `todos` — `{op, entries}`: a running turn's task list, whole, after each update, each \
entry `{content, status}`. After `caught-up` the turn's list is sent again. Transient.\n\
- `tasks` — `{op, tasks}`: the open session's background tasks, in start order. \
`op` is the active turn or null. Sent after `caught-up` when nonempty and on changes. \
Each task carries `{id, name, description, task_type, state, started_at, ended_at, \
summary, can_stop}`. Times are Unix milliseconds. Transient.\n\
- `turn-end` — `{op, subtype, stop_reason}`: the harness finished a turn. Transient.\n\
- `usage` — `{thread_id, context_used, context_window, limits}`: the session's \
context use and the account's limits as the harness last reported them; each is \
`null` when not reported. Transient.\n\
- `options` — `{thread_id, choices}`: the session's `SessionChoices` changed. Transient.\n\
- `commands` — `{thread_id, commands}`: the harness's `/` list, each \
`{name, description, hint}`; sent after `caught-up` when there is one, and on every \
change. Transient.\n\
- `plan-show` — `{thread_id, target_tab, workflow_id, version, task_number, place}`: \
the Planner showed a plan. Its card arrives first, as the `durable` \
`PlanShown` event. Only the tab whose id is `target_tab` opens the panel or the \
page for `side` or `page`. Transient: never replayed.\n\
- `lagged` — empty: this client fell behind and transient frames were dropped; \
durable ones were not.\n\
- `fatal` — data is a message as plain text: the journal could not be read and \
the stream ends.\n\n\
The stream also ends when the daemon stops. Reconnect with the last `seq`.\n\n\
A `durable` frame of kind `OperationCompleted` carries `payload.invocation`: the \
turn's `InvocationView`.";

/// The `durable` frame of one journal event. Every payload was written by
/// `serde_json` in the transaction that recorded its state change; one that no
/// longer parses is a damaged journal, and `Err` is the `fatal` frame that ends
/// the stream like a failed read.
fn durable_frame(ev: &StoredEvent) -> Result<WireFrame, WireFrame> {
    let payload: serde_json::Value = match serde_json::from_str(&ev.payload_json) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(seq = ev.seq, error = %e, "sse.payload_invalid");
            return Err(WireFrame::default()
                .event("fatal")
                .data(format!("event {} has an invalid payload", ev.seq)));
        }
    };
    let frame = serde_json::json!({
        "seq": ev.seq,
        "kind": ev.kind,
        "operation_id": ev.operation_id,
        "thread_id": ev.thread_id,
        "payload": payload,
    });
    Ok(WireFrame::default()
        .event("durable")
        .data(frame.to_string()))
}

/// The frame of one delivery, the same on the per-key stream and inside a multiplexed
/// envelope: `durable` (or `fatal` for a damaged payload), `caught-up`, `fatal`, and the
/// transient `delta`, `subagent`, `tool`, `todos`, `turn-end`, `usage`, `options`,
/// `commands`, `plan-show` or `lagged`.
pub(super) fn frame(delivery: Delivery) -> WireFrame {
    match delivery {
        Delivery::Delta { op, text } => WireFrame::default()
            .event("delta")
            .data(serde_json::json!({ "op": op, "text": text }).to_string()),
        Delivery::Subagent { op, card } => WireFrame::default()
            .event("subagent")
            .data(serde_json::json!({ "op": op, "card": card }).to_string()),
        Delivery::Tool { op, call } => {
            let mut body = serde_json::json!(call);
            body["op"] = serde_json::json!(op);
            WireFrame::default().event("tool").data(body.to_string())
        }
        Delivery::Todos { op, entries } => WireFrame::default()
            .event("todos")
            .data(serde_json::json!({ "op": op, "entries": entries }).to_string()),
        Delivery::TurnEnd {
            op,
            subtype,
            stop_reason,
        } => WireFrame::default().event("turn-end").data(
            serde_json::json!({ "op": op, "subtype": subtype, "stop_reason": stop_reason })
                .to_string(),
        ),
        // A usage report as it arrives, with the harness's latest limits,
        // which the watcher recorded before publishing it. A `size`
        // of 0 is no window.
        Delivery::Usage {
            thread,
            used,
            size,
            limits,
        } => WireFrame::default().event("usage").data(
            serde_json::json!({
                "thread_id": thread,
                "context_used": used,
                "context_window": (size > 0).then_some(size),
                "limits": limits,
            })
            .to_string(),
        ),
        // The thread's new offer as a client sees it.
        Delivery::Options { thread, choices } => WireFrame::default()
            .event("options")
            .data(serde_json::json!({ "thread_id": thread, "choices": choices }).to_string()),
        // The open session's background tasks, whole.
        Delivery::Tasks { op, tasks } => WireFrame::default()
            .event("tasks")
            .data(serde_json::json!({ "op": op, "tasks": tasks }).to_string()),
        // The harness's `/` list.
        Delivery::Commands { thread, commands } => WireFrame::default()
            .event("commands")
            .data(serde_json::json!({ "thread_id": thread, "commands": commands }).to_string()),
        Delivery::PlanShow(signal) => WireFrame::default()
            .event("plan-show")
            .data(serde_json::json!(signal).to_string()),
        Delivery::Lagged => WireFrame::default().event("lagged").data(""),
        Delivery::Durable(ev) => durable_frame(&ev).unwrap_or_else(|fatal| fatal),
        Delivery::CaughtUp { seq } => WireFrame::default()
            .event("caught-up")
            .data(serde_json::json!({"seq":seq}).to_string()),
        Delivery::Fatal(message) => WireFrame::default().event("fatal").data(message),
    }
}
