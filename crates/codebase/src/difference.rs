//! One job: how one file of a folder differs from a commit, or between two commits.

use std::path::Path;

use crate::git::{Git, GitTrouble, Refusal};
use crate::text_file::{AccessTrouble, FileContent};
use crate::{Codebase, CodebaseError};
use core_projects::ProjectId;

/// The most lines one answer carries, and the most bytes in them.
const MAX_LINES: usize = 2_000;
const MAX_BYTES: usize = 200_000;

/// One file against a commit, whether git was told of the change or not.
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
    /// On neither side, or it is a folder.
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
    /// Its first line before the change, from one; 0 for a new file.
    pub old_start: u32,
    /// Its first line after it, from one; 0 for a deleted file.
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

    /// Every line of a file the commit does not have.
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
    /// `path` of the folder against `commit`; `None` when git has nothing to compare it with.
    async fn since(git: Git, commit: &str, path: &str) -> Result<Option<Self>, Refusal> {
        let repository = git.repository().await?;
        if !git.has(&["rev-parse", "--verify", "-q", commit]).await? {
            return Ok(None);
        }
        if let Some(difference) = Self::read(&git, &[commit], path).await? {
            return Ok(Some(difference));
        }
        // No difference, or no file git knows.
        let object = format!("{commit}:{}{path}", repository.prefix);
        let committed = git.has(&["cat-file", "-e", &object]).await?;
        Ok(committed.then_some(Self::Unchanged))
    }

    /// `path` in one commit against the same path in another.
    async fn between(git: Git, from: &str, to: &str, path: &str) -> Result<Self, Refusal> {
        let repository = git.repository().await?;
        if let Some(difference) = Self::read(&git, &[from, to], path).await? {
            return Ok(difference);
        }
        let object = format!("{to}:{}{path}", repository.prefix);
        Ok(match git.has(&["cat-file", "-e", &object]).await? {
            true => Self::Unchanged,
            false => Self::Missing,
        })
    }

    /// What `git diff` says of `path` between `sides`; `None` when it says nothing.
    async fn read(git: &Git, sides: &[&str], path: &str) -> Result<Option<Self>, Refusal> {
        let mut args = vec![
            "diff",
            "--numstat",
            "--patch",
            "--unified=3",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
        ];
        args.extend(sides);
        args.extend(["--", path]);
        let mut patch = Patch::of(path);
        git.each(&args, b'\n', |line| {
            patch.take(&String::from_utf8_lossy(line))
        })
        .await?;
        Ok((patch.binary || patch.counts.is_some()).then(|| patch.into()))
    }
}

impl From<Refusal> for FileDifference {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NoRepository => Self::NoRepository,
            Refusal::Trouble(reason, message) => Self::Unread { reason, message },
        }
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
        let dir = self.edited_folder(project).await?;
        self.difference_since(project, &dir, "HEAD", path).await
    }

    /// The same for the file at `path` of any folder of `project` an owner in Core names,
    /// against `commit`.
    pub async fn difference_since(
        &self,
        project: &ProjectId,
        folder: &Path,
        commit: &str,
        path: &str,
    ) -> Result<FileDifference, CodebaseError> {
        let path = Codebase::person_path(path)?;
        let opened = {
            let dir = folder.to_path_buf();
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
        let since = match self.git_on_files(project, folder).await {
            Ok(git) => FileDifference::since(git, commit, &file.path).await,
            Err(refusal) => Err(refusal),
        };
        Ok(match since {
            Ok(Some(difference)) => difference,
            Ok(None) => match &file.content {
                FileContent::Text { text, .. } => Patch::whole(&file.path, text).into(),
                FileContent::Binary { .. } => FileDifference::Binary,
                _ => FileDifference::Missing,
            },
            Err(refusal) => refusal.into(),
        })
    }

    /// How the file at `path` changed from one commit to another, read in the repository
    /// `folder` is in. Nothing on the disk is read, so the work may be gone from it.
    pub async fn difference_between(
        &self,
        folder: &Path,
        from: &str,
        to: &str,
        path: &str,
    ) -> Result<FileDifference, CodebaseError> {
        let path = Codebase::person_path(path)?;
        if Codebase::secret_path(&path) {
            return Ok(FileDifference::HoldsSecrets);
        }
        let git = self.git(folder).await;
        let read = FileDifference::between(git, from, to, &path).await;
        Ok(read.unwrap_or_else(FileDifference::from))
    }
}
