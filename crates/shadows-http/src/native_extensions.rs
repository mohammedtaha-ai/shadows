use super::transport::Transport;
use super::{AppState, Failure, failure::ErrorBody};
use axum::extract::rejection::JsonRejection;
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use shadows_core::NativeDetail;
use shadows_core::{NativeChange, NativeReceipt};

fn invalid(_: JsonRejection) -> Failure {
    CoreError::Refused {
        code: ErrorCode::InvalidCommand,
        message: "Check the native change request.".into(),
    }
    .into()
}

#[utoipa::path(post,path="/api/extensions/native/{cli}/changes",tag="extensions",
    operation_id="change_native",params(("cli"=NativeCli,Path)),request_body=NativeChange,
    responses((status=200,body=NativeReceipt),(status=409,body=ErrorBody),
        (status=422,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn change(
    State(s): State<AppState>,
    Path(cli): Path<NativeCli>,
    body: Result<Json<NativeChange>, JsonRejection>,
) -> Result<Json<NativeReceipt>, Failure> {
    let Json(req) = body.map_err(invalid)?;
    Transport::detached(async move { Ok(Json(s.core.extensions().change_native(cli, req).await?)) })
        .await
}

#[utoipa::path(get,path="/api/extensions/native/{cli}/changes/{command_id}",tag="extensions",
    operation_id="native_receipt",params(("cli"=NativeCli,Path),("command_id"=String,Path)),
    responses((status=200,body=NativeReceipt),(status=404,body=ErrorBody),
        (status=422,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn receipt(
    State(s): State<AppState>,
    Path((cli, id)): Path<(NativeCli, String)>,
) -> Result<Json<NativeReceipt>, Failure> {
    Ok(Json(s.core.extensions().native_receipt(cli, &id).await?))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ReconcileNative {
    command_id: String,
}

#[utoipa::path(post,path="/api/extensions/native/{cli}/changes/{command_id}/reconcile",
    tag="extensions",operation_id="reconcile_native",request_body=ReconcileNative,
    params(("cli"=NativeCli,Path),("command_id"=String,Path)),
    responses((status=200,body=NativeReceipt),(status=409,body=ErrorBody),
        (status=404,body=ErrorBody),(status=422,body=ErrorBody),(status=500,body=ErrorBody)))]
pub(super) async fn reconcile(
    State(s): State<AppState>,
    Path((cli, id)): Path<(NativeCli, String)>,
    body: Result<Json<ReconcileNative>, JsonRejection>,
) -> Result<Json<NativeReceipt>, Failure> {
    let Json(req) = body.map_err(invalid)?;
    Transport::detached(async move {
        Ok(Json(
            s.core
                .extensions()
                .reconcile_native(cli, &id, req.command_id)
                .await?,
        ))
    })
    .await
}
use shadows_core::{CoreError, ErrorCode, NativeCli, NativeFilter, NativePage};

#[utoipa::path(get,path="/api/extensions/native/{cli}/items/{item}",tag="extensions",
    operation_id="native_detail",params(("cli"=NativeCli,Path),("item"=String,Path)),
    responses((status=200,body=NativeDetail),(status=404,body=ErrorBody),
        (status=422,body=ErrorBody)))]
pub(super) async fn detail(
    State(s): State<AppState>,
    Path((cli, key)): Path<(NativeCli, String)>,
) -> Result<Json<NativeDetail>, Failure> {
    Ok(Json(s.core.extensions().native_detail(cli, &key).await?))
}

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
