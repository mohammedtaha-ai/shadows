//! HTTP translation for saved mockup revisions.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use shadows_core::{MockupPage, MockupQuery, MockupRevision, ProjectId};

use super::{AppState, Failure, failure::ErrorBody};

#[utoipa::path(
    get, path="/api/projects/{id}/mockups", tag="design", operation_id="list_mockups",
    params(("id"=ProjectId, Path), MockupQuery),
    responses((status=200,body=MockupPage),(status=404,body=ErrorBody))
)]
pub(super) async fn list(
    State(s): State<AppState>,
    Path(project): Path<ProjectId>,
    Query(query): Query<MockupQuery>,
) -> Result<Json<MockupPage>, Failure> {
    Ok(Json(s.core.design().mockups(&project, query).await?))
}

#[utoipa::path(
    get, path="/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}", tag="design",
    operation_id="get_mockup_revision",
    params(("id"=ProjectId, Path),("mockup_id"=String,Path),("revision"=i64,Path)),
    responses((status=200,body=MockupRevision),(status=404,body=ErrorBody))
)]
pub(super) async fn revision(
    State(s): State<AppState>,
    Path((project, mockup, revision)): Path<(ProjectId, String, i64)>,
) -> Result<Json<MockupRevision>, Failure> {
    Ok(Json(
        s.core
            .design()
            .mockup_revision(&project, &mockup, revision)
            .await?,
    ))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct ApproveMockup {
    command_id: String,
    expected_screen_revision: i64,
}

#[utoipa::path(
    post, path="/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/approve", tag="design",
    operation_id="approve_mockup_revision",
    params(("id"=ProjectId, Path),("mockup_id"=String,Path),("revision"=i64,Path)),
    request_body=ApproveMockup,
    responses((status=200,body=MockupRevision),(status=404,body=ErrorBody),
              (status=409,body=ErrorBody))
)]
pub(super) async fn approve(
    State(s): State<AppState>,
    Path((project, mockup, revision)): Path<(ProjectId, String, i64)>,
    Json(input): Json<ApproveMockup>,
) -> Result<Json<MockupRevision>, Failure> {
    Ok(Json(
        s.core
            .turns()
            .approve_mockup(
                &project,
                &mockup,
                revision,
                input.expected_screen_revision,
                input.command_id,
            )
            .await?,
    ))
}

/// Where a mockup's own pages are served, apart from the API: a page here runs its scripts
/// with no origin, and the guard lets that page ask for its own files.
pub(super) const PAGES: &str = "/mockup/";

pub(super) fn pages() -> axum::Router<AppState> {
    axum::Router::new().route(
        "/mockup/{project}/{mockup}/{revision}/{*file}",
        axum::routing::get(page),
    )
}

/// One file of a revision, as its preview asks for it. A page may load only files under its
/// own revision: no network, no API, no form target, and no origin of its own.
async fn page(
    State(s): State<AppState>,
    Path((project, mockup, revision, file)): Path<(ProjectId, String, i64, String)>,
    headers: HeaderMap,
) -> Response {
    let found = s
        .core
        .design()
        .mockup_asset(&project, &mockup, revision, &file)
        .await;
    let (status, media, body) = match found {
        Ok((media, bytes)) => (StatusCode::OK, media, bytes),
        Err(error) => (
            Failure::from(error).into_response().status(),
            "text/html".into(),
            b"<p>This page of the mockup could not be opened.</p>".to_vec(),
        ),
    };
    let media = match media.as_str() {
        text if text.starts_with("text/") => format!("{text}; charset=utf-8"),
        other => other.to_owned(),
    };
    // The guard has already checked that this names this machine or an address.
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .unwrap_or("127.0.0.1");
    let own = format!("http://{host}{PAGES}{project}/{mockup}/{revision}/");
    let policy = format!(
        "sandbox allow-scripts allow-forms; default-src 'none'; \
         script-src {own} data: blob: 'unsafe-inline' 'unsafe-eval'; \
         style-src {own} data: 'unsafe-inline'; img-src {own} data: blob:; \
         font-src {own} data:; media-src {own} data: blob:; connect-src {own} data: blob:; \
         frame-src {own}; worker-src blob:; object-src 'none'; base-uri 'none'; \
         form-action 'none'"
    );
    (
        status,
        [
            (header::CONTENT_TYPE, media.as_str()),
            (header::CONTENT_SECURITY_POLICY, policy.as_str()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            // Module scripts and fonts of a page without an origin are read across origins.
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "null"),
        ],
        body,
    )
        .into_response()
}

#[utoipa::path(post,
    path="/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/handoff",tag="design",
    params(("id"=ProjectId,Path),("mockup_id"=String,Path),("revision"=i64,Path)),
    request_body=shadows_core::DesignHandoff,
    responses((status=200,body=shadows_core::HandoffResult),
              (status=404,body=ErrorBody),
              (status=409,body=ErrorBody),(status=422,body=ErrorBody)))]
pub(super) async fn handoff(
    State(s): State<AppState>,
    Path((p, id, revision)): Path<(ProjectId, String, i64)>,
    Json(req): Json<shadows_core::DesignHandoff>,
) -> Result<Json<shadows_core::HandoffResult>, Failure> {
    Ok(Json(
        s.core.turns().handoff_design(p, id, revision, req).await?,
    ))
}
