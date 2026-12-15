use std::{fs, path::Path, path::PathBuf};

use serde_json::json;
use shadows_agent::{ToolCallDetail, Transcript};

const CAP: usize = 256 * 1024;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("shadows-tool-call-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn claude(&self, text: &str) -> Transcript {
        let project = self.0.join("projects").join("C--work-rasid");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("session.jsonl"), text).unwrap();
        Transcript::claude(&self.0, Path::new(r"C:\work\rasid"), "session")
    }

    fn codex(&self, text: &str) -> Transcript {
        let day = self.0.join("sessions/2026/12/13");
        fs::create_dir_all(&day).unwrap();
        fs::write(day.join("rollout-2026-12-13-session.jsonl"), text).unwrap();
        Transcript::codex(&self.0, "session").unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/tool_call/{name}")),
    )
    .unwrap()
}

fn detail(input: &str, output: &str) -> Option<ToolCallDetail> {
    Some(ToolCallDetail {
        input: Some(input.into()),
        output: Some(output.into()),
        input_truncated: false,
        output_truncated: false,
    })
}

#[test]
fn claude_command_is_its_text_and_the_first_lines_win() {
    let root = Fixture::new();
    let transcript = root.claude(&fixture("claude.jsonl"));
    assert_eq!(
        transcript.tool_call("toolu_bash"),
        detail(
            "docker compose config --quiet; echo \"exit $?\"",
            "exit 0\nok"
        )
    );
}

#[test]
fn claude_other_input_is_pretty_json_and_text_blocks_join() {
    let root = Fixture::new();
    let transcript = root.claude(&fixture("claude.jsonl"));
    let input =
        serde_json::to_string_pretty(&json!({"workflow_id": "wf-1", "summary": true})).unwrap();
    assert_eq!(
        transcript.tool_call("toolu_mcp"),
        detail(&input, "{\"id\":\"wf-1\"}\nsecond part")
    );
}

#[test]
fn codex_command_shows_the_parsed_command_and_the_first_completion_wins() {
    let root = Fixture::new();
    let transcript = root.codex(&fixture("codex.jsonl"));
    assert_eq!(
        transcript.tool_call("exec-command"),
        detail(
            "docker compose config --quiet",
            "unknown flag: --env-file\n"
        )
    );
    assert_eq!(
        transcript.tool_call("exec-raw"),
        detail("bash -lc ls", "a\nb\n")
    );
}

#[test]
fn codex_mcp_call_has_pretty_arguments_and_joined_result_text() {
    let root = Fixture::new();
    let transcript = root.codex(&fixture("codex.jsonl"));
    let input =
        serde_json::to_string_pretty(&json!({"workflow_id": "wf-1", "summary": true})).unwrap();
    assert_eq!(
        transcript.tool_call("exec-mcp"),
        detail(&input, "{\"id\":\"wf-1\"}\nsecond part")
    );
}

#[test]
fn a_missing_id_or_file_is_none() {
    let root = Fixture::new();
    assert_eq!(
        root.claude(&fixture("claude.jsonl"))
            .tool_call("toolu_none"),
        None
    );
    assert_eq!(
        root.codex(&fixture("codex.jsonl")).tool_call("exec-none"),
        None
    );
    let missing = Transcript::claude(&root.0, Path::new(r"C:\nowhere"), "session");
    assert_eq!(missing.tool_call("toolu_bash"), None);
}

#[test]
fn a_long_output_is_cut_on_a_character_boundary_and_flagged() {
    let root = Fixture::new();
    // Three-byte characters make the cap fall inside one.
    let long = "\u{20ac}".repeat(100 * 1024);
    let lines = [
        json!({"type":"assistant","message":{"content":[
            {"type":"tool_use","id":"toolu_long","name":"Bash","input":{"command":"yes"}}]}}),
        json!({"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"toolu_long","content": long}]}}),
    ]
    .map(|line| line.to_string())
    .join("\n");
    let read = root.claude(&lines).tool_call("toolu_long").unwrap();
    let output = read.output.unwrap();
    assert!(read.output_truncated);
    assert!(!read.input_truncated);
    assert!(output.len() <= CAP && output.len() > CAP - 3);
    assert!(long.starts_with(&output));
}
