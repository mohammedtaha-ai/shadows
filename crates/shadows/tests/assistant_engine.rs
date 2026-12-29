//! Shadows' own assistant engine, as the daemon starts it: a real process of the built binary,
//! the real relay and `/mcp`, and a provider that answers from a script.
use crate::app;
use crate::listening;
use axum::response::IntoResponse;
use serde_json::{Value, json};
use shadows_agent::assistant::AssistantProgram;
use shadows_core::testing::{SessionsConfig, acp};
use shadows_core::{AgentInput, AylulConfig, ThreadId};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the provider answers next, and what it was sent with which key.
#[derive(Default)]
struct Script {
    answers: VecDeque<Vec<Value>>,
    asked: Vec<(String, Value)>,
}
type Shared = Arc<Mutex<Script>>;

/// One answer as the Messages API streams it.
fn stream(blocks: &[Value]) -> String {
    let calls = blocks.iter().any(|block| block["type"] == "tool_use");
    let mut events = vec![json!({"type": "message_start", "message": {
        "id": "msg_1", "type": "message", "role": "assistant", "model": "m", "content": [],
        "stop_reason": null, "stop_sequence": null,
        "usage": {"input_tokens": 100, "output_tokens": 1}
    }})];
    for (index, block) in blocks.iter().enumerate() {
        let (start, delta) = match block["type"].as_str() {
            Some("text") => (
                json!({"type": "text", "text": ""}),
                json!({"type": "text_delta", "text": block["text"]}),
            ),
            _ => (
                json!({"type": "tool_use", "id": block["id"], "name": block["name"], "input": {}}),
                json!({"type": "input_json_delta", "partial_json": block["input"].to_string()}),
            ),
        };
        events.extend([
            json!({"type": "content_block_start", "index": index, "content_block": start}),
            json!({"type": "content_block_delta", "index": index, "delta": delta}),
            json!({"type": "content_block_stop", "index": index}),
        ]);
    }
    let stop = if calls { "tool_use" } else { "end_turn" };
    events.push(json!({"type": "message_delta",
        "delta": {"stop_reason": stop, "stop_sequence": null}, "usage": {"output_tokens": 20}}));
    events.push(json!({"type": "message_stop"}));
    let line = |event: &Value| {
        let kind = event["type"].as_str().unwrap();
        format!("event: {kind}\ndata: {event}\n\n")
    };
    events.iter().map(line).collect()
}

