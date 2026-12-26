//! The scripted answers to a prompt.
//!
//! Prompts: ordinary (two chunks), `two-messages` (tool updates),
//! `report` (session state), `/context` (delayed first report), `hang` (cancel; also as one
//! line of a longer prompt),
//! `half-answer` (a call, then an answer that never ends),
//! `long-answer` (four messages of thirty chunks each, over some half second),
//! `steerable` (waits for a `_session/steering`, then answers with its text),
//! `ignore-cancel` (never), `exit` (code 3), `ask-permission` (reject),
//! `ask-for-session` (twice, with an answer that holds for the session),
//! `usage` (two context updates), `refuse` (max_tokens), `title <text>` (names
//! the session `<text>` in a `session_info_update` after answering), and
//! `mcp <tool> <json>` (calls the session's MCP server), and `perf-burst-100`
//! / `perf-spaced-100` (100 completed tool calls, back to back or 100 ms
//! apart, for the performance measurement). `edits <path>` writes a file of the
//! project with an edit call that names it, `runs <path>` with a command that
//! does not; either then stays while the project holds a file `stay`. `report` also
//! shows what the session opened with, the client capabilities' `_meta` that
//! `initialize` carried, and the prompt's blocks. Models:
//! `fake-large` (efforts, `auto`), `fake-small` (efforts, no `auto`),
//! `fake-tiny` (no effort), `fake-locked` (refused, as an account without
//! credits is). A session starts at `fake-large`, `high`, `auto`: as the real
//! adapter does, at the person's own defaults rather than Shadows'.

use std::time::Duration;

use agent_client_protocol::v1::schema::{
    ContentBlock, ContentChunk, PermissionOption, PermissionOptionKind, RequestPermissionRequest,
    SessionInfoUpdate, SessionNotification, SessionUpdate, StopReason, TextContent, ToolCall,
    ToolCallUpdate, UsageUpdate,
};
use agent_client_protocol::{Client, v1::ConnectionTo};
use serde_json::{Value, json};

use crate::mcp::call_mcp;
use crate::session::Session;

pub(crate) fn update(
    cx: &ConnectionTo<Client>,
    id: &str,
    item: SessionUpdate,
) -> agent_client_protocol::Result<()> {
    cx.send_notification(SessionNotification::new(id.to_owned(), item))
}

fn chunk(
    cx: &ConnectionTo<Client>,
    id: &str,
    mid: &str,
    text: &str,
) -> agent_client_protocol::Result<()> {
    update(
        cx,
        id,
        SessionUpdate::AgentMessageChunk(
            ContentChunk::new(ContentBlock::Text(TextContent::new(text))).message_id(mid),
        ),
    )
}

/// The adapter's compaction frames for `compact-1`: the opening, then the
/// terminal update, which carries `rawOutput` only when `known`.
fn compaction(
    cx: &ConnectionTo<Client>,
    id: &str,
    trigger: &str,
    status: &str,
    known: bool,
) -> agent_client_protocol::Result<()> {
    let meta = json!({"claudeCode": {"toolName": "compact"}});
    let call: ToolCall = serde_json::from_value(json!({
        "toolCallId": "compact-1", "title": "Compact conversation", "kind": "think",
        "status": "in_progress",
        "_meta": {"contextCompaction": {"version": 1}, "claudeCode": meta["claudeCode"]}
    }))
    .unwrap();
    update(cx, id, SessionUpdate::ToolCall(call))?;
    let mut done = json!({
        "toolCallId": "compact-1", "status": status,
        "_meta": {
            "contextCompaction": {"version": 1, "trigger": trigger},
            "claudeCode": meta["claudeCode"]
        }
    });
    if known {
        done["rawOutput"] = json!({"trigger": trigger, "preTokens": 1000});
    }
    let done: ToolCallUpdate = serde_json::from_value(done).unwrap();
    update(cx, id, SessionUpdate::ToolCallUpdate(done))
}

