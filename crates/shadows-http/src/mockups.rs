//! HTTP translation for saved mockup revisions.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use shadows_core::{MockupPage, MockupQuery, MockupRevision, ProjectId};

use super::{AppState, Failure, failure::ErrorBody};

const PREVIEW_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; \
    img-src data:; base-uri 'none'; form-action 'none'; connect-src 'none'; \
    frame-src 'none'; worker-src 'none'; object-src 'none'";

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

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in=Query)]
pub(super) struct PreviewQuery {
    file: Option<String>,
}

#[utoipa::path(
    get, path="/api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/preview", tag="design",
    operation_id="preview_mockup_revision",
    params(("id"=ProjectId, Path),("mockup_id"=String,Path),("revision"=i64,Path), PreviewQuery),
    responses(
        (status=200,body=String,content_type="text/html"),
        (status=404,body=String,content_type="text/html"),
        (status=500,body=String,content_type="text/html")
    )
)]
pub(super) async fn preview(
    State(s): State<AppState>,
    Path((project, mockup, revision)): Path<(ProjectId, String, i64)>,
    Query(query): Query<PreviewQuery>,
) -> Response {
    let prepared = s
        .core
        .design()
        .mockup_preview(
            &project,
            &mockup,
            revision,
            query.file.as_deref().unwrap_or("index.html"),
        )
        .await;
    let (status, body) = match prepared {
        Ok(html) => (StatusCode::OK, html),
        Err(error) => {
            let status = Failure::from(error).into_response().status();
            (
                status,
                "<p>The saved mockup preview could not be opened.</p>".into(),
            )
        }
    };
    // Direct navigation stays inert. The client must explicitly enable scripts in its sandbox.
    let document = format!(
        "<!doctype html><meta charset=utf-8>\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{PREVIEW_POLICY}; script-src \
         'unsafe-inline' data:\">{body}"
    );
    let policy = format!("sandbox; script-src 'none'; {PREVIEW_POLICY}");
    (
        status,
        [
            (header::CONTENT_SECURITY_POLICY, policy.as_str()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        Html(document),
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
