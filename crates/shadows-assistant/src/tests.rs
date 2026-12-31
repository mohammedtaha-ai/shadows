//! The engine whole: a client speaking ACP to it, a provider that answers from a script, and a
//! tool server over HTTP.
use crate::agent::connect;
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Channel, Client, UntypedMessage};
use agent_client_protocol::{on_receive_notification, on_receive_request};
use axum::body::Body;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use futures_util::StreamExt;
use serde_json::{Value, json};
use shadows_agent::assistant::{Launch, LaunchModel};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WINDOW: u32 = 100_000;

/// What the provider does with one request.
enum Reply {
    /// Answers with these blocks, why it stopped, and how many tokens it read.
    Say(Vec<Value>, &'static str, u64),
    /// Says this much, and the connection is lost.
    Cut(&'static str),
    /// Says this much, and no more.
    Hold(&'static str),
    Refuse(u16),
}

fn words(text: &str) -> Reply {
    Reply::Say(vec![json!({"type": "text", "text": text})], "end_turn", 10)
}

fn call(tool: &str) -> Reply {
    let call = json!({"type": "tool_use", "id": "t1", "name": format!("mcp__t__{tool}")});
    Reply::Say(vec![call], "tool_use", 10)
}

#[derive(Default)]
struct Script {
    replies: VecDeque<Reply>,
    asked: Vec<Value>,
}

fn stream(reply: Reply) -> Response {
    let (blocks, end, read, hold) = match reply {
        Reply::Say(blocks, stop, read) => (blocks, Some(stop), read, false),
        Reply::Cut(text) => (vec![json!({"type": "text", "text": text})], None, 10, false),
        Reply::Hold(text) => (vec![json!({"type": "text", "text": text})], None, 10, true),
        Reply::Refuse(status) => {
            let status = axum::http::StatusCode::from_u16(status).unwrap();
            let said = json!({"type": "error", "error": {"type": "error", "message": "no"}});
            // The client's own second tries only take time here.
            return (status, [("x-should-retry", "false")], axum::Json(said)).into_response();
        }
    };
    let mut events = vec![json!({"type": "message_start", "message": {
        "id": "m", "type": "message", "role": "assistant", "model": "m", "content": [],
        "stop_reason": null, "stop_sequence": null,
        "usage": {"input_tokens": read, "output_tokens": 1}
    }})];
    for (index, block) in blocks.iter().enumerate() {
        let (start, delta) = if block["type"] == "text" {
            let delta = json!({"type": "text_delta", "text": block["text"]});
            (json!({"type": "text", "text": ""}), delta)
        } else {
            let mut start = block.clone();
            start["input"] = json!({});
            (
                start,
                json!({"type": "input_json_delta", "partial_json": "{}"}),
            )
        };
        events.push(json!({"type": "content_block_start", "index": index, "content_block": start}));
        events.push(json!({"type": "content_block_delta", "index": index, "delta": delta}));
        if end.is_some() {
            events.push(json!({"type": "content_block_stop", "index": index}));
        }
    }
    if let Some(stop) = end {
        events.push(
            json!({"type": "message_delta", "usage": {"output_tokens": 5},
            "delta": {"stop_reason": stop, "stop_sequence": null}}),
        );
        events.push(json!({"type": "message_stop"}));
    }
    let lines = events.into_iter().map(|event| {
        let kind = event["type"].as_str().unwrap();
        Ok::<_, std::io::Error>(format!("event: {kind}\ndata: {event}\n\n"))
    });
    let lines = futures_util::stream::iter(lines);
    let body = if hold {
        Body::from_stream(lines.chain(futures_util::stream::pending()))
    } else {
        Body::from_stream(lines)
    };
    ([("content-type", "text/event-stream")], body).into_response()
}

/// Three tools that only read: `picture` in a form no model takes, `long`, and `never`, which does
/// not answer. It takes `delay` to start.
async fn tools(delay: Duration, request: Value) -> Response {
    let result = match request["method"].as_str().unwrap_or_default() {
        "initialize" => {
            tokio::time::sleep(delay).await;
            json!({"protocolVersion": request["params"]["protocolVersion"],
                "capabilities": {"tools": {}}, "serverInfo": {"name": "t", "version": "1"}})
        }
        "tools/list" => {
            let tool = |name: &str| {
                json!({"name": name, "inputSchema": {"type": "object"},
                    "annotations": {"readOnlyHint": true}})
            };
            json!({"tools": [tool("picture"), tool("long"), tool("never")]})
        }
        "tools/call" if request["params"]["name"] == "picture" => {
            json!({"content": [{"type": "image", "mimeType": "image/svg+xml", "data": "PHN2Zy8+"}]})
        }
        "tools/call" if request["params"]["name"] == "never" => std::future::pending().await,
        "tools/call" => json!({"content": [{"type": "text", "text": "long ".repeat(1_000)}]}),
        _ => return axum::http::StatusCode::ACCEPTED.into_response(),
    };
    axum::Json(json!({"jsonrpc": "2.0", "id": request["id"], "result": result})).into_response()
}

struct Talk {
    cx: ConnectionTo<agent_client_protocol::Agent>,
    script: Arc<Mutex<Script>>,
    /// What the tool servers were sent.
    sent: Arc<Mutex<Vec<Value>>>,
    shown: Arc<Mutex<String>>,
    session: String,
    _home: tempfile::TempDir,
}

impl Talk {
    async fn open(servers: &[(&str, Duration)]) -> Self {
        let script = Arc::<Mutex<Script>>::default();
        let provider = script.clone();
        let mut router = axum::Router::new().route(
            "/v1/messages",
            post(move |body: String| async move {
                let mut script = provider.lock().unwrap();
                script.asked.push(serde_json::from_str(&body).unwrap());
                let reply = script.replies.pop_front();
                stream(reply.unwrap_or_else(|| words("ok")))
            }),
        );
        let sent = Arc::<Mutex<Vec<Value>>>::default();
        for (name, delay) in servers {
            let (delay, sent) = (*delay, sent.clone());
            let answer = move |body: String| {
                let request: Value = serde_json::from_str(&body).unwrap();
                sent.lock().unwrap().push(request.clone());
                tools(delay, request)
            };
            router = router.route(&format!("/{name}"), post(answer));
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        let home = tempfile::tempdir().unwrap();
        let launch = Launch {
            base_url: address.clone(),
            pass: "pass".into(),
            home: home.path().into(),
            models: vec![LaunchModel {
                id: "m".into(),
                window: WINDOW,
            }],
            model: "m".into(),
            anthropic: false,
        };
        let (ours, engine) = Channel::duplex();
        tokio::spawn(async move { connect(launch, engine).await.unwrap() });
        let shown = Arc::<Mutex<String>>::default();
        let updates = shown.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let client = Client
                .v1()
                .on_receive_notification(
                    async move |update: UntypedMessage, _cx| {
                        updates.lock().unwrap().push_str(&update.params.to_string());
                        Ok(())
                    },
                    on_receive_notification!(),
                )
                .on_receive_request(
                    async move |_: UntypedMessage, responder: Responder<Value>, _cx| {
                        responder
                            .respond_with_error(agent_client_protocol::Error::method_not_found())
                    },
                    on_receive_request!(),
                );
            let done = client.connect_with(ours, async move |cx| {
                tx.send(cx).ok();
                std::future::pending::<Result<(), _>>().await
            });
            done.await.unwrap();
        });
        let mut talk = Self {
            cx: rx.await.unwrap(),
            script,
            sent,
            shown,
            session: String::new(),
            _home: home,
        };
        talk.send("initialize", json!({"protocolVersion": 1}))
            .await
            .unwrap();
        let servers: Vec<Value> = servers
            .iter()
            .map(|(name, _)| {
                json!({"type": "http", "name": name, "headers": [],
                    "url": format!("{address}/{name}")})
            })
            .collect();
        let new = json!({"cwd": talk._home.path(), "mcpServers": servers});
        let opened = talk.send("session/new", new).await.unwrap();
        talk.session = opened["sessionId"].as_str().unwrap().into();
        talk
    }

    async fn send(&self, method: &str, params: Value) -> Result<Value, Value> {
        let request = UntypedMessage::new(method, params).unwrap();
        let answer = self.cx.send_request(request).block_task().await;
        answer.map_err(|error| serde_json::to_value(error).unwrap())
    }

    fn script(&self, replies: impl Into<VecDeque<Reply>>) {
        self.script.lock().unwrap().replies = replies.into();
    }

    async fn say(&self, text: &str) -> Result<Value, Value> {
        let prompt = json!([{"type": "text", "text": text}]);
        let params = json!({"sessionId": self.session, "prompt": prompt});
        self.send("session/prompt", params).await
    }

    /// What the model was sent last.
    fn heard(&self) -> Value {
        self.script.lock().unwrap().asked.last().unwrap()["messages"].clone()
    }

    /// The requests of `method` the tool servers were sent, once there is one that `fits`.
    async fn until_sent(&self, method: &str, fits: impl Fn(&Value) -> bool) -> Vec<Value> {
        for _ in 0..500 {
            let sent = self.sent.lock().unwrap().clone();
            let of: Vec<Value> = sent.into_iter().filter(|m| m["method"] == method).collect();
            if of.iter().any(&fits) {
                return of;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no such {method} was sent");
    }

    fn cancel(&self) {
        let cancel = json!({"sessionId": self.session});
        let cancel = UntypedMessage::new("session/cancel", cancel).unwrap();
        self.cx.send_notification(cancel).unwrap();
    }

    async fn until_shown(&self, text: &str) {
        for _ in 0..500 {
            if self.shown.lock().unwrap().contains(text) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{text} was never shown");
    }
}

#[tokio::test]
async fn a_result_the_provider_refuses_does_not_end_the_conversation() {
    let talk = Talk::open(&[("t", Duration::ZERO)]).await;
    // A picture no model takes is never sent.
    talk.script([call("picture"), words("Seen.")]);
    talk.say("Draw").await.unwrap();
    assert!(!talk.heard().to_string().contains("PHN2Zy8+"));

    talk.script([call("long"), Reply::Refuse(400), words("Too long.")]);
    let answered = talk.say("Read it").await.unwrap();
    assert_eq!(answered["stopReason"], "end_turn");
    talk.say("Go on").await.unwrap();
    let heard = talk.heard().to_string();
    assert!(heard.contains("could not be sent to you"), "{heard}");
    assert!(heard.contains("Too long.") && !heard.contains("long long"));
}

#[tokio::test]
async fn a_message_is_taken_back_only_when_its_content_is_refused() {
    let talk = Talk::open(&[]).await;
    talk.script([Reply::Refuse(529)]);
    talk.say("My name is Mona").await.unwrap_err();
    talk.script([Reply::Cut("First, the plan")]);
    let failed = talk.say("Build a shop").await.unwrap_err();
    // What it had read is paid for, so Usage counts it.
    assert_eq!(failed["data"]["usage"]["inputTokens"], 10, "{failed}");
    talk.script([Reply::Refuse(400)]);
    talk.say("Refused for good").await.unwrap_err();
    talk.say("Go on").await.unwrap();
    let heard = talk.heard().to_string();
    for kept in ["Mona", "Build a shop", "First, the plan", "Go on"] {
        assert!(heard.contains(kept), "{kept}: {heard}");
    }
    assert!(!heard.contains("Refused for good"), "{heard}");
}

#[tokio::test]
async fn a_slow_server_does_not_hold_the_conversation_and_joins_it_later() {
    let slow = Duration::from_millis(1_800);
    let talk = Talk::open(&[("t", Duration::ZERO), ("late", slow)]).await;
    talk.say("Hello").await.unwrap();
    let last = || talk.script.lock().unwrap().asked.last().unwrap().clone();
    let first = last();
    assert!(first["system"].to_string().contains("late: still starting"));
    assert!(first["tools"].to_string().contains("mcp__t__long"));
    assert!(!first["tools"].to_string().contains("mcp__late__long"));
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        talk.say("Now?").await.unwrap();
        if last()["tools"].to_string().contains("mcp__late__long") {
            return;
        }
    }
    panic!("the late server never joined");
}

#[tokio::test]
async fn what_is_sent_into_a_turn_that_is_then_stopped_is_not_lost() {
    let talk = Talk::open(&[]).await;
    talk.script([Reply::Hold("I will use SQLite")]);
    let turn = talk.say("Start");
    let stop = async {
        talk.until_shown("SQLite").await;
        let prompt = json!([{"type": "text", "text": "Use Postgres"}]);
        let steer = json!({"sessionId": talk.session, "prompt": prompt});
        let taken = talk.send("_session/steering", steer).await.unwrap();
        assert_eq!(taken["outcome"], "injected");
        talk.cancel();
    };
    let (ended, ()) = tokio::join!(turn, stop);
    assert_eq!(ended.unwrap()["stopReason"], "cancelled");
    talk.say("Go on").await.unwrap();
    let heard = talk.heard().to_string();
    assert!(heard.contains("SQLite [stopped here]"), "{heard}");
    assert!(heard.contains("Use Postgres"), "{heard}");
}

#[tokio::test]
async fn only_a_whole_summary_takes_the_place_of_the_conversation() {
    let talk = Talk::open(&[("t", Duration::ZERO)]).await;
    let full = u64::from(WINDOW) - 1_000;
    let answer = || {
        let said = json!({"type": "text", "text": "Noted."});
        Reply::Say(vec![said], "end_turn", full)
    };
    let on_the_way = vec![
        json!({"type": "text", "text": "Let me look first."}),
        json!({"type": "tool_use", "id": "t9", "name": "mcp__t__long"}),
    ];
    talk.script([answer(), Reply::Say(on_the_way, "tool_use", 10)]);
    talk.say("The budget is 100").await.unwrap();
    // The next turn sums up again before it asks, and this time the whole of it does not fit.
    talk.script([
        Reply::Refuse(400),
        words("A shop, budget 100."),
        words("Yes."),
    ]);
    talk.say("Remember it?").await.unwrap();
    let asked = &talk.script.lock().unwrap().asked;
    let summed = &asked[asked.len() - 2]["messages"];
    assert!(summed.to_string().contains("The budget is 100"), "{summed}");
    let heard = asked.last().unwrap()["messages"].to_string();
    assert!(heard.contains("A shop, budget 100."), "{heard}");
    assert!(!heard.contains("Let me look first."), "{heard}");
}

#[tokio::test]
async fn a_call_cut_by_a_full_window_does_not_end_the_conversation() {
    let talk = Talk::open(&[("t", Duration::ZERO)]).await;
    let cut = vec![json!({"type": "tool_use", "id": "t1", "name": "mcp__t__long"})];
    talk.script([Reply::Say(cut, "model_context_window_exceeded", 10)]);
    let ended = talk.say("Read all of it").await.unwrap();
    assert_eq!(ended["stopReason"], "max_tokens");
    talk.say("Go on").await.unwrap();
    let heard = talk.heard();
    assert_eq!(heard[2]["content"][0]["type"], "tool_result", "{heard}");
    assert_eq!(heard[2]["content"][0]["tool_use_id"], "t1");
}

#[tokio::test]
async fn a_server_hears_that_a_stopped_turn_no_longer_waits_for_its_call() {
    let talk = Talk::open(&[("t", Duration::ZERO)]).await;
    talk.script([call("long"), words("Read.")]);
    talk.say("Read it").await.unwrap();

    talk.script([call("never")]);
    let turn = talk.say("Wait for it");
    let stop = async {
        let never = |call: &Value| call["params"]["name"] == "never";
        let calls = talk.until_sent("tools/call", never).await;
        talk.cancel();
        calls.last().unwrap()["id"].clone()
    };
    let (ended, id) = tokio::join!(turn, stop);
    assert_eq!(ended.unwrap()["stopReason"], "cancelled");
    // The call before it was answered, so it is not among them.
    let told = talk.until_sent("notifications/cancelled", |_| true).await;
    let ids: Vec<_> = told
        .iter()
        .map(|m| m["params"]["requestId"].clone())
        .collect();
    assert_eq!(ids, [id]);
}
