//! Reading a CLI's local session transcript.
mod tool_call;

use std::fs::{self, DirEntry};
use std::path::{Path, PathBuf};

pub use tool_call::ToolCallDetail;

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
