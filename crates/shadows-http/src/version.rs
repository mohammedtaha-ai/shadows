//! One job: the protocol versions this adapter speaks, and the route that announces them.
//!
//! These constants are the only place the numbers are written. A number rises only when
//! its contract breaks; an addition old readers ignore keeps it.

/// Every `/api/…` route, its bodies and its errors.
pub(crate) const API: u32 = 2;
/// The per-key streams and their frames.
pub(crate) const EVENTS: u32 = 1;
pub(crate) const STREAMS: u32 = 2;
/// `GET /api/threads/{id}/entries/page` and the single projected entry.
pub(crate) const ENTRY_PAGES: u32 = 1;
/// `POST /api/external/task-wait`: its body, its waits and its answers.
pub(crate) const EXTERNAL_WAIT: u32 = 1;

/// The versions served of each protocol; one each until parts update separately.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Protocols {
    pub api: Vec<u32>,
    pub events: Vec<u32>,
    pub streams: Vec<u32>,
    pub entry_pages: Vec<u32>,
    pub external_wait: Vec<u32>,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Version {
    pub product: &'static str,
    /// This Core's own version.
    pub core: &'static str,
    pub protocols: Protocols,
}

/// The same numbers as the route, for the OpenAPI document's `info`.
pub(crate) fn announced() -> serde_json::Value {
    serde_json::json!({
        "api": API,
        "events": EVENTS,
        "streams": STREAMS,
        "entry_pages": ENTRY_PAGES,
        "external_wait": EXTERNAL_WAIT,
    })
}

/// Answers in every mode, with or without a desktop runtime.
#[utoipa::path(
    get,
    path = "/api/version",
    tag = "meta",
    responses(
        (status = 200, description = "Core's version and the protocol versions it serves",
         body = Version)
    )
)]
pub(super) async fn version() -> axum::Json<Version> {
    axum::Json(Version {
        product: "shadows",
        core: env!("CARGO_PKG_VERSION"),
        protocols: Protocols {
            api: vec![API],
            events: vec![EVENTS],
            streams: vec![STREAMS],
            entry_pages: vec![ENTRY_PAGES],
            external_wait: vec![EXTERNAL_WAIT],
        },
    })
}
