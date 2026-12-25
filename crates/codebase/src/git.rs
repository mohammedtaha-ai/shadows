//! One job: asking git about a project's folder.
//!
//! It only reads: no call takes a lock the person's own git would meet, writes
//! an index or fetches. A repository can name programs for git to run, so its
//! hooks and its file watcher are switched off here, and `difference` switches
//! off its diff programs. A content filter cannot be left out, for without it git
//! takes an unchanged file for a changed one: where files are looked at, one that
//! the folder's own settings name waits for the person (`git_on_files`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use core_projects::{ProjectId, Projects};
use shadows_process::{ProcessSpec, spawn};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

use crate::Codebase;

/// How long one call may take.
const LIMIT: Duration = Duration::from_secs(20);
/// How much of git's complaint is kept.
const COMPLAINT: u64 = 4096;
/// How many paths one call names, so that its line stays within Windows' limit.
pub(crate) const NAMED_AT_ONCE: usize = 100;

/// Our folder that never holds a hook, beside the database.
const NO_HOOKS: &str = "no-hooks";

/// Before every call: nothing written on the way, no file-watching program
/// started, names as they are, and long paths on Windows.
const ALWAYS: &[&str] = &[
    "--no-optional-locks",
    "--literal-pathspecs",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.quotePath=false",
    "-c",
    "core.longPaths=true",
    "-c",
    "core.safecrlf=false",
    "-c",
    "diff.suppressBlankEmpty=false",
];

/// Why git did not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GitTrouble {
    /// Git is not on this machine, or not on its PATH.
    NoGit,
    /// Git refuses a repository another account of this machine owns.
    NotTrusted,
    /// The folder's own settings name programs git would start, and the person has not
    /// accepted them, or those settings could not be read.
    ProgramsWaiting,
    TimedOut,
    Failed,
}

/// Git's refusal: that there is no repository, or trouble with its words.
#[derive(Debug)]
pub(crate) enum Refusal {
    NoRepository,
    Trouble(GitTrouble, String),
}

impl Refusal {
    fn failed(message: impl ToString) -> Self {
        Self::Trouble(GitTrouble::Failed, message.to_string())
    }

    fn told(complaint: &str) -> Self {
        let complaint = complaint.trim();
        if complaint.contains("not a git repository") {
            Self::NoRepository
        } else if complaint.contains("dubious ownership") {
            Self::Trouble(GitTrouble::NotTrusted, complaint.to_string())
        } else {
            Self::failed(complaint)
        }
    }
}

pub(crate) struct Git {
    root: PathBuf,
    /// `core.hooksPath=<our empty folder>`.
    hooks: String,
}

impl Codebase {
    /// Git in `root`, with none of the repository's own hooks.
    pub(crate) async fn git(&self, root: &Path) -> Git {
        let none = self.inner.store.storage.data_dir().join(NO_HOOKS);
        // Git reads a relative one from the repository, which could hold it.
        let none = std::path::absolute(&none).unwrap_or(none);
        // Not made, it holds no hook all the same.
        let _ = tokio::fs::create_dir_all(&none).await;
        Git {
            root: root.to_path_buf(),
            hooks: format!("core.hooksPath={}", none.display()),
        }
    }

    /// The same for a call that looks at the files of `root`, a folder of `project`: git then
    /// starts the filters its settings name.
    pub(crate) async fn git_on_files(
        &self,
        project: &ProjectId,
        root: &Path,
    ) -> Result<Git, Refusal> {
        let storage = &self.inner.store.storage;
        let found = Projects::git_programs(storage, project, root).await;
        let found = found.map_err(Refusal::failed)?;
        if found.waits() {
            let named = found.named().join(", ");
            return Err(Refusal::Trouble(GitTrouble::ProgramsWaiting, named));
        }
        Ok(self.git(root).await)
    }
}

impl Git {
    /// The whole answer of a call that answers little.
    pub(crate) async fn ask(&self, args: &[&str]) -> Result<Vec<u8>, Refusal> {
        let mut answer = Vec::new();
        self.each(args, b'\n', |line| {
            answer.extend_from_slice(line);
            answer.push(b'\n');
            true
        })
        .await?;
        Ok(answer)
    }

