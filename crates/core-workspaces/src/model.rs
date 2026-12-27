//! One job: the workspace types callers meet. No persistence imports.
//!
//! A path in a commit, a conflict or a refusal is relative to the repository's top, with `/`.
//! What `Opened` names is relative to the project's folder, as a task's `writes` are.

use std::path::PathBuf;

use core_db::newtype_id;
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::policy::PolicyRule;

newtype_id! {
    /// One work's own folder and branch.
    WorkspaceId
}

newtype_id! {
    /// One combined result, made aside and waiting to be applied.
    PreparedId
}

impl WorkspaceId {
    /// Reconstructs this owner's identifier from a retained database reference.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

impl PreparedId {
    /// Reconstructs this owner's identifier from a retained database reference.
    pub fn from_recorded(id: String) -> Self {
        Self::from_stored(id)
    }
}

/// A project and the folder the person keeps it in.
#[derive(Debug, Clone)]
pub(crate) struct ProjectFolder {
    pub(crate) id: ProjectId,
    pub(crate) folder: PathBuf,
}

/// Whose work a workspace holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkOwner {
    /// One task of one approved plan version: its Start, its additions, its checks.
    Task {
        workflow_id: String,
        version: i64,
        task: u32,
    },
    /// One conversation.
    Thread { thread_id: String },
}

impl WorkOwner {
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Task { .. } => "task",
            Self::Thread { .. } => "thread",
        }
    }

    pub(crate) fn key(&self) -> String {
        match self {
            Self::Task {
                workflow_id,
                version,
                task,
            } => format!("{workflow_id}/{version}/{task}"),
            Self::Thread { thread_id } => thread_id.clone(),
        }
    }

    pub(crate) fn from_stored(kind: &str, key: &str) -> Option<Self> {
        match kind {
            "thread" => Some(Self::Thread {
                thread_id: key.to_string(),
            }),
            "task" => {
                let mut parts = key.rsplitn(3, '/');
                let task = parts.next()?.parse().ok()?;
                let version = parts.next()?.parse().ok()?;
                Some(Self::Task {
                    workflow_id: parts.next()?.to_string(),
                    version,
                    task,
                })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = WorkState)]
pub enum WorkspaceState {
    /// Its folder is being made. Nobody works in it yet.
    Opening,
    Open,
    /// It has a result, which waits for the person or for their policy.
    Ready,
    Applying,
    Applied,
    Undone,
    Rejected,
    Deleted,
}

impl WorkspaceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Open => "open",
            Self::Ready => "ready",
            Self::Applying => "applying",
            Self::Applied => "applied",
            Self::Undone => "undone",
            Self::Rejected => "rejected",
            Self::Deleted => "deleted",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [
            Self::Opening,
            Self::Open,
            Self::Ready,
            Self::Applying,
            Self::Applied,
            Self::Undone,
            Self::Rejected,
            Self::Deleted,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
    }

    /// Whether the work can still go on in this workspace. An owner has one such at a time.
    pub fn live(self) -> bool {
        matches!(
            self,
            Self::Opening | Self::Open | Self::Ready | Self::Applying
        )
    }
}

/// Why a result waits instead of being in the person's branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = WorkHeld)]
pub enum Held {
    /// The result and the branch, or two results, change the same lines.
    Conflict {
        files: Vec<String>,
    },
    ChecksNotPassed {
        /// Every check that did not pass, those of the next two lists among them.
        checks: Vec<String>,
        /// The ones that could not run.
        #[serde(default)]
        #[schema(required)]
        not_run: Vec<String>,
        /// The ones that ended well and judged nothing.
        #[serde(default)]
        #[schema(required)]
        proved_nothing: Vec<String>,
    },
    /// Its checks run now on the combined files. It waits for them, not for the person.
    Checking,
    NoChecks,
    /// The person has uncommitted work in files the result changes.
    YourEdits {
        files: Vec<String>,
    },
    /// Another program holds these files open.
    FilesInUse {
        files: Vec<String>,
    },
    Policy {
        rule: PolicyRule,
    },
    /// The person's branch moved while the checks ran, so they stand behind files that are not
    /// what it would become. Accepting it again checks it on the branch as it is.
    BranchMoved,
    /// The person has a merge of their own unfinished in the project's folder. It waits until
    /// they finish it or give it up.
    MergeUnderWay,
    Failed {
        message: String,
    },
}

