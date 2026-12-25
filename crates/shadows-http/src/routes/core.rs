//! Core's route groups.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::AppState;

#[inline(never)]
pub(super) fn native(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::native_extensions::catalog))
        .routes(routes!(crate::native_extensions::detail))
        .routes(routes!(crate::native_extensions::change))
        .routes(routes!(crate::native_extensions::receipt))
        .routes(routes!(crate::native_extensions::reconcile))
        .routes(routes!(
            crate::native_extensions::access,
            crate::native_extensions::set_access
        ))
}

#[inline(never)]
pub(super) fn speech(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    let audio = OpenApiRouter::new()
        .routes(routes!(crate::speech::transcribe_speech))
        .layer(axum::extract::DefaultBodyLimit::max(
            shadows_core::MAX_AUDIO_BYTES + 65536,
        ));
    table
        .merge(audio)
        .routes(routes!(crate::speech::speak_text))
        .routes(routes!(crate::speech::speech_state))
        .routes(routes!(crate::speech::save_speech_provider))
        .routes(routes!(
            crate::speech::set_speech_key,
            crate::speech::remove_speech_key
        ))
        .routes(routes!(crate::speech::test_speech_provider))
        .routes(routes!(crate::speech::choose_speech))
}

/// The person's editor. A save carries a whole file, whose text JSON may write at twice its size.
fn editor() -> OpenApiRouter<AppState> {
    let room = 2 * shadows_core::MAX_FILE_BYTES as usize + 65536;
    OpenApiRouter::new()
        .routes(routes!(crate::code_file::file, crate::code_file::save_file))
        .routes(routes!(crate::code_file::difference))
        .routes(routes!(crate::code_file::folder_git))
        .layer(axum::extract::DefaultBodyLimit::max(room))
}

#[inline(never)]
pub(super) fn attachments(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::attachments::upload))
        .routes(routes!(crate::attachments::read))
        .layer(axum::extract::DefaultBodyLimit::max(
            shadows_core::MAX_IMAGE_BYTES + 65536,
        ))
}

#[inline(never)]
pub(super) fn design(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(
            crate::project::list_projects,
            crate::project::create_project
        ))
        .routes(routes!(crate::design::vision))
        .routes(routes!(crate::design::vision_proposals))
        .routes(routes!(crate::design::map_proposals))
        .routes(routes!(crate::design::approve_map_proposal))
        .routes(routes!(crate::design::decline_map_proposal))
        .routes(routes!(crate::roadmap::roadmap_proposals))
        .routes(routes!(crate::roadmap::approve_roadmap_proposal))
        .routes(routes!(crate::roadmap::decline_roadmap_proposal))
        .routes(routes!(crate::design::approve_vision_proposal))
        .routes(routes!(crate::design::decline_vision_proposal))
        .routes(routes!(crate::design::waiting))
        .routes(routes!(crate::design::decisions))
        .routes(routes!(crate::analysis::analysis))
        .routes(routes!(crate::analysis::approve))
        .routes(routes!(
            crate::analysis::identity,
            crate::analysis::save_identity
        ))
        .routes(routes!(crate::analysis::theme_css))
        .routes(routes!(crate::design::accept_decision))
        .routes(routes!(crate::design::decline_decision))
        .routes(routes!(crate::project_state::state))
        .routes(routes!(crate::project_state::board))
        .routes(routes!(crate::project_state::elements))
        .routes(routes!(crate::project_state::galaxy))
        .routes(routes!(crate::project_state::standing))
        .routes(routes!(crate::project_state::recent))
        .routes(routes!(crate::code_record::code_where))
        .routes(routes!(crate::code_record::symbols))
        .routes(routes!(crate::code_record::outline))
        .routes(routes!(crate::design::element_revisions))
        .routes(routes!(crate::mockups::list))
        .routes(routes!(crate::mockups::revision))
        .routes(routes!(crate::mockups::approve))
        .routes(routes!(crate::mockups::handoff))
}