/// The performance measurement's live appends: 100 tool calls, each started
/// and completed, `gap` apart. Ids are unique within the process, so a
/// repeated turn on one thread appends 100 new entries rather than updating
/// the earlier cards.
async fn perf_calls(
    cx: &ConnectionTo<Client>,
    id: &str,
    gap: Duration,
) -> agent_client_protocol::Result<()> {
    static TURNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let turn = TURNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    for i in 0..100 {
        if i > 0 && !gap.is_zero() {
            tokio::time::sleep(gap).await;
        }
        let call_id = format!("perf-{}-{turn}-{i}", std::process::id());
        let call: ToolCall = serde_json::from_value(json!({
            "toolCallId": call_id, "title": format!("Read synthetic-{i}.txt"),
            "kind": "read", "status": "in_progress",
            "locations": [{"path": format!("synthetic-{i}.txt")}]
        }))
        .unwrap();
        update(cx, id, SessionUpdate::ToolCall(call))?;
        let done: ToolCallUpdate =
            serde_json::from_value(json!({"toolCallId": call_id, "status": "completed"})).unwrap();
        update(cx, id, SessionUpdate::ToolCallUpdate(done))?;
    }
    Ok(())
}

/// What one prompt is answered with.
pub(crate) struct Turn<'a> {
    pub(crate) id: &'a str,
    pub(crate) prompt: &'a str,
    pub(crate) blocks: &'a [&'a str],
    pub(crate) session: &'a Session,
    pub(crate) first_context: bool,
    pub(crate) resumes: usize,
    pub(crate) client_meta: Value,
}

