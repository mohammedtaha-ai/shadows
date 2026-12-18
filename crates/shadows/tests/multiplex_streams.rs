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
    assert_eq!(ready["version"], 1);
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
            json!([{"kind":"thread","id":app.thread,"generation":1,"after":0}])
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
            {"kind":"project","id":app.thread,"generation":1,"after":0},
            {"kind":"thread","id":app.thread,"generation":2,"after":0}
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
