//! One tool call's input and output, read back from a CLI's local transcript.
use std::fs::File;
use std::io::{BufRead, BufReader};

use serde_json::Value;

use super::{Transcript, TranscriptKind};

/// Each field is held to this many bytes so one large result cannot fill a response.
const CAP: usize = 256 * 1024;

/// What a tool call ran and what it returned, as the CLI recorded them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallDetail {
    pub input: Option<String>,
    pub output: Option<String>,
    pub input_truncated: bool,
    pub output_truncated: bool,
}

impl Transcript {
    /// The call whose transcript id is `id`. A transcript repeats lines, so
    /// the first input and the first output found are the call's own. A
    /// missing file or id is `None`; a line that does not parse is skipped.
    pub fn tool_call(&self, id: &str) -> Option<ToolCallDetail> {
        let file = File::open(&self.path).ok()?;
        let mut input: Option<String> = None;
        let mut output: Option<String> = None;
        let mut found = false;
        for line in BufReader::new(file).lines() {
            let Ok(line) = line else { continue };
            // Most lines are other calls' or messages': skip them before parsing.
            if !line.contains(id) {
                continue;
            }
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let (seen_input, seen_output) = match self.kind {
                TranscriptKind::Claude => claude_line(&value, id),
                TranscriptKind::Codex => codex_line(&value, id),
            };
            found |= seen_input.is_some() || seen_output.is_some();
            if input.is_none() {
                input = seen_input.flatten();
            }
            if output.is_none() {
                output = seen_output.flatten();
            }
            if input.is_some() && output.is_some() {
                break;
            }
        }
        if !found {
            return None;
        }
        let (input, input_truncated) = capped(input);
        let (output, output_truncated) = capped(output);
        Some(ToolCallDetail {
            input,
            output,
            input_truncated,
            output_truncated,
        })
    }
}

/// `Some` when the line holds that half of the call, carrying its text if any.
type Halves = (Option<Option<String>>, Option<Option<String>>);

fn claude_line(value: &Value, id: &str) -> Halves {
    let mut halves: Halves = (None, None);
    let Some(content) = value["message"]["content"].as_array() else {
        return halves;
    };
    for block in content {
        if block["type"] == "tool_use" && block["id"] == id {
            halves.0.get_or_insert_with(|| input_text(&block["input"]));
        } else if block["type"] == "tool_result" && block["tool_use_id"] == id {
            halves
                .1
                .get_or_insert_with(|| content_text(&block["content"]));
        }
    }
    halves
}

fn codex_line(value: &Value, id: &str) -> Halves {
    let item = &value["payload"]["item"];
    if value["type"] != "event_msg" || value["payload"]["type"] != "item_completed" {
        return (None, None);
    }
    if item["id"] != id {
        return (None, None);
    }
    match item["type"].as_str() {
        Some("CommandExecution") => {
            let parsed = item["parsed_cmd"][0]["cmd"].as_str().map(str::to_owned);
            let command = parsed.or_else(|| match &item["command"] {
                Value::String(text) => Some(text.clone()),
                Value::Array(argv) => Some(
                    argv.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
                _ => None,
            });
            let output = item["aggregated_output"].as_str().map(str::to_owned);
            (Some(command), Some(output))
        }
        Some("McpToolCall") => (
            Some(input_text(&item["arguments"])),
            Some(content_text(&item["result"]["content"])),
        ),
        _ => (None, None),
    }
}

/// A shell command is shown as the text it ran; any other input as pretty JSON.
fn input_text(input: &Value) -> Option<String> {
    match input {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        Value::Object(fields) => match fields.get("command") {
            Some(Value::String(command)) => Some(command.clone()),
            _ => serde_json::to_string_pretty(input).ok(),
        },
        other => serde_json::to_string_pretty(other).ok(),
    }
}

/// A result is a string or a list of blocks; its text blocks are joined.
fn content_text(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(blocks) => {
            let texts: Vec<&str> = blocks
                .iter()
                .filter(|block| block["type"] == "text")
                .filter_map(|block| block["text"].as_str())
                .collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        }
        _ => None,
    }
}

fn capped(text: Option<String>) -> (Option<String>, bool) {
    match text {
        Some(mut text) if text.len() > CAP => {
            let mut end = CAP;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
            (Some(text), true)
        }
        other => (other, false),
    }
}
