//! One job: where a project's folder stands in git: its branch, what is under
//! way, and the files not committed.
//!
//! Everything is read from the machine: ahead and behind are counted against
//! the upstream as the last fetch left it, and nothing is fetched here.

use std::path::Path;

use crate::git::{Git, GitTrouble, Refusal};
use crate::{Codebase, CodebaseError};
use core_projects::ProjectId;

/// The most files one answer names; the rest are counted.
const NAMED: usize = 500;

/// Where a project's folder stands in git.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FolderGit {
    /// The project has no folder, or it is not there.
    NoFolder,
    /// The folder is in no git repository.
    NoRepository,
    Repository {
        /// The branch checked out; null when a commit is checked out by itself.
        #[schema(required)]
        branch: Option<String>,
        /// The full id of the commit checked out; null before the first one.
        #[schema(required)]
        commit: Option<String>,
        /// The branch this one follows; null when it follows none.
        #[schema(required)]
        upstream: Option<Upstream>,
        /// The step git waits for the person to finish; null when none is.
        #[schema(required)]
        under_way: Option<UnderWay>,
        /// The project's folder inside its repository, with '/'; null when it is the
        /// repository's own. Only this folder's files are named.
        #[schema(required)]
        subfolder: Option<String>,
        /// The files not committed: those in conflict, then changed ones, then
        /// untracked ones, each by path. At most 500.
        changes: Vec<GitChange>,
        /// How many more there are.
        more: u32,
    },
    /// Git did not answer; the folder may still be a repository.
    Unread { reason: GitTrouble, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct Upstream {
    /// `origin/main`.
    pub name: String,
    /// Commits here that it does not have, as of the last fetch; null when this
    /// machine has no copy of it.
    #[schema(required)]
    pub ahead: Option<u32>,
    /// Commits it has that are not here, as of the last fetch.
    #[schema(required)]
    pub behind: Option<u32>,
}

/// A step begun and not finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnderWay {
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Bisect,
    /// `git am`, applying mailed patches.
    Patches,
}

/// One file not committed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct GitChange {
    /// Relative to the project's folder, with '/'.
    pub path: String,
    pub kind: GitChangeKind,
    /// The name it had, when it was renamed.
    #[schema(required)]
    pub from: Option<String>,
}

/// How a file differs from the last commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GitChangeKind {
    Modified,
    Added,
    Deleted,
    Renamed,
    /// Git was never told of it.
    Untracked,
    /// A merge left it for the person to settle.
    Conflicted,
}

/// The folder's repository: its place in it, and git's own folder.
pub(crate) struct Repository {
    /// `""` at the top, `sub/` below it.
    pub(crate) prefix: String,
    git_folder: String,
}

impl Git {
    /// The repository whose work tree holds the folder.
    pub(crate) async fn repository(&self) -> Result<Repository, Refusal> {
        let args = [
            "rev-parse",
            "--is-inside-work-tree",
            "--absolute-git-dir",
            "--show-prefix",
        ];
        let answer = self.ask(&args).await?;
        let answer = String::from_utf8_lossy(&answer).into_owned();
        let mut lines = answer.lines();
        if lines.next() != Some("true") {
            return Err(Refusal::NoRepository);
        }
        Ok(Repository {
            git_folder: lines.next().unwrap_or_default().to_string(),
            prefix: lines.next().unwrap_or_default().to_string(),
        })
    }
}

impl UnderWay {
    /// What git keeps in its own folder while a step waits. A rebase picks
    /// commits as it goes, so it is asked first.
    fn of(git_folder: &Path) -> Option<Self> {
        let marks = [
            ("rebase-merge", Self::Rebase),
            ("rebase-apply/applying", Self::Patches),
            ("rebase-apply", Self::Rebase),
            ("MERGE_HEAD", Self::Merge),
            ("CHERRY_PICK_HEAD", Self::CherryPick),
            ("REVERT_HEAD", Self::Revert),
            ("BISECT_LOG", Self::Bisect),
        ];
        marks
            .into_iter()
            .find(|(mark, _)| git_folder.join(mark).exists())
            .map(|(_, step)| step)
    }
}

/// What `git status` has said so far.
#[derive(Default)]
struct Reading {
    branch: Option<String>,
    commit: Option<String>,
    upstream: Option<Upstream>,
    conflicts: Named,
    changed: Named,
    untracked: Named,
    /// A rename whose old name is the next record.
    renamed: Option<String>,
}

/// The first files of one group, and how many it has.
#[derive(Default)]
struct Named {
    files: Vec<GitChange>,
    count: usize,
}