#[inline(never)]
pub(super) fn workspace(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::standards::list_structures))
        .routes(routes!(crate::standards::get_structure))
        .routes(routes!(
            crate::standards::project_structure,
            crate::standards::choose_structure
        ))
        .routes(routes!(crate::standards::structure_options))
        .routes(routes!(crate::standards::grant_exception))
        .routes(routes!(crate::standards::withdraw_exception))
        .routes(routes!(crate::standards::get_standards))
        .routes(routes!(crate::standards::save_standards_additions))
        .routes(routes!(crate::design::get_stage))
        .routes(routes!(crate::design::parts))
        .routes(routes!(crate::design::outcomes))
        .routes(routes!(crate::plan_design::outcome))
        .routes(routes!(crate::plan_design::part))
        .routes(routes!(crate::plan_design::edit))
        .routes(routes!(crate::agreements::list, crate::agreements::start))
        .routes(routes!(crate::agreements::get, crate::agreements::edit))
        .routes(routes!(crate::agreements::review))
        .routes(routes!(crate::agreements::agree))
        .routes(routes!(crate::agreements::bindings))
}

#[inline(never)]
pub(super) fn environment(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::environment::get, crate::environment::save))
        .routes(routes!(crate::environment::suggestion))
        .routes(routes!(crate::environment::write_file))
        .routes(routes!(
            crate::environment::set_secret,
            crate::environment::remove_secret
        ))
        .routes(routes!(crate::environment::start))
        .routes(routes!(crate::environment::stop))
        .routes(routes!(crate::environment::output))
        .routes(routes!(crate::terminals::list, crate::terminals::open))
        .routes(routes!(crate::terminals::close))
        .routes(routes!(crate::terminals::socket))
        .routes(routes!(crate::add_ons::list))
        .routes(routes!(crate::add_ons::set))
}

#[inline(never)]
pub(super) fn conversation(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(
            crate::project::update_project,
            crate::project::remove_project
        ))
        .routes(routes!(
            crate::project::list_threads,
            crate::project::create_thread
        ))
        .routes(routes!(crate::project::start_design_session))
        .routes(routes!(crate::project::conversation_roles))
        .routes(routes!(crate::project::design_targets))
        .routes(routes!(crate::planner_switches::extensions))
        .routes(routes!(crate::planner_switches::set_extension))
        .routes(routes!(crate::planner_switches::set_claude_md))
        .routes(routes!(crate::planner_switches::set_agent_tools))
        .routes(routes!(
            crate::planner_switches::repository_settings,
            crate::planner_switches::accept_repository_settings
        ))
        .routes(routes!(crate::planner_switches::designer_extensions))
        .routes(routes!(crate::planner_switches::set_designer_extension))
        .routes(routes!(crate::conversation::list_entries))
        .routes(routes!(crate::conversation::said))
        .routes(routes!(crate::entry_pages::entry_page))
        .routes(routes!(crate::entry_pages::projected_entry))
        .routes(routes!(crate::conversation::list_operations))
        .routes(routes!(crate::conversation::start_turn))
        .routes(routes!(crate::conversation::stop_turn))
        .routes(routes!(crate::queue::queue, crate::queue::queued))
        .routes(routes!(crate::queue::unqueue))
        .routes(routes!(crate::queue::send_now))
}

#[inline(never)]
pub(super) fn session(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::harness::list_harnesses))
        .routes(routes!(crate::harness::catalog))
        .routes(routes!(crate::harness::account))
        .routes(routes!(crate::harness::standing_permissions))
        .routes(routes!(crate::harness::withdraw_permission))
        .routes(routes!(
            crate::harness::waiting_permissions,
            crate::harness::answer_permission
        ))
        .routes(routes!(crate::harness::open_session))
        .routes(routes!(crate::harness::stop_task))
        .routes(routes!(crate::harness::change_model))
        .routes(routes!(crate::harness::change_effort))
        .routes(routes!(crate::harness::change_mode))
        .routes(routes!(
            crate::thread::get_thread,
            crate::thread::update_thread,
            crate::thread::remove_thread
        ))
        .routes(routes!(crate::thread::fork_thread))
        .routes(routes!(crate::thread::set_design_targets))
        .routes(routes!(crate::thread::dismiss_suggestion))
        .routes(routes!(crate::thread::answer_question))
        .routes(routes!(crate::tool_calls::thread_tool_call))
        .routes(routes!(
            crate::planning_context::get_anchor,
            crate::planning_context::set_anchor
        ))
        .routes(routes!(crate::planning_context::context))
        .routes(routes!(crate::planning_context::resend))
}

