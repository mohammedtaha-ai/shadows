//! A person's repository in a temporary folder, and the service beside it.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use codebase::Codebase;
use core_db::Storage;
use core_projects::{Project, Projects};
use core_workspaces::{
    ApplyOutcome, Opened, Prepared, Preparing, WorkOwner, Workspace, WorkspaceId, Workspaces,
    WorkspacesError,
};
use tempfile::TempDir;

/// Runs Git as the person would, with an identity of the test's own and nobody's settings.
pub fn try_git(folder: &Path, args: &[&str]) -> Result<String, String> {
    let nobody = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", nobody)
        .env("GIT_AUTHOR_NAME", "Test Person")
        .env("GIT_AUTHOR_EMAIL", "person@test.invalid")
        .env("GIT_COMMITTER_NAME", "Test Person")
        .env("GIT_COMMITTER_EMAIL", "person@test.invalid")
        .output()
        .unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_string();
    match output.status.success() {
        true => Ok(text(&output.stdout)),
        false => Err(text(&output.stderr)),
    }
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    try_git(folder, args).unwrap_or_else(|error| panic!("git {args:?}: {error}"))
}

pub fn write(folder: &Path, path: &str, text: &str) {
    let at = folder.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

pub fn read(folder: &Path, path: &str) -> String {
    std::fs::read_to_string(folder.join(path)).unwrap()
}

pub fn exists(folder: &Path, path: &str) -> bool {
    std::fs::symlink_metadata(folder.join(path)).is_ok()
}

/// Every file below `folder` but Git's own, with its bytes, and every folder.
pub fn files(folder: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(top: &Path, folder: &Path, found: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().unwrap() == ".git" {
                continue;
            }
            let name = path.strip_prefix(top).unwrap().to_string_lossy();
            let name = name.replace('\\', "/");
            match path.is_dir() {
                true => {
                    found.insert(name, None);
                    walk(top, &path, found);
                }
                false => {
                    found.insert(name, Some(std::fs::read(&path).unwrap()));
                }
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(folder, folder, &mut found);
    found
}

/// All that is the person's: their files, branch, index and settings.
#[derive(Debug, PartialEq)]
pub struct Theirs {
    files: BTreeMap<String, Option<Vec<u8>>>,
    head: Option<String>,
    branch: Option<String>,
    status: String,
    index: String,
    config: Vec<u8>,
}

pub fn theirs(top: &Path) -> Theirs {
    let config = git(
        top,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "config",
        ],
    );
    Theirs {
        files: files(top),
        head: try_git(top, &["rev-parse", "HEAD"]).ok(),
        branch: try_git(top, &["symbolic-ref", "HEAD"]).ok(),
        status: git(top, &["status", "--porcelain", "--ignored", "-uall"]),
        index: git(top, &["ls-files", "-s"]),
        config: std::fs::read(config).unwrap(),
    }
}

pub struct World {
    pub tmp: TempDir,
    pub storage: Arc<Storage>,
    pub workspaces: Workspaces,
    pub project: Project,
    /// The top of the person's checkout.
    pub top: PathBuf,
}

/// An empty repository with the test's identity in its own settings, and no change of line ends,
/// so that files compare byte by byte.
pub fn init(top: &Path) {
    std::fs::create_dir_all(top).unwrap();
    git(top, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "Test Person"),
        ("user.email", "person@test.invalid"),
        ("core.autocrlf", "false"),
        ("commit.gpgsign", "false"),
    ] {
        git(top, &["config", key, value]);
    }
}

pub fn commit_all(folder: &Path, message: &str) -> String {
    git(folder, &["add", "-A"]);
    git(folder, &["commit", "-q", "-m", message]);
    git(folder, &["rev-parse", "HEAD"])
}

pub fn thread(name: &str) -> WorkOwner {
    let thread_id = name.to_string();
    WorkOwner::Thread { thread_id }
}

pub fn command() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl World {
    /// A repository with a few files in its first commit, open as a project.
    pub async fn new() -> Self {
        Self::with("repo", "", |top| {
            write(top, ".gitignore", "*.log\n.env\ntarget/\n");
            for name in ["a.txt", "m.txt", "z.txt", "src/lib.rs"] {
                write(top, name, &format!("{name} one\n{name} two\n"));
            }
            write(top, "old/gone.txt", "to be removed\n");
            commit_all(top, "first");
        })
        .await
    }

    /// A repository at `name`, filled by `fill`, with the project in its folder `below`.
    pub async fn with(name: &str, below: &str, fill: impl FnOnce(&Path)) -> Self {
        let tmp = TempDir::new().unwrap();
        let top = dunce::canonicalize(tmp.path()).unwrap().join(name);
        init(&top);
        fill(&top);
        Self::open(tmp, top, below).await
    }

    /// The service over a folder that is already there.
    pub async fn open(tmp: TempDir, top: PathBuf, below: &str) -> Self {
        let storage = Storage::open(&tmp.path().join("test.db")).await.unwrap();
        let storage = Arc::new(storage);
        let folder = top.join(below);
        std::fs::create_dir_all(&folder).unwrap();
        let project = Projects::new(storage.clone())
            .create(command(), "demo", "Demo", folder.to_str().unwrap())
            .await
            .unwrap();
        let root = tmp.path().join("ws");
        Self {
            workspaces: Self::service(&storage, root),
            project,
            tmp,
            storage,
            top,
        }
    }

    /// The service with its folders below `root`.
    pub fn service(storage: &Arc<Storage>, root: PathBuf) -> Workspaces {
        let projects = Projects::new(storage.clone());
        let code = Codebase::new(storage.clone(), projects.clone());
        Workspaces::new(storage.clone(), projects, code, root)
    }

    pub fn root(&self) -> PathBuf {
        dunce::canonicalize(self.tmp.path()).unwrap().join("ws")
    }

    /// The service as a new start finds it: the same rows and folders, nothing in memory.
    pub fn restarted(&self) -> Workspaces {
        Self::service(&self.storage, self.tmp.path().join("ws"))
    }

    pub async fn open_work(
        &self,
        name: &str,
        stands_on: &[WorkspaceId],
    ) -> Result<Opened, WorkspacesError> {
        let owner = thread(name);
        self.workspaces
            .open(&self.project.id, &owner, stands_on)
            .await
    }

    pub async fn work(&self, name: &str, stands_on: &[WorkspaceId]) -> Workspace {
        self.open_work(name, stands_on).await.unwrap().workspace
    }

    /// A work that wrote `texts` and has its result.
    pub async fn done(
        &self,
        name: &str,
        stands_on: &[WorkspaceId],
        texts: &[(&str, &str)],
    ) -> Workspace {
        let work = self.work(name, stands_on).await;
        for (path, text) in texts {
            write(Path::new(&work.folder), path, text);
        }
        self.finished(&work).await
    }

    /// Commits what is in the work's folder as its agent's, and sends it as the result.
    pub async fn finished(&self, work: &Workspace) -> Workspace {
        let service = &self.workspaces;
        service.keep_agent_work(&work.id, "Codex").await.unwrap();
        let result = git(Path::new(&work.folder), &["rev-parse", "HEAD"]);
        service.send_ready(&work.id, &result).await.unwrap()
    }

    pub async fn preparing(&self, works: &[&Workspace]) -> Preparing {
        let ids: Vec<_> = works.iter().map(|work| work.id.clone()).collect();
        self.workspaces
            .prepare(&self.project.id, &ids)
            .await
            .unwrap()
    }

    pub async fn prepared(&self, works: &[&Workspace]) -> Prepared {
        match self.preparing(works).await {
            Preparing::Ready { prepared } => prepared,
            conflict => panic!("{conflict:?}"),
        }
    }

    pub async fn apply(&self, prepared: &Prepared) -> ApplyOutcome {
        self.workspaces
            .apply(command(), &prepared.id)
            .await
            .unwrap()
    }

    /// Prepares and applies, which nothing holds back.
    pub async fn applied(&self, work: &Workspace) -> String {
        let prepared = self.prepared(&[work]).await;
        match self.apply(&prepared).await {
            ApplyOutcome::Applied { commit, .. } => commit,
            held => panic!("{held:?}"),
        }
    }

    pub async fn now(&self, work: &Workspace) -> Workspace {
        self.workspaces.get(&work.id).await.unwrap()
    }

    pub fn head(&self) -> String {
        git(&self.top, &["rev-parse", "HEAD"])
    }
}