impl Named {
    fn add(&mut self, path: String, kind: GitChangeKind, from: Option<String>) {
        self.count += 1;
        if self.files.len() < NAMED {
            self.files.push(GitChange { path, kind, from });
        }
    }
}

impl Reading {
    /// One record of `status --porcelain=v2 -z`, its paths named from the
    /// repository's top; `prefix` is the project's folder there.
    fn take(&mut self, record: &str, prefix: &str) {
        let inside = |path: &str| {
            let path = path.strip_prefix(prefix).unwrap_or(path);
            path.trim_end_matches('/').to_string()
        };
        if let Some(path) = self.renamed.take() {
            let from = Some(inside(record));
            self.changed.add(path, GitChangeKind::Renamed, from);
            return;
        }
        if let Some(header) = record.strip_prefix("# branch.") {
            return self.header(header);
        }
        let after = |fields: usize| record.splitn(fields + 1, ' ').nth(fields).map(inside);
        let state = record.get(2..4).unwrap_or_default();
        match record.as_bytes().first() {
            Some(b'1') => {
                let kind = match state.as_bytes() {
                    [_, b'D'] | [b'D', _] => GitChangeKind::Deleted,
                    [b'A', _] | [_, b'A'] => GitChangeKind::Added,
                    _ => GitChangeKind::Modified,
                };
                if let Some(path) = after(8) {
                    self.changed.add(path, kind, None);
                }
            }
            Some(b'2') => self.renamed = after(9),
            Some(b'u') => {
                if let Some(path) = after(10) {
                    self.conflicts.add(path, GitChangeKind::Conflicted, None);
                }
            }
            Some(b'?') => {
                if let Some(path) = after(1) {
                    self.untracked.add(path, GitChangeKind::Untracked, None);
                }
            }
            _ => {}
        }
    }

    fn header(&mut self, header: &str) {
        let (name, value) = header.split_once(' ').unwrap_or((header, ""));
        match name {
            "oid" if value != "(initial)" => self.commit = Some(value.to_string()),
            "head" if value != "(detached)" => self.branch = Some(value.to_string()),
            "upstream" => {
                self.upstream = Some(Upstream {
                    name: value.to_string(),
                    ahead: None,
                    behind: None,
                });
            }
            "ab" => {
                let mut counts = value
                    .split(' ')
                    .map(|n| n.trim_start_matches(['+', '-']).parse().ok());
                if let Some(upstream) = &mut self.upstream {
                    upstream.ahead = counts.next().flatten();
                    upstream.behind = counts.next().flatten();
                }
            }
            _ => {}
        }
    }
}

impl FolderGit {
    async fn read(git: Git) -> Result<Self, Refusal> {
        let repository = git.repository().await?;
        let mut reading = Reading::default();
        let args = [
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
            "--find-renames",
            "--",
            ".",
        ];
        git.each(&args, 0, |record| {
            reading.take(&String::from_utf8_lossy(record), &repository.prefix);
            true
        })
        .await?;
        let groups = [reading.conflicts, reading.changed, reading.untracked];
        let count: usize = groups.iter().map(|group| group.count).sum();
        let changes: Vec<GitChange> = groups
            .into_iter()
            .flat_map(|group| group.files)
            .take(NAMED)
            .collect();
        let subfolder = repository.prefix.trim_end_matches('/');
        Ok(Self::Repository {
            branch: reading.branch,
            commit: reading.commit,
            upstream: reading.upstream,
            under_way: UnderWay::of(Path::new(&repository.git_folder)),
            subfolder: Some(subfolder.to_string()).filter(|folder| !folder.is_empty()),
            more: (count - changes.len()) as u32,
            changes,
        })
    }
}

impl Codebase {
    /// Where the project's folder stands in git, now. Asking is no use of the
    /// project: a page may ask often.
    pub async fn folder_git(&self, project: &ProjectId) -> Result<FolderGit, CodebaseError> {
        let Some(folder) = self.inner.projects.get(project).await?.directory else {
            return Ok(FolderGit::NoFolder);
        };
        let folder = Path::new(&folder);
        if !Codebase::folder_exists(folder).await {
            return Ok(FolderGit::NoFolder);
        }
        let read = match self.git_on_files(project, folder).await {
            Ok(git) => FolderGit::read(git).await,
            Err(refusal) => Err(refusal),
        };
        Ok(match read {
            Ok(state) => state,
            Err(Refusal::NoRepository) => FolderGit::NoRepository,
            Err(Refusal::Trouble(reason, message)) => FolderGit::Unread { reason, message },
        })
    }
}
