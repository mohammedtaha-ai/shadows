use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use shadows_core::{CoreError, ErrorCode, NativeCli, NativeFilter, NativePage};

#[utoipa::path(get,path="/api/extensions/native/{cli}",tag="extensions",
    operation_id="native_catalog",params(("cli"=NativeCli,Path),NativeFilter),
    responses((status=200,body=NativePage),(status=409,body=ErrorBody),
        (status=422,body=ErrorBody)))]
pub(super) async fn catalog(
    State(s): State<AppState>,
    Path(cli): Path<NativeCli>,
    query: Result<Query<NativeFilter>, QueryRejection>,
) -> Result<Json<NativePage>, Failure> {
    let Query(filter) = query.map_err(|_| CoreError::Refused {
        code: ErrorCode::InvalidCommand,
        message: "Invalid catalog query.".into(),
    })?;
    Ok(Json(s.core.extensions().native_page(cli, filter).await?))
}
