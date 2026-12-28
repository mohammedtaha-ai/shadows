//! Reading a CLI's local session transcript.
mod tool_call;

use std::collections::{HashMap, HashSet};
use std::fs::{self, DirEntry, File};
use std::io::{BufRead, BufReader};
use std::ops::AddAssign;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use utoipa::ToSchema;

use crate::codex::{CodexTally, Counts};
pub use tool_call::ToolCallDetail;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct Spent {
    #[schema(required)]
    pub tokens: Option<Tokens>,
    #[schema(required)]
    pub tool_calls: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl AddAssign for Tokens {
    fn add_assign(&mut self, other: Self) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
    }
}

pub enum TranscriptKind {
    Claude,
    Codex,
}

pub struct Transcript {
    kind: TranscriptKind,
    path: PathBuf,
}

impl Transcript {
    pub fn claude(config_dir: &Path, cwd: &Path, session: &str) -> Self {
        let path = if session_name(session) {
            let project: String = cwd
                .to_string_lossy()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            config_dir
                .join("projects")
                .join(project)
                .join(format!("{session}.jsonl"))
        } else {
            PathBuf::new()
        };
        Self {
            kind: TranscriptKind::Claude,
            path,
        }
    }

    /// Whether the CLI wrote it.
    pub fn exists(&self) -> bool {
        self.path.is_file()
    }

    pub fn codex(home: &Path, session: &str) -> Option<Self> {
        if !session_name(session) {
            return None;
        }
        let suffix = format!("-{session}.jsonl");
        let mut years: Vec<_> = dated_dirs(&home.join("sessions"), 4).collect();
        years.sort_unstable_by_key(|year| std::cmp::Reverse(year.file_name()));
        for year in years {
            for month in dated_dirs(&year.path(), 2) {
                for day in dated_dirs(&month.path(), 2) {
                    let found = entries(&day.path()).find(|file| {
                        file.file_type().is_ok_and(|kind| kind.is_file())
                            && file
                                .file_name()
                                .to_str()
                                .is_some_and(|name| name.ends_with(&suffix))
                    });
                    if let Some(file) = found {
                        return Some(Self {
                            kind: TranscriptKind::Codex,
                            path: file.path(),
                        });
                    }
                }
            }
        }
        None
    }

    /// Reads one half-open window of UTC nanoseconds. An unreadable file has
    /// unknown usage. Each line is consumed independently of the others.
    pub fn spent(&self, from: i128, to: Option<i128>) -> Spent {
        let Ok(file) = File::open(&self.path) else {
            return Spent::default();
        };
        let mut claude = ClaudeTally::default();
        let mut codex = CodexTally::default();
        let mut codex_calls = 0_u32;
        for line in BufReader::new(file).lines() {
            let line = match line {
                Ok(line) => line,
                Err(error) if error.kind() == std::io::ErrorKind::InvalidData => continue,
                Err(_) => return Spent::default(),
            };
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(at) = value["timestamp"]
                .as_str()
                .and_then(|s| OffsetDateTime::parse(s, &Rfc3339).ok())
                .map(OffsetDateTime::unix_timestamp_nanos)
            else {
                continue;
            };
            if to.is_some_and(|to| at >= to) {
                continue;
            }
            let in_window = at >= from;
            match self.kind {
                TranscriptKind::Claude if in_window => claude.record(&value),
                TranscriptKind::Codex => {
                    codex_line(&mut codex, &value, in_window);
                    if in_window
                        && value["type"] == "response_item"
                        && value["payload"]["type"]
                            .as_str()
                            .is_some_and(|s| s.ends_with("_call"))
                    {
                        codex_calls = codex_calls.saturating_add(1);
                    }
                }
                TranscriptKind::Claude => {}
            }
        }
        match self.kind {
            TranscriptKind::Claude => claude.spent(),
            TranscriptKind::Codex => Spent {
                tokens: codex.sum.map(|sum| Tokens {
                    input: sum.input.saturating_sub(sum.cache_read),
                    output: sum.output,
                    cache_read: sum.cache_read,
                    cache_write: sum.cache_write,
                }),
                tool_calls: Some(codex_calls),
            },
        }
    }
}

fn session_name(session: &str) -> bool {
    !session.is_empty()
        && session
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn entries(path: &Path) -> impl Iterator<Item = DirEntry> {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
}

fn dated_dirs(path: &Path, width: usize) -> impl Iterator<Item = DirEntry> {
    entries(path).filter(move |entry| {
        entry.file_type().is_ok_and(|kind| kind.is_dir())
            && entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.len() == width && name.bytes().all(|b| b.is_ascii_digit()))
    })
}

#[derive(Default)]
struct ClaudeTally {
    messages: HashMap<String, Tokens>,
    calls: HashSet<String>,
}

impl ClaudeTally {
    fn record(&mut self, value: &Value) {
        if value["type"] != "assistant" {
            return;
        }
        let message = &value["message"];
        let usage = &message["usage"];
        if let (Some(id), Some(input), Some(output)) = (
            message["id"].as_str(),
            usage["input_tokens"].as_u64(),
            usage["output_tokens"].as_u64(),
        ) {
            self.messages.insert(
                id.into(),
                Tokens {
                    input,
                    output,
                    cache_read: usage["cache_read_input_tokens"].as_u64().unwrap_or(0),
                    cache_write: usage["cache_creation_input_tokens"].as_u64().unwrap_or(0),
                },
            );
        }
        if let Some(content) = message["content"].as_array() {
            self.calls.extend(content.iter().filter_map(|item| {
                (item["type"] == "tool_use")
                    .then(|| item["id"].as_str())
                    .flatten()
                    .map(str::to_owned)
            }));
        }
    }

    fn spent(self) -> Spent {
        let tokens = (!self.messages.is_empty()).then(|| {
            self.messages
                .into_values()
                .fold(Tokens::default(), |mut sum, tokens| {
                    sum += tokens;
                    sum
                })
        });
        Spent {
            tokens,
            tool_calls: Some(u32::try_from(self.calls.len()).unwrap_or(u32::MAX)),
        }
    }
}

fn codex_line(tally: &mut CodexTally, value: &Value, in_window: bool) {
    let payload = &value["payload"];
    if value["type"] != "event_msg" || payload["type"] != "token_count" {
        return;
    }
    let info = &payload["info"];
    let last = &info["last_token_usage"];
    if let (Some(total), Some(input), Some(cache_read), Some(output)) = (
        info["total_token_usage"]["total_tokens"].as_u64(),
        last["input_tokens"].as_u64(),
        last["cached_input_tokens"].as_u64(),
        last["output_tokens"].as_u64(),
    ) {
        if in_window {
            tally.add(
                total,
                Counts {
                    input,
                    output,
                    cache_read,
                    cache_write: last["cache_write_input_tokens"].as_u64().unwrap_or(0),
                    total: 0,
                },
            );
        } else {
            tally.observe(total);
        }
    }
}
