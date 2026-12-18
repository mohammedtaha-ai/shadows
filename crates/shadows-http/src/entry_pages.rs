//! Bounded entry reads. The Threads owner validates the requested range.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use shadows_core::{EntryPage, EntryWindow, ThreadEntry, ThreadEntryId, ThreadId, ThreadsError};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in=Query)]
pub(super) struct Window {
    before: Option<i64>,
    after: Option<i64>,
    around: Option<i64>,
    limit: Option<u16>,
}

/// Up to `limit` entries in ascending ordinal, from one read snapshot.
#[utoipa::path(
    get,
    path = "/api/threads/{id}/entries/page",
    tag = "threads",
    params(("id" = ThreadId, Path), Window),
    responses(
        (status = 200, body = EntryPage),
        (status = 400, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody),
    )
)]
pub(super) async fn entry_page(
    State(s): State<AppState>,
    Path(thread): Path<ThreadId>,
    q: Result<Query<Window>, QueryRejection>,
) -> Result<Json<EntryPage>, Failure> {
    let Query(w) = q.map_err(|_| Failure::invalid_window())?;
    let result = s
        .core
        .threads()
        .entry_page(
            &thread,
            EntryWindow {
                before: w.before,
                after: w.after,
                around: w.around,
                limit: w.limit,
            },
        )
        .await;
    match result {
        Ok(page) => Ok(Json(page)),
        Err(ThreadsError::InvalidCommand(_)) => Err(Failure::invalid_window()),
        Err(error) => Err(error.into()),
    }
}

/// One entry of this thread, projected as the array route projects it.
#[utoipa::path(
    get,
    path = "/api/threads/{id}/entries/{entry_id}",
    tag = "threads",
    params(("id" = ThreadId, Path), ("entry_id" = ThreadEntryId, Path)),
    responses(
        (status = 200, body = ThreadEntry),
        (status = 400, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 500, body = ErrorBody),
    )
)]
pub(super) async fn projected_entry(
    State(s): State<AppState>,
    Path((thread, id)): Path<(ThreadId, ThreadEntryId)>,
) -> Result<Json<ThreadEntry>, Failure> {
    Ok(Json(s.core.threads().projected_entry(&thread, &id).await?))
}
