//! Every integration test of this crate, in one program: a program of its own for each file
//! linked the whole application once per file, and filled the disk. A new file is named here.
//! One file: `cargo test -p shadows-core --test all <file>::`.

#[path = "fixtures/cross_plan.rs"]
mod cross_plan;

mod acp_connection;
mod agreement_bindings;
mod agreement_lifecycle;
mod agreement_review;
mod agreement_validation;
mod app_fixture;
mod attempt_briefs;
mod aylul_extensions;
mod aylul_profiles;
mod aylul_session;
mod aylul_usage;
mod code_index;
mod code_servers;
mod code_snapshot;
mod code_where;
mod codex_session;
mod cross_plan_links;
mod cross_plan_resolution;
mod cross_plan_views;
mod declined_proposals;
mod design_decisions;
mod design_elements;
mod design_outcomes;
mod design_parts;
mod design_vision;
mod executor_commits;
mod executor_session;
mod external_approvals;
mod external_author;
mod external_runs;
mod harness_catalog;
mod harness_schema;
mod invocation_standards;
mod native_claude;
mod native_codex;
mod operation_lifecycle;
mod opened_in_mid_answer;
mod operation_listing;
mod person_questions;
mod phase_dependencies;
mod planner_changes;
mod planner_isolation;
mod planner_permissions;
mod project_assistant;
mod project_contract;
mod project_state_next;
mod project_usage;
mod ready_groups;
mod recovery;
mod run_admission;
mod runs_attempts;
mod sessions;
mod standing;
mod task_conflicts;
mod task_context;
mod task_contract;
mod task_questions;
mod thread_session;
mod waiting;
mod withdrawn_proposals;

/// A file nobody names here would never run.
#[test]
fn every_test_file_is_named_here() {
    let named = include_str!("all.rs");
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(folder).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if let Some(name) = name.strip_suffix(".rs")
            && name != "all"
        {
            assert!(named.contains(&format!("\nmod {name};\n")), "{name}");
        }
    }
}