    /// Whether git finds what `args` name; git not answering is still an error.
    pub(crate) async fn has(&self, args: &[&str]) -> Result<bool, Refusal> {
        match self.ask(args).await {
            Ok(_) => Ok(true),
            Err(Refusal::Trouble(GitTrouble::Failed, _)) => Ok(false),
            Err(refusal) => Err(refusal),
        }
    }

    /// Of `paths`, those git ignores by every rule it reads: the folder's, those
    /// of the repository around it and the person's own. None when it cannot say.
    pub(crate) async fn ignored(&self, paths: &[String]) -> HashSet<String> {
        let mut ignored = HashSet::new();
        for some in paths.chunks(NAMED_AT_ONCE) {
            let named: Vec<String> = some.iter().map(|path| format!("./{path}")).collect();
            // The question takes plain paths, and refuses to be told that they are.
            let mut args = vec!["--no-literal-pathspecs", "check-ignore", "--"];
            args.extend(named.iter().map(String::as_str));
            // It fails when it names none.
            if let Ok(answer) = self.ask(&args).await {
                let answer = String::from_utf8_lossy(&answer);
                let paths = answer.lines().filter_map(|line| line.strip_prefix("./"));
                ignored.extend(paths.map(str::to_string));
            }
        }
        ignored
    }

    /// Gives `take` each piece of the answer that ends with `end`, without it,
    /// until `take` answers false: git is then stopped.
    pub(crate) async fn each(
        &self,
        args: &[&str],
        end: u8,
        take: impl FnMut(&[u8]) -> bool,
    ) -> Result<(), Refusal> {
        tokio::time::timeout(LIMIT, self.run(args, end, take))
            .await
            .unwrap_or_else(|_| {
                let message = format!("git took more than {} seconds", LIMIT.as_secs());
                Err(Refusal::Trouble(GitTrouble::TimedOut, message))
            })
    }

    async fn run(
        &self,
        args: &[&str],
        end: u8,
        mut take: impl FnMut(&[u8]) -> bool,
    ) -> Result<(), Refusal> {
        // Built, never inherited: git needs to be found, to read the person's
        // settings, never to ask, and to complain in the words `told` knows.
        let mut env: Vec<(String, String)> = ["PATH", "HOME", "GIT_CEILING_DIRECTORIES"]
            .iter()
            .filter_map(|name| Some((name.to_string(), std::env::var(name).ok()?)))
            .collect();
        env.push(("GIT_TERMINAL_PROMPT".into(), "0".into()));
        env.push(("LC_ALL".into(), "C".into()));
        let mut handle = spawn(ProcessSpec {
            executable: PathBuf::from("git"),
            args: ALWAYS
                .iter()
                .chain(&["-c", self.hooks.as_str()])
                .chain(args)
                .map(|arg| arg.to_string())
                .collect(),
            cwd: self.root.clone(),
            env,
            capture_stdout: true,
            pipe_stdin: true,
        })
        .map_err(|error| {
            let missing = error.kind() == std::io::ErrorKind::NotFound && self.root.is_dir();
            let trouble = if missing {
                GitTrouble::NoGit
            } else {
                GitTrouble::Failed
            };
            Refusal::Trouble(trouble, format!("git could not start: {error}"))
        })?;
        let (stdin, stdout, mut stderr) = handle
            .take_stdio()
            .ok_or_else(|| Refusal::failed("git's output could not be read"))?;
        drop(stdin);
        let answer = async {
            let mut stdout = BufReader::new(stdout);
            let mut piece = Vec::new();
            while stdout.read_until(end, &mut piece).await? > 0 {
                if piece.last() == Some(&end) {
                    piece.pop();
                }
                if !take(&piece) {
                    let _ = handle.terminate_tree();
                    return Ok(false);
                }
                piece.clear();
            }
            Ok::<bool, std::io::Error>(true)
        };
        let complaint = async {
            let mut kept = Vec::new();
            let _ = (&mut stderr).take(COMPLAINT).read_to_end(&mut kept).await;
            // The rest is read too, or git would wait to write it.
            let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            String::from_utf8_lossy(&kept).into_owned()
        };
        let (answer, complaint) = tokio::join!(answer, complaint);
        let whole = answer.map_err(Refusal::failed)?;
        let status = handle.wait().await.map_err(Refusal::failed)?;
        if status.success() || !whole {
            Ok(())
        } else {
            Err(Refusal::told(&complaint))
        }
    }
}