/// A result the person accepted although checks did not pass on it. It stays so for good.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = WorkAcceptedOver)]
pub struct AcceptedOver {
    /// The checks that did not pass on the combined files.
    pub checks: Vec<String>,
    pub reason: String,
    pub at: String,
}

/// The person's own word that a work they took over is ready. The task's done mark is another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = WorkMadeReady)]
pub struct MadeReady {
    /// Their line on what they did; empty when they wrote none.
    pub words: String,
    pub at: String,
}

/// A work the person made ready, and what of its folder is not in the result.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = WorkReady)]
pub struct Readied {
    pub work: Workspace,
    /// The files and folders Git ignores in the work's folder: they are not taken.
    pub not_taken: Vec<String>,
}

/// The person's branch in a work that changed the same lines: one commit that holds both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = WorkBroughtIn)]
pub struct BroughtIn {
    /// The work's last commit before that: its own version of every file.
    pub own: String,
    /// The person's commit, with the results the work stands on. The work begins there since.
    pub theirs: String,
    pub commit: String,
    /// The files that came to hold both versions, with Git's marks between them.
    pub both: Vec<String>,
    /// The files Git could not write both versions into: they hold the person's.
    pub taken: Vec<String>,
    /// A commit offered as the work's result since then had no mark of it left.
    #[serde(default)]
    #[schema(required)]
    pub settled: bool,
}

/// What a deleted workspace held that was nowhere else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = WorkDeleted)]
pub struct Deleted {
    /// Files with uncommitted work.
    pub files: u32,
    /// Commits the person's branch does not have.
    pub commits: u32,
    /// Where both are kept, in the project's own repository; none when there was nothing to keep.
    #[schema(required)]
    pub kept_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = Work)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub project_id: ProjectId,
    /// The project's workspaces are numbered in the order they were made.
    pub number: i64,
    pub owner: WorkOwner,
    /// The project's folder inside the workspace: where the work's sessions, tools and checks run.
    pub folder: String,
    /// The project's place in its repository: empty at the top, else `sub/`.
    pub prefix: String,
    pub branch: String,
    /// The commit the work started from.
    pub base: String,
    #[schema(required)]
    pub result: Option<String>,
    /// The result's files as one id. A check that passed on this tree holds for a prepared
    /// commit with the same one.
    #[schema(required)]
    pub result_tree: Option<String>,
    pub stands_on: Vec<WorkspaceId>,
    pub state: WorkspaceState,
    #[schema(required)]
    pub reason: Option<Held>,
    /// The commit that holds the result in the person's branch.
    #[schema(required)]
    pub applied_commit: Option<String>,
    /// Checks did not pass on it, and the person accepted it all the same.
    #[schema(required)]
    pub accepted_over: Option<AcceptedOver>,
    /// In the person's hands since then; null while an agent has it, and again once one goes on
    /// in it.
    #[schema(required)]
    pub taken_over_at: Option<String>,
    /// The person made the result ready themselves; null for one an agent reported.
    #[schema(required)]
    pub made_ready: Option<MadeReady>,
    /// The last time the person's branch was brought into the work, over a conflict. Until it is
    /// settled, the files it names wait in the folder for whoever goes on there.
    #[schema(required)]
    pub brought_in: Option<BroughtIn>,
    #[schema(required)]
    pub deleted: Option<Deleted>,
    pub created_at: String,
    pub updated_at: String,
    /// The top of the folder Shadows made.
    #[serde(skip)]
    pub(crate) top: String,
    #[serde(skip)]
    pub(crate) repository: String,
    #[serde(skip)]
    pub(crate) project_top: String,
    #[serde(skip)]
    pub(crate) deleting: bool,
    /// What a deleted one was before.
    #[serde(skip)]
    pub(crate) ended_as: Option<WorkspaceState>,
}

impl Workspace {
    /// Whether the person's branch took the result and still has it, whatever became of the
    /// folder.
    pub fn in_branch(&self) -> bool {
        let state = match self.state {
            WorkspaceState::Deleted => self.ended_as,
            state => Some(state),
        };
        state == Some(WorkspaceState::Applied)
    }
}

