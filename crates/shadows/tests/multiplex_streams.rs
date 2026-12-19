//! Exercise the event handshake through the same HTTP router as the legacy stream.
use axum::{
    body::{Body, BodyDataStream},
    http::Request,
};
use serde_json::{Value, json};
use shadows_core::testing::acp;
use std::time::Duration;
use tokio_stream::StreamExt;
use tower::ServiceExt;
#[path = "fixtures/app.rs"]
mod app;

async fn get(app: &app::App, path: &str) -> BodyDataStream {
    let res = app
        .router
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    res.into_body().into_data_stream()
}
async fn event(rx: &mut BodyDataStream) -> (String, String) {
    let data = tokio::time::timeout(Duration::from_secs(4), rx.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let s = std::str::from_utf8(&data).unwrap();
    let field = |prefix: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(prefix))
            .unwrap()
            .trim_start()
            .to_string()
    };
    (field("event:"), field("data:"))
}
async fn open(app: &app::App) -> (String, BodyDataStream) {
    let mut rx = get(app, "/api/streams").await;
    let (kind, data) = event(&mut rx).await;
    assert_eq!(kind, "ready");
    let ready: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(ready["version"], 2);
    (ready["connection_id"].as_str().unwrap().to_owned(), rx)
}
async fn put(app: &app::App, id: &str, revision: u64, subscriptions: Value) -> u16 {
    let (status, body) = app::call(
        app,
        "PUT",
        "/api/streams/subscriptions",
        Some(json!({"connection_id":id,"revision":revision,"subscriptions":subscriptions})),
    )
    .await;
    if status == 200 {
        assert_eq!(body, json!({"revision":revision}));
    }
    status
}
#[tokio::test]
async fn control_before_ready_or_after_drop_is_unknown() {
    let app = app::test_app().await;
    assert_eq!(put(&app, "missing", 1, json!([])).await, 404);
    let (id, rx) = open(&app).await;
    assert_eq!(put(&app, &id, 2, json!([])).await, 200);
    assert_eq!(put(&app, &id, 2, json!([])).await, 200);
    assert_eq!(put(&app, &id, 1, json!([])).await, 409);
    assert_eq!(put(&app, &id, 3, json!([{"kind":"other"}])).await, 400);
    drop(rx);
    let (other, _rx) = open(&app).await;
    assert_ne!(id, other);
    tokio::time::timeout(Duration::from_secs(2), async {
        while put(&app, &id, 3, json!([])).await != 404 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn legacy_and_multiplex_decode_equally() {
    let app = app::test_app().await;
    let mut old = get(&app, &format!("/api/subscribe?thread_id={}", app.thread)).await;
    let (id, mut rx) = open(&app).await;
    assert_eq!(
        put(
            &app,
            &id,
            1,
            json!([{"kind":"thread","id":app.thread,"view":0,"generation":1,"after":0}])
        )
        .await,
        200
    );
    loop {
        let (name, data) = event(&mut old).await;
        let (kind, new) = event(&mut rx).await;
        assert_eq!(kind, "frame");
        let frame: Value = serde_json::from_str(&new).unwrap();
        assert_eq!(frame["event"], name);
        assert_eq!(frame["data"], data);
        if name == "caught-up" {
            break;
        }
    }
}
#[tokio::test]
async fn partial_subscription_failure_keeps_siblings() {
    let app = app::test_app().await;
    let (id, mut rx) = open(&app).await;
    assert_eq!(
        put(
            &app,
            &id,
            1,
            json!([
            {"kind":"project","id":app.thread,"view":0,"generation":1,"after":0},
            {"kind":"thread","id":app.thread,"view":0,"generation":2,"after":0}
            ])
        )
        .await,
        200
    );
    let (mut caught, mut failed) = (false, false);
    while !caught || !failed {
        let (_, data) = event(&mut rx).await;
        let f: Value = serde_json::from_str(&data).unwrap();
        caught |= f["event"] == "caught-up" && f["generation"] == 2;
        failed |= f["event"] == "subscription-error" && f["kind"] == "project";
    }
}

#[tokio::test]
async fn replays_per_key_before_live() {
    let app = app::test_app().await;
    let events = app.core.events();
    let mut lease = events.open_stream(None);
    let key = shadows_core::StreamKey::Thread(app.thread.clone());
    let target = |generation, after| shadows_core::StreamTarget {
        key: key.clone(),
        view: 0,
        generation,
        after,
    };
    for (generation, after) in [(1, 0), (2, 100)] {
        events
            .replace_stream(
                None,
                lease.id(),
                generation,
                vec![target(generation, after)],
            )
            .unwrap();
        let mut last = after;
        loop {
            let item = tokio::time::timeout(Duration::from_secs(3), lease.next())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(item.generation, generation);
            if let shadows_core::StreamPayload::Event(e) = item.payload {
                match *e {
                    shadows_core::Delivery::Durable(ev) => {
                        assert!(ev.seq > last);
                        last = ev.seq;
                    }
                    shadows_core::Delivery::CaughtUp { seq } => {
                        assert_eq!(last, seq);
                        break;
                    }
                    _ => panic!("live before replay"),
                }
            }
        }
    }
}

fn sub(kind: &str, id: &str, view: u64, after: i64) -> Value {
    json!({"kind":kind,"id":id,"view":view,"generation":1,"after":after})
}
async fn frame(rx: &mut BodyDataStream) -> Value {
    loop {
        let (kind, data) = event(rx).await;
        if kind == "frame" {
            return serde_json::from_str(&data).unwrap();
        }
    }
}
/// Every frame of one view until its caught-up, as (event, seq) pairs.
async fn replay_of_two(rx: &mut BodyDataStream) -> [Vec<(String, i64)>; 3] {
    let mut seen: [Vec<(String, i64)>; 3] = Default::default();
    let mut caught = [false; 3];
    while !(caught[1] && caught[2]) {
        let f = frame(rx).await;
        let view = f["view"].as_u64().unwrap() as usize;
        let name = f["event"].as_str().unwrap().to_owned();
        let data: Value = serde_json::from_str(f["data"].as_str().unwrap()).unwrap();
        let seq = data["seq"].as_i64().unwrap_or(-1);
        caught[view] |= name == "caught-up";
        seen[view].push((name, seq));
    }
    seen
}

#[tokio::test]
async fn two_views_of_one_thread_replay_from_independent_positions() {
    let app = app::test_app().await;
    let thread = app.thread.to_string();
    // Learn the thread's durable sequences from one view alone.
    let (id, mut rx) = open(&app).await;
    assert_eq!(
        put(&app, &id, 1, json!([sub("thread", &thread, 1, 0)])).await,
        200
    );
    let mut seqs = vec![];
    loop {
        let f = frame(&mut rx).await;
        if f["event"] == "caught-up" {
            break;
        }
        let data: Value = serde_json::from_str(f["data"].as_str().unwrap()).unwrap();
        if let Some(seq) = data["seq"].as_i64() {
            seqs.push(seq);
        }
    }
    assert!(!seqs.is_empty(), "the fixture thread has durable events");
    let first = seqs[0];
    let (id, mut rx) = open(&app).await;
    let set = json!([
        sub("thread", &thread, 1, 0),
        sub("thread", &thread, 2, first)
    ]);
    assert_eq!(put(&app, &id, 1, set).await, 200);
    let seen = replay_of_two(&mut rx).await;
    let durable =
        |v: &Vec<(String, i64)>, seq| v.iter().any(|(n, s)| n != "caught-up" && *s == seq);
    assert!(durable(&seen[1], first));
    assert!(!durable(&seen[2], first));
    assert_eq!(seen[2].last().unwrap().0, "caught-up");
}

#[tokio::test]
async fn the_same_key_and_view_twice_is_invalid() {
    let app = app::test_app().await;
    let thread = app.thread.to_string();
    let (id, _rx) = open(&app).await;
    let twice = json!([sub("thread", &thread, 3, 0), sub("thread", &thread, 3, 0)]);
    assert_eq!(put(&app, &id, 1, twice).await, 400);
    let mut missing = sub("thread", &thread, 0, 0);
    missing.as_object_mut().unwrap().remove("view");
    assert_eq!(put(&app, &id, 1, json!([missing])).await, 400);
    for bad in [json!(-1), json!(9_007_199_254_740_992_u64)] {
        let mut s = sub("thread", &thread, 0, 0);
        s["view"] = bad;
        assert_eq!(put(&app, &id, 1, json!([s])).await, 400);
    }
}

#[tokio::test]
async fn too_many_subscriptions_are_invalid() {
    let app = app::test_app().await;
    let (id, _rx) = open(&app).await;
    let set = |n: u64| Value::from_iter((0..n).map(|v| sub("recheck", "r", v, 0)));
    assert_eq!(put(&app, &id, 1, set(257)).await, 400);
    assert_eq!(put(&app, &id, 1, set(256)).await, 200);
}

#[tokio::test]
async fn a_frame_names_its_view() {
    let app = app::test_app().await;
    let thread = app.thread.to_string();
    let (id, mut rx) = open(&app).await;
    let view = 9_007_199_254_740_991_u64;
    assert_eq!(
        put(&app, &id, 1, json!([sub("thread", &thread, view, 0)])).await,
        200
    );
    let f = frame(&mut rx).await;
    assert_eq!(f["view"], view);
    assert_eq!(f["kind"], "thread");
}
