//! AYLUL's route groups.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::AppState;

#[inline(never)]
pub(super) fn configuration(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::runtime::identity))
        .routes(routes!(crate::runtime::desktop_browser))
        .routes(routes!(
            crate::aylul_person::person,
            crate::aylul_person::update_person
        ))
        .routes(routes!(crate::aylul_providers::provider_presets))
        .routes(routes!(crate::aylul_usage::usage))
        .routes(routes!(
            crate::aylul_extensions::library,
            crate::aylul_extensions::import
        ))
        .routes(routes!(crate::aylul_extensions::add_mcp))
        .routes(routes!(crate::aylul_extensions::update_mcp))
        .route(
            "/api/aylul/extensions/mcp/{id}",
            axum::routing::delete(crate::aylul_extensions::remove_mcp),
        )
        .routes(routes!(crate::aylul_extensions::remove))
        .routes(routes!(
            crate::aylul_extensions::trial,
            crate::aylul_extensions::try_item
        ))
        .routes(routes!(crate::aylul_extensions::agent))
        .routes(routes!(crate::aylul_extensions::toggle))
        .routes(routes!(crate::aylul_extensions::tools))
        .routes(routes!(crate::aylul_extensions::tool_rules))
}

#[inline(never)]
pub(super) fn agents(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::aylul_providers::test_provider))
        .routes(routes!(crate::aylul_providers::test_saved_provider))
        .routes(routes!(
            crate::aylul_providers::providers,
            crate::aylul_providers::create_provider
        ))
        .routes(routes!(
            crate::aylul_agents::update_provider,
            crate::aylul_agents::delete_provider
        ))
        .routes(routes!(
            crate::aylul_providers::set_key,
            crate::aylul_providers::remove_key
        ))
        .routes(routes!(
            crate::aylul_agents::agents,
            crate::aylul_agents::create_agent
        ))
        .routes(routes!(crate::aylul_agents::agent_template))
        .routes(routes!(
            crate::aylul_agents::update_agent,
            crate::harness::delete_agent
        ))
        .routes(routes!(crate::aylul_threads::threads))
        .routes(routes!(crate::groups::list, crate::groups::create))
        .routes(routes!(crate::groups::get))
        .routes(routes!(crate::groups::messages, crate::groups::send))
        .routes(routes!(crate::aylul_env::list))
        .routes(routes!(crate::aylul_env::set, crate::aylul_env::remove))
        .routes(routes!(
            crate::aylul_reading::projects,
            crate::aylul_reading::choose_projects
        ))
        .routes(routes!(crate::aylul_reading::told))
        .routes(routes!(crate::aylul_reading::memory))
        .routes(routes!(crate::aylul_reading::correct_note))
        .routes(routes!(crate::aylul_reading::forget_note))
}
