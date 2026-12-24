//! One SSE transport for many subscriptions: a browser's tabs share one connection, each
//! subscription told apart by its `view`.
use super::{AppState, Failure, failure::ErrorBody, sse::WireFrame, version::STREAMS};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderMap, header},
    response::sse::{Event, Sse},
};
use shadows_core::{StreamControlError, StreamItem, StreamKey, StreamPayload, StreamTarget};
use std::{convert::Infallible, time::Duration};
use tokio_stream::wrappers::ReceiverStream;

#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct StreamSubscriptions {
    connection_id: String,
    revision: u64,
    subscriptions: Vec<Target>,
}
#[derive(serde::Deserialize, utoipa::ToSchema)]
struct Target {
    #[serde(flatten)]
    key: Key,
    view: u64,
    generation: u64,
    after: i64,
}

#[derive(serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase", tag = "kind", content = "id")]
enum Key {
    Thread(shadows_core::ThreadId),
    Project(shadows_core::ProjectId),
    Recheck(String),
    Environment(shadows_core::ProjectId),
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct StreamAck {
    revision: u64,
}
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(super) struct StreamFrame {
    #[serde(flatten)]
    key: Key,
    view: u64,
    generation: u64,
    event: &'static str,
    data: String,
}

fn envelope(item: StreamItem) -> StreamFrame {
    let key = match item.key {
        StreamKey::Thread(id) => Key::Thread(id),
        StreamKey::Project(id) => Key::Project(id),
        StreamKey::Recheck(id) => Key::Recheck(id),
        StreamKey::Environment(id) => Key::Environment(id),
    };
    let wire = match item.payload {
        StreamPayload::Event(d) => super::sse::frame(*d),
        StreamPayload::Check(c) => super::runs::check_frame(c),
        StreamPayload::Environment(e) => super::environment::frame(e),
        StreamPayload::Failure => WireFrame::default()
            .event("subscription-error")
            .data("SUBSCRIPTION_FAILED"),
    };
    StreamFrame {
        key,
        view: item.view,
        generation: item.generation,
        event: wire.event,
        data: wire.data,
    }
}

fn origin(h: &HeaderMap) -> Option<&str> {
    h.get(header::ORIGIN).and_then(|o| o.to_str().ok())
}

#[utoipa::path(
    put,
    path = "/api/streams/subscriptions",
    tag = "stream",
    operation_id = "replaceSubscriptions",
    request_body = StreamSubscriptions,
    responses(
        (status = 200, body = StreamAck),
        (status = 400, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub(super) async fn replace(
    State(s): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<StreamSubscriptions>, JsonRejection>,
) -> Result<Json<StreamAck>, Failure> {
    let Json(body) = body.map_err(|_| Failure::stream_control(StreamControlError::Invalid))?;
    let desired = body
        .subscriptions
        .into_iter()
        .map(|t| StreamTarget {
            key: match t.key {
                Key::Thread(id) => StreamKey::Thread(id),
                Key::Project(id) => StreamKey::Project(id),
                Key::Recheck(id) => StreamKey::Recheck(id),
                Key::Environment(id) => StreamKey::Environment(id),
            },
            view: t.view,
            generation: t.generation,
            after: t.after,
        })
        .collect();
    let revision = s
        .core
        .events()
        .replace_stream(
            origin(&headers),
            &body.connection_id,
            body.revision,
            desired,
        )
        .map_err(Failure::stream_control)?;
    Ok(Json(StreamAck { revision }))
}

/// Streams v2 starts with ready {version,connection_id}. Replace the subscription set
/// with PUT. Each frame carries StreamFrame, preserving the original string data.
/// A ping arrives every 15 seconds. Reopening always starts an empty connection.
#[utoipa::path(
    get,
    path = "/api/streams",
    tag = "stream",
    operation_id = "openStreams",
    responses((status = 200, content_type = "text/event-stream", body = String))
)]
pub(super) async fn open(
    State(s): State<AppState>,
    headers: HeaderMap,
) -> Sse<ReceiverStream<Result<Event, Infallible>>> {
    let mut lease = s
        .core
        .events()
        .open_stream(origin(&headers).map(str::to_owned));
    let (tx, rx) = tokio::sync::mpsc::channel(128);
    let mut stop = s.shutdown;
    tokio::spawn(async move {
        let mut ping = tokio::time::interval(Duration::from_secs(15));
        ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ping.tick().await;
        let ready = serde_json::json!({"version":STREAMS,"connection_id":lease.id()});
        let mut event = Event::default().event("ready").data(ready.to_string());
        loop {
            tokio::select! {
                biased;
                _ = stop.wait_for(|v| *v) => return,
                sent = tokio::time::timeout(Duration::from_secs(10),tx.send(Ok(event))) => {
                    if !matches!(sent, Ok(Ok(()))) { return }
                }
            }
            event = tokio::select! {
                biased;
                _ = stop.wait_for(|v| *v) => return,
                _ = tx.closed() => return,
                _ = ping.tick() => Event::default().event("ping").data("{}"),
                delivery = lease.next() => {
                    let Some(item) = delivery else {return};
                    let Ok(data) = serde_json::to_string(&envelope(item)) else {return};
                    Event::default().event("frame").data(data)
                }
            };
        }
    });
    Sse::new(ReceiverStream::new(rx))
}
