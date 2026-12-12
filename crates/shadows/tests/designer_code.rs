use shadows_core::{DesignOrigin, Grants};
#[test]
fn both_designers_can_inspect_neighboring_screens_without_planner_authority() {
    for origin in [DesignOrigin::Linked, DesignOrigin::Standalone] {
        let tools = Grants::designer_tools(origin);
        for tool in [
            "design_screens",
            "design_screen_context",
            "project_files",
            "code_read",
            "code_lsp",
        ] {
            assert!(tools.contains(&tool), "{tool}");
        }
        for tool in ["plan_edit", "task_start", "plan_approve", "project_refresh"] {
            assert!(!tools.contains(&tool));
        }
    }
}