/// Runs the script for `turn.prompt`; answers the stop reason and, for `title`,
/// an update to send after the response.
pub(crate) async fn answer(
    cx: &ConnectionTo<Client>,
    turn: Turn<'_>,
) -> agent_client_protocol::Result<(StopReason, Option<SessionUpdate>)> {
    let Turn {
        id,
        prompt,
        blocks,
        session: s,
        first_context,
        resumes,
        client_meta,
    } = turn;
    // Shadows puts words of its own around a question to a task's agent.
    let prompt = match prompt.lines().any(|line| line == "hang") {
        true => "hang",
        false => prompt,
    };
    match prompt {
        "async-tasks" => {
            for update in [
                json!({"sessionUpdate":"async_task_spawned", "asyncTaskId":"task-1",
                    "name":"job", "taskType":"shell", "description":"run",
                    "showInTranscript":false, "canStop":true}),
                json!({"sessionUpdate":"async_task_progress", "asyncTaskId":"task-1"}),
                json!({"sessionUpdate":"unknown_extension"}),
                json!({"sessionUpdate":"async_task_state_update", "asyncTaskId":"task-1",
                    "state":"completed", "summary":"done"}),
            ] {
                cx.send_notification(agent_client_protocol::UntypedMessage::new(
                    "session/update",
                    json!({"sessionId":id, "update":update}),
                )?)?;
            }
            chunk(cx, id, "m1", "after tasks")?;
        }
        "/compact" => {
            compaction(cx, id, "manual", "completed", true)?;
            chunk(cx, id, "m1", "compacted")?;
        }
        "compact-auto" => {
            chunk(cx, id, "m1", "before")?;
            compaction(cx, id, "automatic", "completed", true)?;
            chunk(cx, id, "m2", "after")?;
        }
        "compact-failed" => compaction(cx, id, "manual", "failed", false)?,
        "todo-list" => {
            for status in ["pending", "completed"] {
                let plan = serde_json::from_value(json!({
                    "entries": [
                        {"content":"First", "priority":"high", "status":status},
                        {"content":"Second", "priority":"low", "status":"in_progress"}
                    ]
                }))
                .unwrap();
                update(cx, id, SessionUpdate::Plan(plan))?;
            }
            chunk(cx, id, "m1", "task update")?;
        }
        "two-messages" => {
            chunk(cx, id, "m1", "first")?;
            let tool: ToolCall = serde_json::from_value(json!({
                "toolCallId": "t1",
                "title": "Terminal",
                "status": "pending",
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCall(tool))?;
            let rename: ToolCallUpdate = serde_json::from_value(json!({
                "toolCallId": "t1",
                "title": "Read notes.md",
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCallUpdate(rename))?;
            let done: ToolCallUpdate = serde_json::from_value(json!({
                "toolCallId": "t1",
                "status": "completed",
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCallUpdate(done))?;
            chunk(cx, id, "m2", "second")?;
        }
        "tool-activity" => {
            chunk(cx, id, "m1", "before")?;
            let call: ToolCall = serde_json::from_value(json!({
                "toolCallId":"edit", "title":"Edit a.rs", "kind":"edit",
                "status":"in_progress", "locations":[{"path":"a.rs"}],
                "content":[{"type":"diff","path":"a.rs","oldText":"x\n","newText":"y\n"}]
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCall(call))?;
            let done: ToolCallUpdate = serde_json::from_value(json!({
                "toolCallId":"edit", "status":"completed"
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCallUpdate(done))?;
            let placed: ToolCallUpdate = serde_json::from_value(json!({
                "toolCallId":"edit",
                "locations":[{"path":"a.rs","line":10},{"path":"a.rs","line":20}],
                "content":[
                    {"type":"diff","path":"a.rs","oldText":"x\n","newText":"x\ny\n"},
                    {"type":"diff","path":"a.rs","oldText":"q\n","newText":"r\n"}
                ]
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCallUpdate(placed))?;
            let read: ToolCall = serde_json::from_value(json!({
                "toolCallId":"read", "title":"Read a.rs", "kind":"read", "status":"completed",
                "rawInput":{"path":"a.rs","offset":10,"limit":5}
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCall(read))?;
            let failed: ToolCall = serde_json::from_value(json!({
                "toolCallId":"failed", "title":"Run false", "kind":"execute", "status":"failed",
                "content":[{"type":"content","content":{"type":"text","text":"Exit code 1"}}]
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCall(failed))?;
            chunk(cx, id, "m2", "after")?;
            let open: ToolCall = serde_json::from_value(json!({
                "toolCallId":"open", "title":"Run wait", "kind":"execute", "status":"in_progress"
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCall(open))?;
        }
        "perf-burst-100" => perf_calls(cx, id, Duration::ZERO).await?,
        "perf-spaced-100" => perf_calls(cx, id, Duration::from_millis(100)).await?,
        "check-env-one" | "check-env-two" => {
            let expected = if prompt == "check-env-one" {
                "synthetic-stored-one"
            } else {
                "synthetic-stored-two"
            };
            let matches = std::env::var("ANTHROPIC_AUTH_TOKEN").is_ok_and(|v| v == expected);
            chunk(cx, id, "m1", if matches { "true" } else { "false" })?;
        }
        "report-mcp" => {
            chunk(cx, id, "m1", &s.setup.mcp_servers.to_string())?;
        }
        "report" | "افحص المشروع" => {
            let bearer_hash = s
                .setup
                .bearer
                .as_deref()
                .map(shadows_core::testing::Token::hash_token);
            let text = json!({
                "cwd": s.cwd,
                "session": id,
                "how": s.how,
                "model": s.model,
                "effort": s.effort,
                "mode": s.mode,
                "config_dir": std::env::var("CLAUDE_CONFIG_DIR").ok(),
                "context_tokens": std::env::var("CLAUDE_CODE_MAX_CONTEXT_TOKENS").ok(),
                "compact_window": std::env::var("CLAUDE_CODE_AUTO_COMPACT_WINDOW").ok(),
                "has_token": std::env::var("ANTHROPIC_AUTH_TOKEN").is_ok_and(|v| !v.is_empty()),
                "claude": std::env::var("CLAUDE_CODE_EXECUTABLE")
                    .unwrap_or_default(),
                "mcp": s.setup.mcp,
                "bearer_hash": bearer_hash,
                "append": s.setup.append,
                "allowed": s.setup.allowed,
                "options": s.setup.options,
                "directories": s.setup.directories,
                "blocks": blocks,
                "resumes": resumes,
                "client_meta": client_meta,
            })
            .to_string();
            chunk(cx, id, "m1", &text)?;
        }
        "/context" => {
            if first_context {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            chunk(
                cx,
                id,
                "m1",
                concat!(
                    "| Category | Tokens | Percentage |\n",
                    "| Messages | 3.8k | 0.4% |\n",
                    "| System tools | 19.1k | 1.9% |\n",
                    "| Free space | 923.9k | 92.4% |",
                ),
            )?;
        }
        "activity-hold" => {
            let open: ToolCall = serde_json::from_value(json!({
                "toolCallId":"held", "title":"Run wait", "kind":"execute",
                "status":"in_progress"
            }))
            .unwrap();
            update(cx, id, SessionUpdate::ToolCall(open))?;
            let plan = serde_json::from_value(json!({
                "entries": [{"content":"Only", "priority":"high", "status":"in_progress"}]
            }))
            .unwrap();
            update(cx, id, SessionUpdate::Plan(plan))?;
            let mut cancelled = s.cancel.subscribe();
            while !*cancelled.borrow() {
                if cancelled.changed().await.is_err() {
                    break;
                }
            }
            return Ok((StopReason::Cancelled, None));
        }
        "hang" | "half-answer" => {
            if prompt == "hang" {
                chunk(cx, id, "m1", "waiting")?;
            } else {
                chunk(cx, id, "m1", "Read first.")?;
                let read: ToolCall = serde_json::from_value(json!({
                    "toolCallId":"read", "title":"Read a.rs", "kind":"read", "status":"completed"
                }))
                .unwrap();
                update(cx, id, SessionUpdate::ToolCall(read))?;
                chunk(cx, id, "m2", "Half of ")?;
                chunk(cx, id, "m2", "an answer")?;
            }
            let mut cancelled = s.cancel.subscribe();
            while !*cancelled.borrow() {
                if cancelled.changed().await.is_err() {
                    break;
                }
            }
            return Ok((StopReason::Cancelled, None));
        }
        "long-answer" => {
            for message in 1..=4 {
                for word in 1..=30 {
                    let words = format!("message {message} word {word} ");
                    chunk(cx, id, &format!("m{message}"), &words)?;
                    if word % 3 == 0 {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
            }
        }
        "steerable" => {
            chunk(cx, id, "m1", "waiting")?;
            let text = crate::steer::wait(s).await;
            // No pause: the reply may stream before Shadows has the answer,
            // as the real adapter's can.
            chunk(cx, id, "m2", &format!("steered: {text}"))?;
        }
        "wait-for-release" => {
            chunk(cx, id, "m1", "waiting")?;
            while !s.cwd.join("release").exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        "ignore-cancel" => {
            chunk(cx, id, "m1", "waiting")?;
            std::future::pending::<()>().await;
        }
        "exit" => {
            chunk(cx, id, "m1", "exiting")?;
            std::process::exit(3);
        }
        "end-with-permission" => {
            let request = RequestPermissionRequest::new(
                id.to_owned(),
                serde_json::from_value(json!({"toolCallId":"pending", "title":"Pending"})).unwrap(),
                vec![PermissionOption::new(
                    "allow_once",
                    "Allow",
                    PermissionOptionKind::AllowOnce,
                )],
            );
            let client = cx.clone();
            tokio::spawn(async move {
                let _ = client.send_request(request).block_task().await;
            });
            while !s.cwd.join("end-permission-turn").exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            chunk(cx, id, "m1", "turn ended with a pending request")?;
        }
        "ask-permission" | "two-permissions" | "ask-for-session" => {
            for index in 1..=if prompt == "ask-permission" { 1 } else { 2 } {
                let call: ToolCallUpdate = serde_json::from_value(json!({
                    "toolCallId": format!("p{index}"),
                    "title": "Run echo probe",
                }))
                .unwrap();
                let mut options = vec![
                    PermissionOption::new("allow_once", "Allow", PermissionOptionKind::AllowOnce),
                    PermissionOption::new(
                        "reject_once",
                        "Reject",
                        PermissionOptionKind::RejectOnce,
                    ),
                ];
                if prompt == "ask-for-session" {
                    options.push(PermissionOption::new(
                        "allow-with-updates",
                        "Yes, during this session",
                        PermissionOptionKind::AllowAlways,
                    ));
                }
                let req = RequestPermissionRequest::new(id.to_owned(), call, options);
                let answer = cx.send_request(req).block_task().await?;
                let chosen = match answer.outcome {
                    agent_client_protocol::v1::schema::RequestPermissionOutcome::Selected(x) => {
                        x.option_id.to_string()
                    }
                    _ => "cancelled".into(),
                };
                chunk(
                    cx,
                    id,
                    &format!("m{index}"),
                    &format!("permission: {chosen}"),
                )?;
            }
        }
        "turn-usage" | "turn-usage-second" | "turn-usage-refused" | "turn-usage-cancelled" => {
            let amount = if prompt == "turn-usage-second" {
                0.5
            } else {
                0.2
            };
            for used in [7, 999] {
                let u = serde_json::from_value(serde_json::json!({
                    "used":used,"size":200000,"cost":{"amount":amount,"currency":"USD"}
                }))
                .unwrap();
                update(cx, id, SessionUpdate::UsageUpdate(u))?;
            }
            if prompt == "turn-usage-refused" {
                return Ok((StopReason::Refusal, None));
            }
            if prompt == "turn-usage-cancelled" {
                return Ok((StopReason::Cancelled, None));
            }
            chunk(cx, id, "m1", "usage")?;
        }
        "usage" => {
            let u = UsageUpdate::new(1234, 200000).meta(
                json!({"_claude/model": "fake-large-answering"})
                    .as_object()
                    .unwrap()
                    .clone(),
            );
            update(cx, id, SessionUpdate::UsageUpdate(u))?;
            chunk(cx, id, "m1", "usage")?;
            let u = UsageUpdate::new(1234, 1000000).meta(
                json!({
                    "_claude/model": "fake-large-answering",
                    "_claude/rateLimit": {
                        "unifiedWindows": {
                            "five_hour": {
                                "utilization": 0.25,
                                "resetsAt": 1790212200,
                            },
                            "seven_day": {
                                "utilization": 0.5,
                                "resetsAt": 1790542800,
                            },
                        },
                    },
                })
                .as_object()
                .unwrap()
                .clone(),
            );
            update(cx, id, SessionUpdate::UsageUpdate(u))?;
        }
        "refuse" => {
            return Ok((StopReason::MaxTokens, None));
        }
        line if line.starts_with("edits ") || line.starts_with("runs ") => {
            let (how, path) = line.split_once(' ').unwrap_or_default();
            let file = s.cwd.join(path);
            let call = if how == "edits" {
                json!({"toolCallId":"w1", "title":format!("Edit {path}"), "kind":"edit",
                    "status":"pending", "locations":[{"path":file}]})
            } else {
                json!({"toolCallId":"w1", "title":"make it", "kind":"execute",
                    "status":"pending", "rawInput":{"command":"make it"}})
            };
            let call: ToolCall = serde_json::from_value(call).unwrap();
            update(cx, id, SessionUpdate::ToolCall(call))?;
            std::fs::write(&file, "the agent's\n").unwrap();
            let done: ToolCallUpdate =
                serde_json::from_value(json!({"toolCallId":"w1", "status":"completed"})).unwrap();
            update(cx, id, SessionUpdate::ToolCallUpdate(done))?;
            chunk(cx, id, "m1", "written")?;
            // The folder's watcher tells of a write a moment after it.
            tokio::time::sleep(Duration::from_millis(700)).await;
            while s.cwd.join("stay").exists() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        line if line.starts_with("mcp ") => {
            let text = call_mcp(&s.setup, line).await;
            chunk(cx, id, "m1", &text)?;
        }
        line if line.starts_with("Group: Fixture loop\n") => {
            chunk(cx, id, "m1", "@alpha @beta @delta @gamma")?;
        }
        line if line.starts_with("Group: Fixture attention\n") => {
            chunk(cx, id, "m1", "@mohammed please review")?;
        }
        line if line.starts_with("Group: Fixture failure\n")
            && line.lines().last() == Some("Mohammed: @alpha fail this fixture") =>
        {
            return Ok((StopReason::MaxTokens, None));
        }
        // As the real adapter does: the title is sent after the turn
        // has answered.
        line if line.starts_with("title ") => {
            chunk(cx, id, "m1", "titled")?;
            let title = line.strip_prefix("title ").unwrap_or_default();
            let info = SessionInfoUpdate::new().title(title.to_owned());
            return Ok((
                StopReason::EndTurn,
                Some(SessionUpdate::SessionInfoUpdate(info)),
            ));
        }
        _ => {
            chunk(cx, id, "m1", "hello ")?;
            chunk(cx, id, "m1", "from fake_acp")?;
        }
    }
    Ok((StopReason::EndTurn, None))
}
