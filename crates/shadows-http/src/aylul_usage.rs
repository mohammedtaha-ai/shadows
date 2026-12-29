//! Usage service HTTP translation.
use super::{AppState, Failure, failure::ErrorBody};
use axum::{
    Json,
    extract::{Query, State},
};

#[derive(serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(super) struct UsagePeriod {
    from: String,
    to: String,
    /// The IANA name of the zone whose midnights part the days; UTC when absent.
    time_zone: Option<String>,
}

#[utoipa::path(get, path="/api/aylul/usage", tag="aylul", params(UsagePeriod),
    responses((status=200,body=shadows_core::UsageReport),(status=400,body=ErrorBody),
        (status=500,body=ErrorBody)))]
pub(super) async fn usage(
    State(s): State<AppState>,
    Query(q): Query<UsagePeriod>,
) -> Result<Json<shadows_core::UsageReport>, Failure> {
    let usage = s.core.usage();
    let report = usage.usage(&q.from, &q.to, q.time_zone.as_deref());
    Ok(Json(report.await?))
}
