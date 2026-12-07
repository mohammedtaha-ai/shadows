use std::{fs, path::PathBuf};

use serde_json::{Value, json};
use shadows_agent::{Spent, Tokens, Transcript};

const FROM: i128 = 1_767_225_600_000_000_000;
const SECOND: i128 = 1_000_000_000;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("shadows-transcript-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn claude(&self, lines: &[Value]) -> Transcript {
        let project = self.0.join("projects").join("C--work-rasid");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("session.jsonl"), jsonl(lines)).unwrap();
        Transcript::claude(&self.0, std::path::Path::new(r"C:\work\rasid"), "session")
    }

    fn codex(&self, lines: &[Value]) -> Transcript {
        let project = self.0.join("sessions/2026/01/01");
        fs::create_dir_all(&project).unwrap();
        fs::write(
            project.join("rollout-2026-01-01-session.jsonl"),
            jsonl(lines),
        )
        .unwrap();
        Transcript::codex(&self.0, "session").unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn jsonl(lines: &[Value]) -> String {
    lines
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

fn claude(second: u32, id: &str, output: u64, calls: &[&str]) -> Value {
    let content: Vec<_> = calls
        .iter()
        .map(|id| json!({"type":"tool_use","id":id}))
        .collect();
    json!({
        "timestamp": format!("2026-01-01T00:00:{second:02}Z"), "type":"assistant",
        "message":{"id":id,"content":content,"usage":{
            "input_tokens":2,"output_tokens":output,
            "cache_read_input_tokens":3,"cache_creation_input_tokens":5
        }}
    })
}

fn codex(second: u32, total: u64) -> Value {
    json!({
        "timestamp":format!("2026-01-01T00:00:{second:02}Z"), "type":"event_msg",
        "payload":{"type":"token_count","rate_limits":second,"info":{
            "total_token_usage":{"total_tokens":total},
            "last_token_usage":{"input_tokens":15,"cached_input_tokens":9,"output_tokens":4}
        }}
    })
}

#[test]
fn claude_usage_counts_each_message_once() {
    let f = Fixture::new();
    let t = f.claude(&[
        claude(1, "a", 1, &[]),
        claude(2, "a", 9, &[]),
        claude(3, "b", 4, &[]),
    ]);
    assert_eq!(
        t.spent(FROM, None).tokens,
        Some(Tokens {
            input: 4,
            output: 13,
            cache_read: 6,
            cache_write: 10,
        })
    );
}

#[test]
fn claude_counts_tool_uses() {
    let f = Fixture::new();
    let t = f.claude(&[
        claude(1, "a", 1, &["a", "b"]),
        claude(2, "a", 9, &["b"]),
        claude(3, "b", 4, &["c"]),
    ]);
    assert_eq!(t.spent(FROM, None).tool_calls, Some(3));
}

#[test]
fn codex_usage_adds_last_token_usage_and_splits_cached() {
    let f = Fixture::new();
    let mut second = codex(2, 38);
    second["payload"]["info"]["last_token_usage"]["cache_write_input_tokens"] = json!(7);
    let t = f.codex(&[codex(1, 19), second]);
    assert_eq!(
        t.spent(FROM, None).tokens,
        Some(Tokens {
            input: 12,
            output: 8,
            cache_read: 18,
            cache_write: 7,
        })
    );
}

#[test]
fn codex_counts_calls() {
    let f = Fixture::new();
    let lines: Vec<_> = ["function_call", "custom_tool_call", "function_call_output"]
        .into_iter()
        .map(|kind| {
            json!({
                "timestamp":"2026-01-01T00:00:01Z","type":"response_item","payload":{"type":kind}
            })
        })
        .collect();
    let t = f.codex(&lines);
    assert_eq!(
        t.spent(FROM, None),
        Spent {
            tokens: None,
            tool_calls: Some(2)
        }
    );
}

#[test]
fn codex_counts_a_repeated_total_once() {
    let f = Fixture::new();
    let t = f.codex(&[codex(1, 19), codex(2, 19), codex(3, 38)]);
    assert_eq!(t.spent(FROM, None).tokens.unwrap().output, 8);
}

#[test]
fn codex_a_repeat_at_the_window_edge_is_not_counted() {
    let f = Fixture::new();
    let t = f.codex(&[codex(1, 19), codex(2, 19), codex(3, 38)]);
    assert_eq!(t.spent(FROM + 2 * SECOND, None).tokens.unwrap().output, 4);
}

#[test]
fn a_window_keeps_only_its_lines() {
    let f = Fixture::new();
    let t = f.claude(&[
        claude(1, "a", 1, &[]),
        claude(2, "b", 2, &[]),
        claude(3, "c", 3, &[]),
    ]);
    assert_eq!(
        t.spent(FROM + 2 * SECOND, Some(FROM + 3 * SECOND))
            .tokens
            .unwrap()
            .output,
        2
    );
}

#[test]
fn a_missing_file_is_unknown() {
    let f = Fixture::new();
    assert_eq!(
        Transcript::claude(&f.0, &f.0, "missing").spent(FROM, None),
        Spent {
            tokens: None,
            tool_calls: None
        }
    );
    assert!(Transcript::codex(&f.0, "missing").is_none());
}

#[test]
fn a_line_without_a_timestamp_is_skipped() {
    let f = Fixture::new();
    let mut line = claude(1, "a", 3, &["a"]);
    line["timestamp"] = Value::Null;
    let t = f.claude(&[line]);
    assert_eq!(
        t.spent(FROM, None),
        Spent {
            tokens: None,
            tool_calls: Some(0)
        }
    );
}

#[test]
fn a_broken_line_is_skipped() {
    let f = Fixture::new();
    let t = f.claude(&[]);
    fs::write(
        f.0.join("projects/C--work-rasid/session.jsonl"),
        format!("broken\n{}", claude(1, "a", 3, &[])),
    )
    .unwrap();
    assert_eq!(t.spent(FROM, None).tokens.unwrap().output, 3);
}

#[test]
fn claude_path_encodes_the_folder() {
    let f = Fixture::new();
    let t = f.claude(&[claude(1, "a", 3, &[])]);
    assert_eq!(t.spent(FROM, None).tokens.unwrap().output, 3);
}