/// A workspace ready for its agent, and what is not in it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Opened {
    pub workspace: Workspace,
    /// Files with uncommitted work in the person's folder: the agent sees them as they were
    /// committed, or not at all.
    pub unseen: Vec<String>,
    /// Files and folders Git ignores in the person's folder and that were not copied.
    pub missing: Vec<String>,
    /// Submodules: their folders are empty here.
    pub submodules: Vec<String>,
}

/// Files of the project that a new work would not have as they are in the person's folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CannotCarry {
    /// The person's changes to them are in no commit.
    pub unsaved: Vec<String>,
    /// Git ignores them, so a change to one in a work never reaches the person.
    pub ignored: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FileChange {
    Added,
    Modified,
    Deleted,
}

/// A changed file. A rename is two of them: the old name deleted and the new one added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = WorkFile)]
pub struct ChangedFile {
    pub path: String,
    pub change: FileChange,
    /// Lines added and removed; none for a file Git finds binary.
    #[schema(required)]
    pub added: Option<u32>,
    #[schema(required)]
    pub removed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = WorkWriter)]
pub enum Writer {
    Agent { name: String },
    Person,
    Unknown,
}

/// A file a work changed, with everyone who wrote in it, the earliest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = WorkWrittenFile)]
pub struct WrittenFile {
    #[serde(flatten)]
    pub file: ChangedFile,
    pub writers: Vec<Writer>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = WorkCommit)]
pub struct WorkspaceCommit {
    pub commit: String,
    pub subject: String,
    pub at: String,
    pub writer: Writer,
}

/// What a work changed, against its base.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = WorkChanges)]
pub struct WorkspaceChanges {
    /// Committed on the work's branch.
    pub files: Vec<WrittenFile>,
    /// Oldest first.
    pub commits: Vec<WorkspaceCommit>,
    /// The commits Shadows brought the person's branch in with. They are nobody's change.
    #[serde(skip)]
    pub brought_in: Vec<String>,
    /// Written on the work's branch after its result, and so not in it.
    pub left_out: Vec<String>,
    /// Not committed yet.
    pub uncommitted: Vec<String>,
    /// What deleting the workspace would not keep: files Git ignores, and repositories somebody
    /// made inside it.
    pub not_kept: Vec<String>,
    /// Opaque confirmation for this work's current ignored paths and file metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loss_review: Option<String>,
}

/// Results combined with the person's branch, aside. Nothing of the person's has moved.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[schema(as = PreparedWorks)]
pub struct Prepared {
    pub id: PreparedId,
    pub project_id: ProjectId,
    pub branch: String,
    /// The commit the person's branch was at.
    pub head: String,
    pub commit: String,
    /// The combined files as one id, to compare with `Workspace::result_tree`.
    pub tree: String,
    /// Every work that comes with it, in the order they are applied.
    pub takes: Vec<WorkspaceId>,
    /// What the person's folder will see changed.
    pub files: Vec<ChangedFile>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = PreparingWorks)]
pub enum Preparing {
    Ready {
        prepared: Prepared,
    },
    /// `work` cannot be combined with the branch, or with the works taken before it.
    Conflict {
        work: WorkspaceId,
        files: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = WorksApplied)]
pub enum ApplyOutcome {
    Applied {
        commit: String,
        works: Vec<WorkspaceId>,
    },
    Held {
        reason: Held,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = WorkUndone)]
pub enum UndoOutcome {
    /// The commit that took it back; none when the branch had nothing left of it.
    Undone {
        #[schema(required)]
        commit: Option<String>,
    },
    Held {
        reason: Held,
    },
}

/// What a start found half done.
#[derive(Debug, Clone, Default)]
pub struct Recovered {
    /// Steps that had happened and are now recorded, or were finished.
    pub finished: Vec<WorkspaceId>,
    /// Steps that were taken back.
    pub taken_back: Vec<WorkspaceId>,
    /// Works still half done, with why: a repository on a drive that is not there, say.
    pub failed: Vec<(WorkspaceId, String)>,
}
