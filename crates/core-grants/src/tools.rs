//! The tools each grant kind permits.
use super::{GrantKind, Grants};
/// Only the Planner may show a plan in a person's conversation.
const THREAD_TOOLS: &[&str] = &[
    "vision_approve",
    "map_approve",
    "roadmap_approve",
    "plan_approve",
    "map_propose",
    "roadmap_propose",
    "agreement_list",
    "agreement_get",
    "agreement_start",
    "agreement_edit",
    "agreement_review",
    "workflow_list",
    "workflow_get",
    "task_get",
    "task_context",
    "draft_start",
    "plan_edit",
    "plan_show",
    "vision_propose",
    "decision_propose",
    "decision_list",
    "design_element_put",
    "design_element_delete",
    "design_elements",
    "design_session_offer",
    "design_session_follow_up",
    "design_session_transcript",
    "mockup_list",
    "mockup_file",
    "project_state",
    "code_where",
    "workspace_get",
    "project_files",
    "project_refresh",
    "code_lsp",
    "project_git_init",
    "task_ready",
    "task_runs",
    "task_start",
    "task_start_status",
    "task_executor_set",
    "executor_catalog",
    "task_stop",
    "task_done",
    "task_amend",
    "task_lessons",
    "task_diff",
    "task_file",
    "task_checks",
    "plan_usage",
    "project_recheck",
    "message_agent",
    "person_ask",
    "project_change_note",
];

/// External agents work a project as the Planner does, less plan approval and
/// the tools bound to a person's conversation. They approve their own vision,
/// map and roadmap proposals, and accept their own decisions, only after the
/// person said yes in their own conversation. They alone wait for their plans'
/// attempts with `task_wait`: the Planner is told in its thread.
const PROJECT_TOOLS: [&str; 48] = [
    "vision_approve",
    "map_approve",
    "roadmap_approve",
    "decision_accept",
    "agreement_list",
    "agreement_get",
    "agreement_start",
    "agreement_edit",
    "agreement_review",
    "workflow_list",
    "workflow_get",
    "task_get",
    "task_context",
    "draft_start",
    "plan_edit",
    "code_lsp",
    "workspace_get",
    "vision_propose",
    "map_propose",
    "roadmap_propose",
    "decision_propose",
    "decision_list",
    "design_element_put",
    "design_element_delete",
    "design_elements",
    "project_state",
    "code_where",
    "project_files",
    "project_refresh",
    "task_ready",
    "task_runs",
    "task_start",
    "task_start_status",
    "task_executor_set",
    "executor_catalog",
    "task_stop",
    "task_done",
    "task_amend",
    "task_lessons",
    "task_diff",
    "task_file",
    "task_checks",
    "plan_usage",
    "project_recheck",
    "project_git_init",
    "message_agent",
    "project_change_note",
    "task_wait",
];

/// An executor reads the brief its attempt was given, asks about its task's
/// contract and the code it needs, and reports the commit it made or the
/// contract conflict that stops it. It has no fresh `task_context`, so it
/// never reads a layout its attempt was not given.
const EXECUTOR_TOOLS: [&str; 6] = [
    "task_brief",
    "task_question",
    "code_lsp",
    "task_report",
    "task_conflict",
    "task_mockup_file",
];

impl Grants {
    pub fn designer_tools(origin: core_threads::DesignOrigin) -> &'static [&'static str] {
        match origin {
            core_threads::DesignOrigin::Standalone => &[
                "design_target_suggest",
                "design_screens",
                "design_screen_context",
                "project_files",
                "code_read",
                "code_lsp",
                "mockup_targets",
                "mockup_save",
                "mockup_list",
                "mockup_file",
            ],
            core_threads::DesignOrigin::Linked => Self::tools_for(GrantKind::Designer),
        }
    }

    pub fn tools_for(kind: GrantKind) -> &'static [&'static str] {
        match kind {
            GrantKind::Thread => THREAD_TOOLS,
            GrantKind::Project => &PROJECT_TOOLS,
            GrantKind::Executor => &EXECUTOR_TOOLS,
            GrantKind::Designer => &[
                "design_session_report",
                "design_session_transcript",
                "design_screens",
                "design_screen_context",
                "project_files",
                "code_read",
                "code_lsp",
                "mockup_targets",
                "mockup_save",
                "mockup_list",
                "mockup_file",
            ],
        }
    }
}
