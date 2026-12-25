//! One job: how one file of the folder differs from the last commit.

use crate::git::{Git, GitTrouble, Refusal};
use crate::text_file::{AccessTrouble, FileContent};
use crate::{Codebase, CodebaseError};
use core_projects::ProjectId;

/// The most lines one answer carries, and the most bytes in them.
const MAX_LINES: usize = 2_000;
const MAX_BYTES: usize = 200_000;

/// One file against the last commit, whether git was told of the change or not.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FileDifference {
    Changed {
        added: u32,
        removed: u32,
        hunks: Vec<FileHunk>,
        /// Lines past the bound were left out; `added` and `removed` count them.
        cut: bool,
    },
    Unchanged,
    Binary,
    OtherEncoding,
    TooLarge,
    HoldsSecrets,
    /// Neither in the folder nor in the last commit, or it is a folder.
    Missing,
    NoRepository,
    /// The file is there and could not be read.
    Unreadable {
        reason: AccessTrouble,
        message: String,
    },
    /// Git did not answer.
    Unread {
        reason: GitTrouble,
        message: String,
    },
}

/// A run of changed lines with the lines around them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct FileHunk {
    pub path: String,
    /// Its first line in the last commit, from one; 0 for a new file.
    pub old_start: u32,
    /// Its first line in the folder, from one; 0 for a deleted file.
    pub new_start: u32,
    pub lines: Vec<HunkLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct HunkLine {
    pub op: HunkOp,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HunkOp {
    Context,
    Add,
    Remove,
}

/// The hunks read so far, within the bounds.
#[derive(Default)]
struct Patch {
    path: String,
    /// Lines added and removed; none before the first line, or for a binary file.
    counts: Option<(u32, u32)>,
    binary: bool,
    hunks: Vec<FileHunk>,
    lines: usize,
    bytes: usize,
    cut: bool,
}

impl Patch {
    fn of(path: &str) -> Self {
        Self {
            path: path.to_string(),
            ..Self::default()
        }
    }

    /// One line of `git diff --numstat --patch` on one file: the counts, then
    /// the patch. Answers false when the rest is not wanted.
    fn take(&mut self, line: &str) -> bool {
        if self.counts.is_none() {
            let mut counts = line.split('\t').map(|n| n.parse().ok());
            match (counts.next().flatten(), counts.next().flatten()) {
                (Some(added), Some(removed)) => self.counts = Some((added, removed)),
                _ => self.binary = true,
            }
            return !self.binary;
        }
        if let Some(header) = line.strip_prefix("@@ -") {
            let start = |range: Option<&str>| {
                range
                    .and_then(|range| range.trim_start_matches('+').split(',').next())
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0)
            };
            let mut ranges = header.split(' ');
            self.hunks.push(FileHunk {
                path: self.path.clone(),
                old_start: start(ranges.next()),
                new_start: start(ranges.next()),
                lines: Vec::new(),
            });
            return true;
        }
        let op = match line.as_bytes().first() {
            Some(b' ') => HunkOp::Context,
            Some(b'+') => HunkOp::Add,
            Some(b'-') => HunkOp::Remove,
            _ => return true,
        };
        self.add(op, &line[1..])
    }

    /// Adds a line to the last hunk; false once a bound is reached. A line
    /// before the first hunk names the file and is dropped.
    fn add(&mut self, op: HunkOp, text: &str) -> bool {
        let Some(hunk) = self.hunks.last_mut() else {
            return true;
        };
        if self.lines == MAX_LINES || self.bytes + text.len() > MAX_BYTES {
            self.cut = true;
            return false;
        }
        self.lines += 1;
        self.bytes += text.len();
        hunk.lines.push(HunkLine {
            op,
            text: text.trim_end_matches('\r').to_string(),
        });
        true
    }

    /// Every line of a file the last commit does not have.
    fn whole(path: &str, text: &str) -> Self {
        let mut patch = Self::of(path);
        patch.counts = Some((text.lines().count() as u32, 0));
        patch.hunks.push(FileHunk {
            path: path.to_string(),
            old_start: 0,
            new_start: 1,
            lines: Vec::new(),
        });
        for line in text.lines() {
            if !patch.add(HunkOp::Add, line) {
                break;
            }
        }
        patch
    }
}

impl From<Patch> for FileDifference {
    fn from(patch: Patch) -> Self {
        let Some((added, removed)) = patch.counts else {
            return Self::Binary;
        };
        Self::Changed {
            added,
            removed,
            hunks: patch.hunks,
            cut: patch.cut,
        }
    }
}

impl FileDifference {
    /// `path` of the folder against the last commit; `None` when git has nothing
    /// to compare it with.
    async fn read(git: Git, path: &str) -> Result<Option<Self>, Refusal> {
        let repository = git.repository().await?;
        if !git.has(&["rev-parse", "--verify", "-q", "HEAD"]).await? {
            return Ok(None);
        }
        let args = [
            "diff",
            "--numstat",
            "--patch",
            "--unified=3",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "HEAD",
            "--",
            path,
        ];
        let mut patch = Patch::of(path);
        git.each(&args, b'\n', |line| {
            patch.take(&String::from_utf8_lossy(line))
        })
        .await?;
        if patch.binary || patch.counts.is_some() {
            return Ok(Some(patch.into()));
        }
        // No difference, or no file git knows.
        let object = format!("HEAD:{}{path}", repository.prefix);
        let committed = git.has(&["cat-file", "-e", &object]).await?;
        Ok(committed.then_some(Self::Unchanged))
    }
}

impl Codebase {
    /// How the file at `path` differs from the last commit. A path a person
    /// may not open is refused as `file` refuses it.
    pub async fn file_difference(
        &self,
        project: &ProjectId,
        path: &str,
    ) -> Result<FileDifference, CodebaseError> {
        let path = Codebase::person_path(path)?;
        let dir = self.edited_folder(project).await?;
        let opened = {
            let dir = dir.clone();
            tokio::task::spawn_blocking(move || Codebase::open(&dir, &path))
        };
        let file = opened.await.map_err(Codebase::stopped)??.file;
        // What is in the folder decides what may be shown; git shows no more.
        match &file.content {
            FileContent::HoldsSecrets => return Ok(FileDifference::HoldsSecrets),
            FileContent::TooLarge { .. } => return Ok(FileDifference::TooLarge),
            FileContent::OtherEncoding { .. } => return Ok(FileDifference::OtherEncoding),
            FileContent::Folder => return Ok(FileDifference::Missing),
            FileContent::Unreadable { reason, message } => {
                return Ok(FileDifference::Unreadable {
                    reason: *reason,
                    message: message.clone(),
                });
            }
            FileContent::Text { .. } | FileContent::Binary { .. } | FileContent::Missing => {}
        }
        Ok(
            match FileDifference::read(self.git(&dir).await, &file.path).await {
                Ok(Some(difference)) => difference,
                Ok(None) => match &file.content {
                    FileContent::Text { text, .. } => Patch::whole(&file.path, text).into(),
                    FileContent::Binary { .. } => FileDifference::Binary,
                    _ => FileDifference::Missing,
                },
                Err(Refusal::NoRepository) => FileDifference::NoRepository,
                Err(Refusal::Trouble(reason, message)) => {
                    FileDifference::Unread { reason, message }
                }
            },
        )
    }
}
