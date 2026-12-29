//! The order route groups mount in.
//!
//! The route table is also the OpenAPI document's paths: a route exists here
//! or not at all, so the document cannot list a route the router lacks or miss
//! one it has. Each `routes!` groups the methods of one path.
//!
//! The table is built one group at a time: a debug build keeps every `routes!`
//! temporary of a function alive in that function's frame, and one chain for
//! the whole table needs most of a megabyte of stack, which is all a Windows
//! main thread has.

mod aylul;
mod core;

use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

/// Attachments come first: their `DefaultBodyLimit` layer covers only the
/// routes added before it.
pub(super) fn build() -> OpenApiRouter<AppState> {
    let table = core::attachments(OpenApiRouter::with_openapi(crate::openapi::base()));
    let table = core::speech(table);
    let table = aylul::configuration(table);
    let table = core::native(table);
    let table = aylul::agents(table);
    let table = core::design(table);
    let table = core::workspace(table);
    let table = core::environment(table);
    let table = core::intake(table);
    let table = core::conversation(table);
    let table = core::session(table);
    let table = core::plans(table);
    let table = core::runs(table);
    core::code(table)
}
