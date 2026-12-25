//! One job: the folder and branch each work gets of its own, and how its result reaches the
//! person's branch — the `Workspaces` service.
//!
//! The person's branch moves only forward, to a commit made aside. Their uncommitted files are
//! never written over, and nothing here pushes, changes their Git settings or prints a file's
//! content.
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use codebase::Codebase;
use core_db::Storage;
use core_projects::{ProjectId, Projects};
use tokio::sync::OwnedMutexGuard;

mod apply;
mod bring_in;
mod changes;
mod checkout;
mod delete;
mod error;
mod folder;
mod git;
mod keep;
mod line_ends;
mod marks;
mod model;
mod open;
mod paths;
mod policy;
mod prepare;
mod recover;
mod reject;
mod seam;
mod settings;
mod store;
mod take_over;
mod undo;
mod without;

pub use apply::Despite;
pub use error::WorkspacesError;
pub use model::{
    AcceptedOver, ApplyOutcome, BroughtIn, CannotCarry, ChangedFile, Deleted, FileChange, Held,
    MadeReady, Opened, Prepared, PreparedId, Preparing, Readied, Recovered, UndoOutcome, WorkOwner,
    Workspace, WorkspaceChanges, WorkspaceCommit, WorkspaceId, WorkspaceState, Writer, WrittenFile,
};
pub use policy::{CheckEnd, CheckFact, Facts, Judged, Judgment, Policy, PolicyRule, SavedPolicy};
#[cfg(feature = "test-support")]
pub use seam::{Pause, Step};
pub use settings::{
    AgentRole, DirectGrant, DirectRequest, Effective, GrantId, Mode, ModeScope, RoleMode, SetFor,
    Stricter, WorkModes,
};
pub use without::{AskedBack, Loan, STANDS_IN, StaysIn, Without};

use git::Git;
use model::ProjectFolder;
use seam::Seam;
use store::Store;
use without::Lent;

#[derive(Clone)]
pub struct Workspaces {
    inner: Arc<Inner>,
}

struct Inner {
    store: Store,
    projects: Projects,
    code: Codebase,
    /// Where every work's folder is made, outside the projects.
    root: PathBuf,
    /// An empty folder every Git call is given for its hooks.
    no_hooks: PathBuf,
    /// One lock for each repository: what moves its branches or folders goes one by one.
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The folders a run has now.
    lent: Mutex<HashMap<WorkspaceId, Arc<Lent>>>,
    seam: Seam,
}

/// The beginning of an id, for names a person reads and paths that must stay short.
fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

impl Workspaces {
    /// `root` is Shadows' own folder for this; it is made when it is first needed.
    pub fn new(storage: Arc<Storage>, projects: Projects, code: Codebase, root: PathBuf) -> Self {
        let root = std::path::absolute(&root).unwrap_or(root);
        Self {
            inner: Arc::new(Inner {
                store: Store::new(storage),
                projects,
                code,
                no_hooks: root.join("no-hooks"),
                root,
                locks: Mutex::default(),
                lent: Mutex::default(),
                seam: Default::default(),
            }),
        }
    }

    /// The newest workspace of an owner; the one still going on when there is one.
    pub async fn find(&self, owner: &WorkOwner) -> Result<Option<Workspace>, WorkspacesError> {
        let mut found = self.inner.store.of_owner(owner).await?;
        let live = found.iter().position(|work| work.state.live());
        Ok((!found.is_empty()).then(|| found.swap_remove(live.unwrap_or(0))))
    }

    pub async fn get(&self, id: &WorkspaceId) -> Result<Workspace, WorkspacesError> {
        self.inner.store.get(id).await
    }

    /// A project's workspaces, the oldest first.
    pub async fn list(&self, project: &ProjectId) -> Result<Vec<Workspace>, WorkspacesError> {
        self.inner.projects.get(project).await?;
        self.inner.store.of_project(project).await
    }

    /// The works of every project that wait for the person: those with a result, and those that
    /// Shadows stopped half way, which carry the reason. One whose checks run now waits for them.
    pub async fn waiting(&self) -> Result<Vec<Workspace>, WorkspacesError> {
        self.inner.store.waiting().await
    }

    /// The folder an owner's work is in. None only when it never had one of its own: a folder
    /// that is gone, or not made yet, is an error, so that nobody takes the person's instead.
    pub async fn folder_of(&self, owner: &WorkOwner) -> Result<Option<PathBuf>, WorkspacesError> {
        let Some(work) = self.find(owner).await? else {
            return Ok(None);
        };
        if work.state == WorkspaceState::Opening {
            let works = vec![work.id];
            return Err(WorkspacesError::NotReady { works });
        }
        if !Self::has_folder(&work) {
            return Err(WorkspacesError::FolderGone(work.folder));
        }
        Ok(Some(PathBuf::from(work.folder)))
    }

    /// Refused while the Git settings of `folder`, a checkout of the project, name programs the
    /// person has not accepted: asked before Git looks at a file there or writes one.
    pub async fn git_may_run(
        &self,
        project: &ProjectId,
        folder: &Path,
    ) -> Result<(), WorkspacesError> {
        Ok(self.git(project, folder).accepted().await?)
    }

    /// Holds the next operation that comes to `step` there, until the pause lets it go.
    #[cfg(feature = "test-support")]
    pub fn hold_at(&self, step: Step) -> Pause {
        self.inner.seam.hold(step)
    }

    /// A project with the folder the person keeps it in.
    async fn project(&self, id: &ProjectId) -> Result<ProjectFolder, WorkspacesError> {
        let folder = self.inner.projects.get(id).await?.directory;
        let none = || WorkspacesError::Invalid("the project has no folder".into());
        Ok(ProjectFolder {
            id: id.clone(),
            folder: folder.map(PathBuf::from).ok_or_else(none)?,
        })
    }

    fn git(&self, project: &ProjectId, folder: impl AsRef<Path>) -> Git {
        // Git runs no hook from a folder that is not there either; making it is a courtesy.
        let _ = std::fs::create_dir_all(&self.inner.no_hooks);
        let trust = self.inner.store.trust(project);
        Git::at(folder.as_ref(), &self.inner.no_hooks, trust)
    }

    async fn lock(&self, repository: &str) -> OwnedMutexGuard<()> {
        let lock = {
            let mut locks = self.inner.locks.lock().unwrap_or_else(|e| e.into_inner());
            locks.entry(repository.to_string()).or_default().clone()
        };
        lock.lock_owned().await
    }

    /// Runs an operation to its end even when whoever asked for it is gone: a request that is
    /// dropped never leaves one half done.
    async fn whole<T: Send + 'static>(
        work: impl Future<Output = Result<T, WorkspacesError>> + Send + 'static,
    ) -> Result<T, WorkspacesError> {
        match tokio::spawn(work).await {
            Ok(done) => done,
            Err(error) => match error.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                Err(_) => Err(WorkspacesError::Git("Shadows is stopping".into())),
            },
        }
    }
}