async fn provider(script: Shared) -> String {
    let answer = move |headers: axum::http::HeaderMap, body: String| {
        let script = script.clone();
        async move {
            let key = headers.get("x-api-key").map(|key| key.to_str().unwrap());
            let mut script = script.lock().unwrap();
            let asked = (
                key.unwrap_or_default().to_owned(),
                serde_json::from_str(&body).unwrap(),
            );
            script.asked.push(asked);
            match script.answers.pop_front() {
                Some(blocks) => {
                    ([("content-type", "text/event-stream")], stream(&blocks)).into_response()
                }
                None => (
                    axum::http::StatusCode::BAD_REQUEST,
                    axum::Json(json!({"type": "error", "error": {
                        "type": "invalid_request_error", "message": "the balance is used up"
                    }})),
                )
                    .into_response(),
            }
        }
    };
    let router = axum::Router::new().route("/v1/messages", axum::routing::post(answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

/// The turn's outcome and everything the conversation shows, once it ended.
async fn ended(app: &app::App, thread: &ThreadId, op: &shadows_core::OperationId) -> String {
    let operation = app::wait_terminal(app, op).await;
    let entries = app::entries_on(app, thread).await;
    format!("{} {operation:?}\n{entries:?}", operation.status_kind)
}

#[tokio::test]
async fn the_assistant_looks_at_the_projects_and_remembers_the_conversation() {
    let home = tempfile::tempdir().unwrap();
    let l = listening::listening_with(SessionsConfig {
        aylul: Some(AylulConfig {
            home_root: home.path().into(),
            project_slug: "aylul".into(),
        }),
        assistant: AssistantProgram(env!("CARGO_BIN_EXE_shadows").into()),
        setup_wait: Duration::from_secs(60),
        ..acp::test_config()
    })
    .await;
    let core = &l.app.core;
    let own = core
        .projects()
        .ensure_assistant("aylul", "AYLUL", home.path());
    let own = own.await.unwrap();
    let script = Shared::default();
    let address = provider(script.clone()).await;
    let saved = core.providers().create_provider(
        "provider".into(),
        serde_json::from_value(json!({"name": "Scripted", "base_url": address,
            "models": [{"id": "m", "context_window": 200000}]}))
        .unwrap(),
    );
    let saved = saved.await.unwrap();
    let key = core
        .providers()
        .set_key("key".into(), &saved.slug, "the-real-key");
    key.await.unwrap();
    let input: AgentInput = serde_json::from_value(json!({
        "name": "AYLUL", "provider": saved.slug, "default_model": "m", "engine": "shadows",
        "instructions": "Speak like a sailor."
    }))
    .unwrap();
    let agent = core
        .agents()
        .create_agent("agent".into(), input)
        .await
        .unwrap();
    let thread = core.threads().create(
        "thread".into(),
        &own.id,
        "Chat",
        Some("aylul"),
        Some(&agent.slug),
    );
    let thread = thread.await.unwrap().id;
    let project = l.app.project.to_string();
    let settings = json!({"model": "m", "effort": null, "mode": "acceptEdits"});

    // It lists the projects, looks into one, and answers.
    script.lock().unwrap().answers = VecDeque::from([
        vec![
            json!({"type": "text", "text": "Let me look."}),
            json!({"type": "tool_use", "id": "t1", "name": "mcp__shadows__projects", "input": {}}),
        ],
        vec![
            json!({"type": "tool_use", "id": "t2", "name": "mcp__shadows__project_state",
                "input": {"project_id": project}}),
            // It may look, and nothing else.
            json!({"type": "tool_use", "id": "t3", "name": "mcp__shadows__plan_approve",
                "input": {"project_id": project}}),
        ],
        vec![json!({"type": "text", "text": "Nothing waits for you."})],
    ]);
    let op = app::start_on(
        &l.app,
        thread.as_str(),
        "What is going on?",
        settings.clone(),
    )
    .await;
    let turn = ended(&l.app, &thread, &op).await;
    assert!(turn.starts_with("Completed"), "{turn}");
    assert!(turn.contains("Nothing waits for you."));
    let asked = std::mem::take(&mut script.lock().unwrap().asked);
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[0].0, "the-real-key", "the relay adds the key");
    let system = asked[0].1["system"].to_string();
    assert!(system.contains("Speak like a sailor."), "{system}");
    let tools: Vec<_> = asked[0].1["tools"].as_array().unwrap().iter().collect();
    let named = |name: &str| tools.iter().any(|tool| tool["name"] == name);
    assert!(named("mcp__shadows__projects") && !named("mcp__shadows__plan_approve"));
    let results = |request: &Value| {
        request["messages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone()
    };
    assert!(results(&asked[1].1).to_string().contains(&project));
    let looked = results(&asked[2].1);
    assert_eq!(looked["content"][0]["is_error"], false, "{looked}");
    assert_eq!(looked["content"][1]["is_error"], true, "{looked}");

    // A turn the provider refuses says why, and leaves nothing that would refuse the next.
    let op = app::start_on(&l.app, thread.as_str(), "This one fails", settings.clone()).await;
    let turn = ended(&l.app, &thread, &op).await;
    assert!(turn.starts_with("Failed"), "{turn}");
    assert!(turn.contains("the balance is used up"), "{turn}");

    // One that fails on the way is paid for up to there, so Usage counts it.
    let read = async || {
        let usage = core
            .usage()
            .usage("2000-01-01T00:00:00Z", "2100-01-01T00:00:00Z", None);
        usage.await.unwrap().totals.tokens_in
    };
    let before = read().await;
    script.lock().unwrap().answers = VecDeque::from([vec![
        json!({"type": "tool_use", "id": "t4", "name": "mcp__shadows__projects", "input": {}}),
    ]]);
    let op = app::start_on(&l.app, thread.as_str(), "Look again", settings.clone()).await;
    let turn = ended(&l.app, &thread, &op).await;
    assert!(turn.starts_with("Failed"), "{turn}");
    assert!(turn.contains("the balance is used up"), "{turn}");
    assert_eq!(read().await, before + 100);

    // The conversation goes on in a new process, from what is on disk.
    // What was said on a call since is told to it once, as background.
    core.harness().close_session(&thread).await.unwrap();
    for (by, text) in [
        ("person", "The harbour is closed."),
        ("voice", "I will keep it in mind."),
    ] {
        let words = json!({"command_id": format!("said-{by}"), "by": by, "text": text});
        for _ in 0..2 {
            let (status, answer) = app::post(
                &l.app,
                &format!("/api/threads/{thread}/spoken"),
                words.clone(),
            )
            .await;
            assert_eq!(status, 204, "{answer}");
        }
    }
    script.lock().unwrap().asked.clear();
    script.lock().unwrap().answers = VecDeque::from([
        vec![json!({"type": "text", "text": "Aye."})],
        vec![json!({"type": "text", "text": "Aye again."})],
    ]);
    let op = app::start_on(&l.app, thread.as_str(), "Sure?", settings.clone()).await;
    let turn = ended(&l.app, &thread, &op).await;
    assert!(turn.starts_with("Completed"), "{turn}");
    let request = script.lock().unwrap().asked[0].1.clone();
    let messages = request["messages"].to_string();
    assert!(messages.contains("What is going on?") && messages.contains("Nothing waits"));
    assert!(!messages.contains("This one fails"), "{messages}");
    assert!(
        messages.contains("The person, aloud on a call: The harbour is closed.")
            && messages.contains("Your voice on the call: I will keep it in mind."),
        "{messages}"
    );
    let op = app::start_on(&l.app, thread.as_str(), "Still sure?", settings).await;
    ended(&l.app, &thread, &op).await;
    let messages = script.lock().unwrap().asked[1].1["messages"].to_string();
    assert_eq!(messages.matches("The harbour is closed.").count(), 1);
    // The same command said twice is kept once.
    let entries = app::entries_on(&l.app, &thread).await;
    let spoken =
        |entry: &&shadows_core::ThreadEntry| entry.kind == shadows_core::ThreadEntryKind::Spoken;
    assert_eq!(entries.iter().filter(spoken).count(), 2);
}