#[inline(never)]
pub(super) fn plans(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::workflow::list_plans))
        .routes(routes!(crate::workflow::plan_map))
        .routes(routes!(crate::workflow::get_plan))
        .routes(routes!(crate::workflow::approve_plan))
        .routes(routes!(crate::workflow::set_tier))
        .routes(routes!(crate::workflow::get_plan_versions))
        .routes(routes!(crate::workflow::archive_plan))
        .routes(routes!(crate::workflow::unarchive_plan))
}

#[inline(never)]
pub(super) fn runs(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::runs::project_executions))
        .routes(routes!(crate::lessons::lessons))
        .routes(routes!(
            crate::lessons::correct_lesson,
            crate::lessons::remove_lesson
        ))
        .routes(routes!(crate::runs::task))
        .routes(routes!(crate::runs::proof))
        .routes(routes!(crate::runs::care))
        .routes(routes!(crate::runs::progress))
        .routes(routes!(crate::runs::plan_usage))
        .routes(routes!(crate::runs::set_executor))
        .routes(routes!(crate::runs::attempts, crate::runs::start))
        .routes(routes!(crate::runs::propose_split, crate::runs::split))
        .routes(routes!(crate::runs::unsplit))
        .routes(routes!(crate::runs::close_split))
        .routes(routes!(crate::runs::mark_done))
        .routes(routes!(crate::runs::recheck, crate::runs::last_recheck))
        .routes(routes!(crate::runs::recheck_rows))
        .routes(routes!(crate::runs::recheck_output))
        .routes(routes!(crate::runs::stop))
        .routes(routes!(crate::runs::put_back))
        .routes(routes!(crate::runs::changes))
        .routes(routes!(crate::runs::diff))
        .routes(routes!(crate::runs::brief))
        .routes(routes!(crate::runs::conflict))
        .routes(routes!(crate::runs::checks))
        .routes(routes!(crate::runs::file))
        .routes(routes!(crate::tool_calls::attempt_tool_call))
        .routes(routes!(
            crate::grants::list_grants,
            crate::grants::issue_grant
        ))
        .routes(routes!(
            crate::grants::update_grant_projects,
            crate::grants::revoke_grant
        ))
        .routes(routes!(crate::external_wait::task_wait))
        .routes(routes!(
            crate::instructions::get_instructions,
            crate::instructions::save_instructions
        ))
        .routes(routes!(
            crate::instructions::get_designer_instructions,
            crate::instructions::save_designer_instructions
        ))
}

#[inline(never)]
pub(super) fn works(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::works::list))
        .routes(routes!(crate::works::get, crate::works::delete))
        .routes(routes!(crate::works::changes))
        .routes(routes!(crate::works::difference))
        .routes(routes!(crate::works::prepare))
        .routes(routes!(crate::works::discard))
        .routes(routes!(crate::works::accept))
        .routes(routes!(crate::works::combined_checks))
        .routes(routes!(crate::works::send_back))
        .routes(routes!(crate::works::take_over))
        .routes(routes!(crate::works::ready))
        .routes(routes!(crate::works::undo))
        .routes(routes!(crate::works::reject))
        .routes(routes!(
            crate::work_modes::modes,
            crate::work_modes::set_mode
        ))
        .routes(routes!(crate::work_modes::set_policy))
        .routes(routes!(crate::work_modes::set_copies))
        .routes(routes!(crate::work_modes::grant_direct))
        .routes(routes!(crate::work_modes::withdraw))
}

#[inline(never)]
pub(super) fn code(table: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    table
        .routes(routes!(crate::code::status))
        .routes(routes!(crate::code::files))
        .routes(routes!(crate::code::refresh))
        .merge(editor())
        .routes(routes!(crate::code::links))
        .routes(routes!(crate::code::put_link, crate::code::remove_link))
        .routes(routes!(crate::code::servers))
        .routes(routes!(crate::code::post_server))
        .routes(routes!(crate::code::put_server_off))
        .routes(routes!(crate::code::remove_server))
        .routes(routes!(crate::streams::open))
        .routes(routes!(crate::streams::replace))
        .routes(routes!(crate::sse::subscribe))
        .routes(routes!(crate::sse::subscribe_project))
        .routes(routes!(crate::fs::list_dirs, crate::fs::create_dir))
        .routes(routes!(crate::openapi::serve))
        .routes(routes!(crate::version::version))
}
