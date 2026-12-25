//! Every integration test of this crate, in one program: a program of its own for each file
//! linked the whole application once per file, and filled the disk. A new file is named here.
//! One file: `cargo test -p shadows --test all <file>::`.
//! `acp_log_safety` and `debug_log` stay apart: each owns its whole process's logging.

#[path = "fixtures/app.rs"]
mod app;
#[path = "fixtures/listening.rs"]
mod listening;
#[path = "fixtures/live.rs"]
mod live;
#[path = "fixtures/native.rs"]
mod native;
#[path = "fixtures/plan.rs"]
mod plan;
#[path = "fixtures/process_directory.rs"]
mod process_directory;
#[path = "fixtures/serve.rs"]
mod serve;
#[path = "fixtures/stream.rs"]
mod stream;

mod agreement_journey;
mod agreement_mcp;
mod agreement_routes;
mod aylul_reading;
mod checks_live;
mod code_file_routes;
mod code_lsp;
mod code_scope;
mod code_servers_routes;
mod code_where_routes;
mod context_record;
mod core_harness;
mod core_turns;
mod cors;
mod cross_plan_mcp;
mod cut_answer;
mod design_handoff;
mod design_routes;
mod design_selection;
mod design_sessions;
mod design_targets;
mod designer_code;
mod desktop_runtime;
mod disconnect;
mod element_mcp;
mod entry_pages;
mod fork;
mod fs_routes;
mod grants;
mod group_routes;
mod harness_choices;
mod harness_config;
mod harness_effort;
mod harness_observation;
mod image_attachments;
mod independent_design;
mod language_servers_live;
mod map_proposal_coverage;
mod mcp_server;
mod mcp_tools;
mod message_queue;
mod multiplex_streams;
mod native_access;
mod native_catalog;
mod native_changes;
mod native_codex_changes;
mod native_extension_flow;
mod native_inventory;
mod openapi;
mod permission_routes;
mod plan_boundaries;
mod plan_grants;
mod plan_in_conversation;
mod plan_map;
mod plan_routes;
mod plan_storage;
mod planner_instructions;
mod planner_live;
mod planner_mcp;
mod planner_runs_live;
mod planner_switches;
mod planner_turn;
mod planning_context;
mod planning_routes;
mod project_assistant_route;
mod project_directory;
mod project_events;
mod project_plans;
mod project_remove;
mod project_state_routes;
mod protocol;
mod remembered_mode;
mod request_deadlines;
mod resync;
mod runs_routes;
mod serve_smoke;
mod shutdown;
mod slash_commands;
mod stream_frames;
mod task_conflict_routes;
mod task_question_mcp;
mod task_questions_live;
mod task_routes;
mod thread_contract;
mod thread_routes;
mod thread_title;
mod tool_call_routes;
mod tool_rules_routes;
mod turn_command;
mod version_route;
mod vision_proposal_ids;
mod work_routes;
mod workspace_mcp;

/// A file nobody names here would never run.
#[test]
fn every_test_file_is_named_here() {
    let named = include_str!("all.rs");
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(folder).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if let Some(name) = name.strip_suffix(".rs")
            && name != "acp_log_safety"
            && name != "debug_log"
            && name != "all"
        {
            assert!(named.contains(&format!("\nmod {name};\n")), "{name}");
        }
    }
}
