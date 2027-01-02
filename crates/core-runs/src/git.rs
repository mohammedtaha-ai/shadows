//! One job: running git in a project's folder, through `shadows-process`.
//!
//! Each call is one `git` child with the folder as its working directory and
//! no shell between. Paths are relative to the project folder, with `/`.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Whether an ignored file is one the project's tools make again. Whatever stands in a folder of
/// packages or caches is; in a folder of build output a personal name, or a repository of its own,
/// still counts as the person's. Anything else keeps the folder, and so does a name we cannot read.
fn build_file(raw: &[u8]) -> bool {
    let Ok(path) = std::str::from_utf8(raw) else {
        return false;
    };
    let path = path.to_lowercase();
    // Git ends a repository inside this one with a slash.
    let entry = path.trim_end_matches('/');
    let (above, name) = entry.rsplit_once('/').unwrap_or(("", entry));
    let packages = above.split('/').any(|folder| {
        matches!(
            folder,
            "node_modules"
                | "target"
                | "vendor"
                | ".venv"
                | "venv"
                | "__pycache__"
                | ".pytest_cache"
                | ".mypy_cache"
                | ".ruff_cache"
                | ".tox"
                | ".gradle"
                | ".dart_tool"
                | ".turbo"
                | ".parcel-cache"
                | ".pnpm-store"
        )
    });
    let remade = matches!(
        name,
        ".ds_store"
            | "thumbs.db"
            | "desktop.ini"
            | ".eslintcache"
            | ".stylelintcache"
            | ".phpunit.result.cache"
            | ".coverage"
    ) || name.ends_with(".pyc")
        || name.ends_with(".tsbuildinfo");
    if packages || remade {
        return true;
    }
    let output = above.split('/').any(|folder| {
        matches!(
            folder,
            "dist"
                | "build"
                | ".next"
                | ".nuxt"
                | ".svelte-kit"
                | "coverage"
                | "test-results"
                | "playwright-report"
                | ".vite"
                | ".cache"
        )
    });
    output && !path.ends_with('/') && !path.split('/').any(personal)
}

/// A name a person's own file may have: a secret, a local database or a keep marker.
fn personal(name: &str) -> bool {
    name.starts_with(".env")
        || matches!(
            name,
            "keep" | ".keep" | ".git" | ".npmrc" | "credentials" | "id_rsa"
        )
        || [".pem", ".key", ".db", ".sqlite", ".sqlite3"]
            .iter()
            .any(|end| name.ends_with(end))
}

pub(crate) struct Git {
    root: PathBuf,
}

/// The longest one call takes: a big repository's checkout is minutes, never this.
const LIMIT: Duration = Duration::from_secs(600);

/// How many paths one call names: Windows bounds a command line's length.
const AT_ONCE: usize = 100;

/// A path with no file in the folder, and one with no index entry.
const GONE: &str = "deleted";
const UNSTAGED: &str = "none";

/// One path as the folder and the index hold it at one moment: the raw hash of its file, and
/// its index entry's mode and blob.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Standing {
    folder: String,
    staged: String,
}

impl Standing {
    pub(crate) fn in_folder(&self) -> bool {
        self.folder != GONE
    }

    /// The index entry, `<mode> <blob>`; none when the path is not in the index.
    pub(crate) fn staged(&self) -> Option<&String> {
        Some(&self.staged).filter(|entry| *entry != UNSTAGED)
    }
}

/// How a merge into the open branch went.
pub(crate) enum Merged {
    Clean,
    /// Left open, with the files that conflict.
    Conflicts(Vec<String>),
}

/// One path a commit changes, relative to the repository's top.
pub(crate) struct Change {
    pub(crate) path: String,
    /// Git found the file binary and the commit adds or modifies it.
    pub(crate) binary: bool,
    pub(crate) action: crate::FileChange,
}

impl Git {
    pub(crate) async fn hash(&self, paths: &[String]) -> Result<Vec<(String, String)>, String> {
        let mut hashes = Vec::new();
        for path in paths {
            let full = self.root.join(path);
            let hash = if !full.exists() {
                "deleted".into()
            } else if full.is_dir() {
                // A repository inside this one, a submodule or a link to a folder: one entry
                // for Git, with no content of its own to hash.
                "folder".into()
            } else {
                String::from_utf8_lossy(
                    &self
                        .run(&["hash-object", "--no-filters", "--", path])
                        .await?,
                )
                .trim()
                .to_string()
            };
            hashes.push((path.clone(), hash));
        }
        Ok(hashes)
    }
    pub(crate) fn at(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    /// Runs `git args`, answering its stdout, or its stderr as the error.
    pub(crate) async fn run(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        self.run_with(args, &[]).await
    }

    /// `run`, with `extra` added to the environment.
    async fn run_with(&self, args: &[&str], extra: &[(&str, &str)]) -> Result<Vec<u8>, String> {
        // The child's environment is built, never inherited: git needs to be
        // found, to read the person's identity, and never to prompt. A ceiling
        // the person set still bounds how far up git looks for a repository.
        let mut vars: Vec<(String, String)> = ["PATH", "HOME", "GIT_CEILING_DIRECTORIES"]
            .iter()
            .filter_map(|name| std::env::var(name).ok().map(|v| (name.to_string(), v)))
            .collect();
        vars.push(("GIT_TERMINAL_PROMPT".into(), "0".into()));
        vars.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let mut argv = vec!["--literal-pathspecs".to_string()];
        argv.extend(args.iter().map(|a| a.to_string()));
        crate::command::run("git", argv, &self.root, vars, LIMIT)
            .await
            .map_err(|error| {
                let first = args.first().copied().unwrap_or_default();
                format!("git {first}: {error}")
            })
    }

    /// The folder's place in its repository (`""` at the top, `sub/` below
    /// it), or `None` when the folder is not inside a git work tree.
    pub(crate) async fn prefix(&self) -> Option<String> {
        let inside = self
            .run(&["rev-parse", "--is-inside-work-tree"])
            .await
            .ok()?;
        if String::from_utf8_lossy(&inside).trim() != "true" {
            return None;
        }
        let prefix = self.run(&["rev-parse", "--show-prefix"]).await.ok()?;
        Some(String::from_utf8_lossy(&prefix).trim().to_string())
    }

    /// Makes the folder a git repository.
    pub(crate) async fn init(&self) -> Result<(), String> {
        self.run(&["init", "-q"]).await.map(|_| ())
    }

    /// Adds every unignored file the folder holds, a removal included, then
    /// records one commit and answers its full SHA. An empty folder still gets
    /// its commit. The identity is fixed, so the commit does not depend on the
    /// person's git configuration and says who made it.
    pub(crate) async fn commit_all(&self, message: &str) -> Result<String, String> {
        self.run(&["add", "-A"]).await?;
        self.run(&[
            "-c",
            "user.name=Shadows",
            "-c",
            "user.email=shadows@localhost",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            message,
        ])
        .await?;
        self.head()
            .await
            .ok_or_else(|| "the first commit was not recorded".to_string())
    }

    /// Appends `paths` (each with `true` for a folder) to the repository's
    /// own local ignore list, `.git/info/exclude`, which is no project file.
    /// Each line is anchored at the top, its pattern characters escaped.
    pub(crate) async fn exclude(&self, paths: &[(String, bool)]) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut lines = String::new();
        for (path, folder) in paths {
            lines.push('/');
            for c in path.chars() {
                if matches!(c, '\\' | '*' | '?' | '[' | ']' | '!' | '#') {
                    lines.push('\\');
                }
                lines.push(c);
            }
            if *folder {
                lines.push('/');
            }
            lines.push('\n');
        }
        let info = self.root.join(".git").join("info");
        let file = info.join("exclude");
        let write = async {
            tokio::fs::create_dir_all(&info).await?;
            let mut current = match tokio::fs::read_to_string(&file).await {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => return Err(error),
            };
            if !current.is_empty() && !current.ends_with('\n') {
                current.push('\n');
            }
            current.push_str(&lines);
            tokio::fs::write(&file, current).await
        };
        write
            .await
            .map_err(|error| format!("git's exclude list could not be written: {error}"))
    }

    /// The branch checked out, or `None` when HEAD names a commit directly.
    pub(crate) async fn branch(&self) -> Option<String> {
        let out = self
            .run(&["symbolic-ref", "--short", "-q", "HEAD"])
            .await
            .ok()?;
        Some(String::from_utf8_lossy(&out).trim().to_string())
    }

    pub(crate) async fn has_branch(&self, name: &str) -> bool {
        self.commit(&format!("refs/heads/{name}")).await.is_some()
    }

    /// Whether a remote had a branch of this name when it was last read.
    pub(crate) async fn has_remote_branch(&self, name: &str) -> bool {
        let out = self
            .run(&[
                "for-each-ref",
                "--format=%(refname:lstrip=3)",
                "refs/remotes",
            ])
            .await;
        out.is_ok_and(|out| {
            String::from_utf8_lossy(&out)
                .lines()
                .any(|line| line == name)
        })
    }

    /// Whether the whole working tree is as HEAD has it, with no untracked file either.
    pub(crate) async fn untouched(&self) -> Result<bool, String> {
        let out = self
            .run(&[
                "status",
                "--porcelain=v1",
                "--untracked-files=normal",
                "--ignore-submodules=none",
            ])
            .await?;
        Ok(out.trim_ascii().is_empty())
    }

    /// Opens the new branch `name` where HEAD stands: no file changes.
    pub(crate) async fn switch_new(&self, name: &str) -> Result<(), String> {
        self.run_on_index(&["switch", "--no-track", "-c", name])
            .await
    }

    /// Goes to `name`. Git refuses it while it would lose an uncommitted change.
    pub(crate) async fn switch(&self, name: &str) -> Result<(), String> {
        self.run_on_index(&["switch", "--no-guess", name]).await
    }

    /// Makes a worktree at `at` on `branch`, a new one from `start` unless it `exists`.
    pub(crate) async fn add_worktree(
        &self,
        at: &Path,
        branch: &str,
        start: &str,
        exists: bool,
    ) -> Result<(), String> {
        let at = at.to_string_lossy();
        let args: Vec<&str> = match exists {
            true => vec!["worktree", "add", "--quiet", &at, branch],
            false => vec![
                "worktree",
                "add",
                "--quiet",
                "--no-track",
                "-b",
                branch,
                &at,
                start,
            ],
        };
        self.run(&args).await.map(|_| ())
    }

    /// Merges `commit` into the branch checked out. Conflicts leave the merge open, with the
    /// files that have them, relative to the folder's repository.
    pub(crate) async fn merge(&self, commit: &str, message: &str) -> Result<Merged, String> {
        let mut args = self.identity().await;
        args.extend([
            "merge",
            "--no-ff",
            "--no-edit",
            "--no-gpg-sign",
            "-m",
            message,
            commit,
        ]);
        match self.run(&args).await {
            Ok(_) => Ok(Merged::Clean),
            Err(error) => {
                let out = (self
                    .run(&["diff", "--name-only", "-z", "--diff-filter=U"])
                    .await)?;
                let files: Vec<String> = (String::from_utf8_lossy(&out).split('\0'))
                    .filter(|path| !path.is_empty())
                    .map(String::from)
                    .collect();
                if files.is_empty() {
                    self.abort_merge().await;
                    return Err(error);
                }
                Ok(Merged::Conflicts(files))
            }
        }
    }

    /// The person's own identity, or Shadows' on a machine that has none.
    async fn identity(&self) -> Vec<&'static str> {
        match self.run(&["config", "user.email"]).await {
            Ok(_) => Vec::new(),
            Err(_) => vec![
                "-c",
                "user.name=Shadows",
                "-c",
                "user.email=shadows@localhost",
            ],
        }
    }

    pub(crate) async fn merging(&self) -> bool {
        self.commit("MERGE_HEAD").await.is_some()
    }

    /// Takes an open merge out of the folder; nothing when none is open.
    pub(crate) async fn abort_merge(&self) {
        if self.merging().await
            && let Err(error) = self.run(&["merge", "--abort"]).await
        {
            tracing::warn!(%error, "runs.merge_not_aborted");
        }
    }

    /// The files `commit` changes against its first parent that still hold a conflict marker.
    pub(crate) async fn conflict_markers(&self, commit: &str) -> Result<Vec<String>, String> {
        let mut found = Vec::new();
        for change in self.changes(commit).await? {
            if change.binary || change.action == crate::FileChange::Deleted {
                continue;
            }
            let text = self.blob(commit, &change.path).await?.unwrap_or_default();
            let marked = |mark: &[u8]| text.split(|b| *b == b'\n').any(|l| l.starts_with(mark));
            if marked(b"<<<<<<< ") && marked(b">>>>>>> ") {
                found.push(change.path);
            }
        }
        Ok(found)
    }

    /// A commit of the files `of` holds, on `parents`; no branch or file changes.
    pub(crate) async fn commit_tree(
        &self,
        of: &str,
        parents: &[&str],
        message: &str,
    ) -> Result<String, String> {
        let tree = format!("{of}^{{tree}}");
        let mut args = self.identity().await;
        args.extend(["commit-tree", &tree, "-m", message]);
        for parent in parents {
            args.extend(["-p", *parent]);
        }
        let out = self.run(&args).await?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Moves the branch `name` from `from` on to its descendant `to`, with the files of the
    /// folder that has it checked out. Git refuses it where that would lose an uncommitted
    /// change, and then nothing moves.
    pub(crate) async fn advance(&self, name: &str, from: &str, to: &str) -> Result<(), String> {
        let out = self.run(&["worktree", "list", "--porcelain"]).await?;
        let listed = String::from_utf8_lossy(&out).into_owned();
        let wanted = format!("branch refs/heads/{name}");
        let holder = (listed.split("\n\n"))
            .find(|entry| entry.lines().any(|line| line == wanted))
            .and_then(|entry| {
                entry
                    .lines()
                    .find_map(|line| line.strip_prefix("worktree "))
            });
        match holder {
            Some(at) => {
                Git::at(Path::new(at))
                    .run_on_index(&["merge", "--ff-only", "--quiet", to])
                    .await
            }
            None => {
                let name = format!("refs/heads/{name}");
                self.run(&["update-ref", &name, to, from]).await.map(|_| ())
            }
        }
    }

    /// The commits of `to` that `from` does not hold, newest first: sha, time, subject.
    pub(crate) async fn log(
        &self,
        from: &str,
        to: &str,
    ) -> Result<Vec<(String, String, String)>, String> {
        let range = format!("{from}..{to}");
        let out = self
            .run(&[
                "log",
                "-z",
                "--topo-order",
                "--format=%H%x09%cI%x09%s",
                &range,
            ])
            .await?;
        Ok((String::from_utf8_lossy(&out).split('\0'))
            .filter_map(|line| {
                let mut parts = line.splitn(3, '\t').map(str::to_string);
                Some((parts.next()?, parts.next()?, parts.next()?))
            })
            .collect())
    }

    /// What `to` changed since it left `from`, by path.
    pub(crate) async fn changed_between(
        &self,
        from: &str,
        to: &str,
    ) -> Result<Vec<crate::BranchFile>, String> {
        let out = self.run(&["merge-base", from, to]).await?;
        let left = String::from_utf8_lossy(&out).trim().to_string();
        let mut actions: HashMap<String, crate::FileChange> =
            (self.changes_since(Some(&left), to).await?)
                .into_iter()
                .collect();
        let out = self
            .run(&[
                "diff-tree",
                "-r",
                "-z",
                "--no-renames",
                "--numstat",
                &left,
                to,
            ])
            .await?;
        let mut files = Vec::new();
        for record in String::from_utf8_lossy(&out).split('\0') {
            let mut fields = record.splitn(3, '\t');
            if let (Some(added), Some(removed), Some(path)) =
                (fields.next(), fields.next(), fields.next())
            {
                files.push(crate::BranchFile {
                    change: actions.remove(path).unwrap_or(crate::FileChange::Modified),
                    path: path.to_string(),
                    added: added.parse().ok(),
                    removed: removed.parse().ok(),
                });
            }
        }
        Ok(files)
    }

    /// Removes a worktree with nothing uncommitted in it; Git refuses any other.
    pub(crate) async fn remove_worktree(&self, at: &str, expected: &str) -> Result<(), String> {
        let tree = Self::at(std::path::Path::new(at));
        // A collapsed ignored directory may hide .env alongside build output.
        let ignored = tree
            .run(&[
                "ls-files",
                "-z",
                "--others",
                "--ignored",
                "--exclude-standard",
            ])
            .await?;
        if ignored.len() as u64 >= crate::command::OUTPUT_MAX
            || !ignored
                .split(|b| *b == 0)
                .filter(|p| !p.is_empty())
                .all(build_file)
            || !tree.untouched().await?
            || tree.branch().await.as_deref() != Some(expected)
        {
            return Err("Worktree changed or contains local files".into());
        }
        self.run(&["worktree", "remove", at]).await.map(|_| ())
    }

    /// Forgets the worktrees whose folder is gone.
    pub(crate) async fn prune_worktrees(&self) -> Result<(), String> {
        self.run(&["worktree", "prune"]).await.map(|_| ())
    }

    /// The commit HEAD names, or `None` on a branch with no commit yet.
    pub(crate) async fn head(&self) -> Option<String> {
        self.commit("HEAD").await
    }

    /// Reads only a blob at a validated commit and repository path, never the working tree.
    pub(crate) async fn blob(&self, commit: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
        let object = format!("{commit}:{path}");
        let kind = self.run(&["cat-file", "-t", &object]).await;
        if !kind.is_ok_and(|kind| kind == b"blob\n") {
            return Ok(None);
        }
        self.run(&["cat-file", "blob", &object]).await.map(Some)
    }

    /// The full SHA of the commit `name` names, or `None` when it names none.
    pub(crate) async fn commit(&self, name: &str) -> Option<String> {
        let out = self
            .run(&["rev-parse", "--verify", "-q", &format!("{name}^{{commit}}")])
            .await
            .ok()?;
        Some(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Whether `commit` is `of` or one of its ancestors.
    pub(crate) async fn reaches(&self, of: &str, commit: &str) -> bool {
        self.run(&["merge-base", "--is-ancestor", commit, of])
            .await
            .is_ok()
    }

    /// The commit on `base`'s own line that first held `tip`: the merge that brought it in.
    pub(crate) async fn brought_in(&self, base: &str, tip: &str) -> Option<String> {
        let range = format!("{tip}..{base}");
        let line = |args: &[&'static str]| {
            let args: Vec<String> = (args.iter().map(ToString::to_string))
                .chain([range.clone()])
                .collect();
            async move {
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                let out = self.run(&args).await.ok()?;
                let text = String::from_utf8_lossy(&out).into_owned();
                Some(text.lines().map(String::from).collect::<Vec<_>>())
            }
        };
        let after = line(&["rev-list", "--ancestry-path"]).await?;
        let own = line(&["rev-list", "--first-parent"]).await?;
        own.into_iter().rfind(|sha| after.contains(sha))
    }

    /// The commits after `from` up to `to` on the branch's own line, oldest first.
    pub(crate) async fn own_line(&self, from: &str, to: &str) -> Result<Vec<String>, String> {
        let range = format!("{from}..{to}");
        let out = (self.run(&["rev-list", "--first-parent", "--reverse", &range])).await?;
        Ok(String::from_utf8_lossy(&out)
            .lines()
            .map(String::from)
            .collect())
    }

    /// Every path `commit` changes against its first parent (against nothing
    /// for a root commit), a rename as both ends.
    pub(crate) async fn changes(&self, commit: &str) -> Result<Vec<Change>, String> {
        let parent = self.commit(&format!("{commit}^1")).await;
        let mut args = vec!["diff-tree", "-r", "-z", "--no-renames", "--no-commit-id"];
        let trees: Vec<&str> = match &parent {
            Some(parent) => vec![parent.as_str(), commit],
            None => vec!["--root", commit],
        };
        let statuses = {
            let mut argv = args.clone();
            argv.push("--name-status");
            argv.extend(&trees);
            self.run(&argv).await?
        };
        let mut fields = statuses.split(|b| *b == 0);
        let mut actions = HashMap::new();
        while let (Some(kind), Some(path)) = (fields.next(), fields.next()) {
            actions.insert(
                path,
                match kind {
                    b"A" => crate::FileChange::Added,
                    b"D" => crate::FileChange::Deleted,
                    _ => crate::FileChange::Modified,
                },
            );
        }
        args.push("--numstat");
        args.extend(&trees);
        let out = self.run(&args).await?;
        let mut changes = Vec::new();
        for record in String::from_utf8_lossy(&out).split('\0') {
            let mut fields = record.trim_start_matches('\n').splitn(3, '\t');
            let (Some(added), Some(_), Some(path)) = (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            // numstat counts no lines of a binary file; a deleted one is no
            // binary the commit brings.
            let action = actions
                .get(path.as_bytes())
                .copied()
                .unwrap_or(crate::FileChange::Modified);
            let binary = added == "-" && action != crate::FileChange::Deleted;
            changes.push(Change {
                path: path.to_string(),
                binary,
                action,
            });
        }
        Ok(changes)
    }

    /// Every path that differs between `start` and `commit`, a rename as both ends;
    /// what `commit` alone changes when there is no `start`.
    pub(crate) async fn changes_since(
        &self,
        start: Option<&str>,
        commit: &str,
    ) -> Result<Vec<(String, crate::FileChange)>, String> {
        let Some(start) = start else {
            let changes = self.changes(commit).await?;
            return Ok(changes.into_iter().map(|c| (c.path, c.action)).collect());
        };
        let out = self
            .run(&[
                "diff-tree",
                "-r",
                "-z",
                "--no-renames",
                "--name-status",
                start,
                commit,
            ])
            .await?;
        let out = String::from_utf8_lossy(&out);
        let mut fields = out.split('\0');
        let mut changes = Vec::new();
        while let (Some(kind), Some(path)) = (fields.next(), fields.next()) {
            let change = match kind {
                "A" => crate::FileChange::Added,
                "D" => crate::FileChange::Deleted,
                _ => crate::FileChange::Modified,
            };
            changes.push((path.to_string(), change));
        }
        Ok(changes)
    }

    /// The files of the folder, relative to it, that differ from those of `commit`: committed
    /// since, uncommitted, untracked and removed ones.
    pub(crate) async fn differs_from(&self, commit: &str) -> Result<Vec<String>, String> {
        let tracked = ["diff", "--name-only", "-z", "--no-ext-diff", "--no-renames"];
        let tracked = [&tracked[..], &["--relative", commit]].concat();
        let new = ["ls-files", "-z", "--others", "--exclude-standard"];
        let mut paths = Vec::new();
        for args in [&tracked[..], &new[..]] {
            let out = self.run(args).await?;
            let named = String::from_utf8_lossy(&out).into_owned();
            paths.extend(
                named
                    .split('\0')
                    .filter(|p| !p.is_empty())
                    .map(String::from),
            );
        }
        Ok(paths)
    }

    /// The environment files (`.env`, `.env.local`) git ignores here, outside folders it
    /// ignores whole, such as installed dependencies.
    pub(crate) async fn ignored_env_files(&self) -> Result<Vec<String>, String> {
        let out = self
            .run(&[
                "ls-files",
                "-z",
                "--others",
                "--ignored",
                "--exclude-standard",
                "--directory",
            ])
            .await?;
        Ok(String::from_utf8_lossy(&out)
            .split('\0')
            .filter(|path| {
                let name = path.rsplit('/').next().unwrap_or(path);
                name == ".env" || name.starts_with(".env.")
            })
            .map(String::from)
            .collect())
    }

    /// Every changed path inside the folder that git does not ignore:
    /// modified, added, deleted, untracked. A rename is its origin and its
    /// destination, each listed.
    pub(crate) async fn changed(&self, prefix: &str) -> Result<Vec<String>, String> {
        let out = self
            .run(&[
                "status",
                "--porcelain=v1",
                "-z",
                "-uall",
                "--no-renames",
                "--",
                ".",
            ])
            .await?;
        let mut paths = Vec::new();
        for record in out.split(|b| *b == 0).filter(|r| r.len() > 3) {
            let path = String::from_utf8_lossy(&record[3..]).to_string();
            if let Some(inside) = path.strip_prefix(prefix)
                && !paths.iter().any(|p: &String| p == inside)
            {
                paths.push(inside.to_string());
            }
        }
        Ok(paths)
    }

    /// How the folder and the index hold each of `paths`, in their order.
    pub(crate) async fn standing(&self, paths: &[String]) -> Result<Vec<Standing>, String> {
        use std::io::ErrorKind::{NotADirectory, NotFound};
        let mut all = Vec::with_capacity(paths.len());
        for chunk in paths.chunks(AT_ONCE) {
            let staged = self.staged(chunk).await?;
            let mut folder = vec![GONE.to_string(); chunk.len()];
            let mut files = Vec::new();
            for (at, path) in chunk.iter().enumerate() {
                let full = self.root.join(path);
                match tokio::fs::symlink_metadata(&full).await {
                    // A folder where the file was: the file itself is gone.
                    Ok(found) if found.is_dir() => {}
                    Ok(found) if found.is_symlink() => {
                        let to = tokio::fs::read_link(&full).await;
                        let to = to.map_err(|error| format!("{path}: {error}"))?;
                        folder[at] = format!("link {}", to.display());
                    }
                    Ok(_) => files.push(at),
                    Err(error) if matches!(error.kind(), NotFound | NotADirectory) => {}
                    Err(error) => return Err(format!("{path}: {error}")),
                }
            }
            if !files.is_empty() {
                let mut args = vec!["hash-object", "--no-filters", "--"];
                args.extend(files.iter().map(|at| chunk[*at].as_str()));
                let out = self.run(&args).await?;
                for (at, hash) in files.iter().zip(String::from_utf8_lossy(&out).lines()) {
                    folder[*at] = hash.trim().to_string();
                }
            }
            all.extend(chunk.iter().zip(folder).map(|(path, folder)| Standing {
                folder,
                staged: staged.get(path).cloned().unwrap_or(UNSTAGED.into()),
            }));
        }
        Ok(all)
    }

    /// The index entries of `paths`, `<mode> <blob>` each; an unmerged one is `unmerged`.
    async fn staged(&self, paths: &[String]) -> Result<HashMap<String, String>, String> {
        let mut entries = HashMap::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["ls-files", "-s", "-z", "--"];
            args.extend(chunk.iter().map(String::as_str));
            let out = self.run(&args).await?;
            for record in String::from_utf8_lossy(&out).split('\0') {
                let Some((entry, path)) = record.split_once('\t') else {
                    continue;
                };
                let entry = match entry.rsplit_once(' ') {
                    Some((entry, "0")) => entry,
                    _ => "unmerged",
                };
                entries.insert(path.to_string(), entry.to_string());
            }
        }
        Ok(entries)
    }

    /// The files among `paths` that `commit` holds, `<mode> <blob>` each; none for no commit.
    pub(crate) async fn entries_at(
        &self,
        commit: Option<&str>,
        paths: &[String],
    ) -> Result<HashMap<String, String>, String> {
        let mut entries = HashMap::new();
        let Some(commit) = commit else {
            return Ok(entries);
        };
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["ls-tree", "-z", commit, "--"];
            args.extend(chunk.iter().map(String::as_str));
            let out = self.run(&args).await?;
            for record in String::from_utf8_lossy(&out).split('\0') {
                let Some((entry, path)) = record.split_once('\t') else {
                    continue;
                };
                let mut fields = entry.split(' ');
                if let (Some(mode), Some(kind), Some(blob)) =
                    (fields.next(), fields.next(), fields.next())
                    && kind != "tree"
                {
                    entries.insert(path.to_string(), format!("{mode} {blob}"));
                }
            }
        }
        Ok(entries)
    }

    /// Copies exactly `paths`, as the folder holds them, into a commit on HEAD that
    /// `refs/shadows/saved/<name>` names, and answers its SHA. When any of them is staged with
    /// content that is not HEAD's, the staged content is a commit of its own, the second
    /// parent. No file, branch or index entry of the project changes. A branch with no commit
    /// gets an empty first parent, so the first parent always tells what the work began from.
    pub(crate) async fn copy_paths(
        &self,
        name: &str,
        paths: &[String],
        message: &str,
    ) -> Result<String, String> {
        let index = Self::own_index();
        let text = index.to_string_lossy().into_owned();
        let made = self
            .copy_with(&[("GIT_INDEX_FILE", text.as_str())], paths, message)
            .await;
        let _ = tokio::fs::remove_file(&index).await;
        let sha = made?;
        self.run(&["update-ref", &format!("refs/shadows/saved/{name}"), &sha])
            .await?;
        Ok(sha)
    }

    /// Drops the copy `copy_paths` made under `name`.
    pub(crate) async fn drop_copy(&self, name: &str) -> Result<(), String> {
        self.run(&["update-ref", "-d", &format!("refs/shadows/saved/{name}")])
            .await
            .map(|_| ())
    }

    /// A new index file of Shadows' own, outside the project.
    fn own_index() -> PathBuf {
        let unique = crate::model::AttemptId::generate();
        std::env::temp_dir().join(format!("shadows-index-{unique}"))
    }

    /// Whether the folder holds each of `paths` as `commit` does, in their order; no commit
    /// holds none. Git compares them, so a file it wrote with other line endings is the same.
    pub(crate) async fn folder_is(
        &self,
        commit: Option<&str>,
        paths: &[String],
    ) -> Result<Vec<bool>, String> {
        let held = self.entries_at(commit, paths).await?;
        let mut differ = HashSet::new();
        if let Some(commit) = commit.filter(|_| !held.is_empty()) {
            let index = Self::own_index();
            let text = index.to_string_lossy().into_owned();
            let compared = self
                .differing(&[("GIT_INDEX_FILE", text.as_str())], commit, paths)
                .await;
            let _ = tokio::fs::remove_file(&index).await;
            differ = compared?;
        }
        let standing = self.standing(paths).await?;
        Ok(paths
            .iter()
            .zip(standing)
            .map(|(path, now)| match held.contains_key(path) {
                true => now.in_folder() && !differ.contains(path),
                false => !now.in_folder(),
            })
            .collect())
    }

    /// The files among `paths` whose content in the folder is not `commit`'s, read through
    /// `index`, which this fills.
    async fn differing(
        &self,
        index: &[(&str, &str)],
        commit: &str,
        paths: &[String],
    ) -> Result<HashSet<String>, String> {
        self.run_with(&["read-tree", commit], index).await?;
        let mut differ = HashSet::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["diff", "--name-only", "-z", "--no-ext-diff"];
            args.extend(["--no-renames", "--relative", "--"]);
            args.extend(chunk.iter().map(String::as_str));
            let out = self.run_with(&args, index).await?;
            let names = String::from_utf8_lossy(&out).into_owned();
            differ.extend(names.split('\0').map(str::to_string));
        }
        Ok(differ)
    }

    async fn copy_with(
        &self,
        index: &[(&str, &str)],
        paths: &[String],
        message: &str,
    ) -> Result<String, String> {
        let base = match self.head().await {
            Some(head) => head,
            None => {
                self.run_with(&["read-tree", "--empty"], index).await?;
                self.record_index(index, &[], "No commit yet").await?
            }
        };
        let staged = self.staged(paths).await?;
        let committed = self.entries_at(Some(&base), paths).await?;
        let differ: Vec<&String> = paths
            .iter()
            .filter(|path| staged.get(*path) != committed.get(*path))
            .collect();
        let mut parents = vec![base.clone()];
        if !differ.is_empty() {
            self.run_with(&["read-tree", &base], index).await?;
            // `git add -N` stages the empty blob without writing it.
            self.run(&["hash-object", "-w", "--stdin"]).await?;
            let prefix = self.prefix().await.unwrap_or_default();
            for path in differ {
                let args = Self::stage_args(&prefix, path, staged.get(path))?;
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                self.run_with(&args, index).await?;
            }
            parents.push(self.record_index(index, &[&base], "Staged content").await?);
        }
        self.run_with(&["read-tree", &base], index).await?;
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["update-index", "--add", "--remove", "--"];
            args.extend(chunk.iter().map(String::as_str));
            self.run_with(&args, index).await?;
        }
        let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
        self.record_index(index, &parents, message).await
    }

    /// Commits the tree `index` holds, in Shadows' name: a machine with no Git identity still
    /// records it.
    async fn record_index(
        &self,
        index: &[(&str, &str)],
        parents: &[&str],
        message: &str,
    ) -> Result<String, String> {
        let text = |out: Vec<u8>| String::from_utf8_lossy(&out).trim().to_string();
        let tree = text(self.run_with(&["write-tree"], index).await?);
        let mut args = vec!["commit-tree", tree.as_str(), "-m", message];
        for parent in parents {
            args.extend(["-p", *parent]);
        }
        let identity = [
            ("GIT_AUTHOR_NAME", "Shadows"),
            ("GIT_AUTHOR_EMAIL", "shadows@localhost"),
            ("GIT_COMMITTER_NAME", "Shadows"),
            ("GIT_COMMITTER_EMAIL", "shadows@localhost"),
        ];
        self.run_with(&args, &identity).await.map(text)
    }

    /// Runs a call that writes the project's index. One that finds it locked by another call,
    /// such as an executor's commit, is tried again.
    async fn run_on_index(&self, args: &[&str]) -> Result<(), String> {
        let mut wait = Duration::from_millis(200);
        loop {
            match self.run(args).await {
                Err(error) if error.contains("index.lock") && wait < Duration::from_secs(5) => {
                    tokio::time::sleep(wait).await;
                    wait *= 2;
                }
                done => return done.map(|_| ()),
            }
        }
    }

    /// The call that sets `path`'s index entry to `entry`, or drops it.
    fn stage_args(prefix: &str, path: &str, entry: Option<&String>) -> Result<Vec<String>, String> {
        let args = match entry {
            None => ["update-index", "--force-remove", "--", path].map(String::from),
            Some(entry) => {
                let (mode, blob) = entry
                    .split_once(' ')
                    .ok_or_else(|| format!("{path} is not merged"))?;
                // Unlike a plain path, this one is named from the repository's top.
                let info = format!("{mode},{blob},{prefix}{path}");
                ["update-index", "--add", "--cacheinfo", &info].map(String::from)
            }
        };
        Ok(args.to_vec())
    }

    /// Puts `path` back as HEAD has it, in the folder and then in the index; a path HEAD does
    /// not have is removed from both. The folder comes first, so a file that cannot be written
    /// leaves the index as it was.
    pub(crate) async fn back_to_head(&self, path: &str) -> Result<(), String> {
        let head = self.head().await;
        let committed = self
            .entries_at(head.as_deref(), &[path.to_string()])
            .await?;
        let entry = committed.get(path);
        match (entry, &head) {
            (Some(_), Some(head)) => self.write_file(head, path).await?,
            _ => self.remove_file(path).await?,
        }
        self.stage_as(path, entry).await
    }

    /// Sets `path`'s entry in the project's index to `entry`, or drops it.
    pub(crate) async fn stage_as(&self, path: &str, entry: Option<&String>) -> Result<(), String> {
        let prefix = self.prefix().await.unwrap_or_default();
        let args = Self::stage_args(&prefix, path, entry)?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.run_on_index(&args).await
    }

    /// Writes `path` in the folder as `commit` has it, and nothing in the index. Git would
    /// remove a folder that stands at the path, or a file that stands where one of its folders
    /// goes, whoever made them: both are refused.
    pub(crate) async fn write_file(&self, commit: &str, path: &str) -> Result<(), String> {
        let full = self.root.join(path);
        // Only an empty folder goes: it holds nobody's file.
        let _ = tokio::fs::remove_dir(&full).await;
        let found = tokio::fs::symlink_metadata(&full).await;
        if found.is_ok_and(|found| found.is_dir()) {
            return Err(format!("a folder stands at {path}"));
        }
        for above in full.ancestors().skip(1).take_while(|at| *at != self.root) {
            let found = tokio::fs::symlink_metadata(above).await;
            if found.is_ok_and(|found| !found.is_dir()) {
                return Err(format!("a file stands above {path}"));
            }
        }
        let source = format!("--source={commit}");
        self.run_on_index(&["restore", &source, "--worktree", "--", path])
            .await
    }

    /// Removes the file at `path` and the folders it leaves empty.
    pub(crate) async fn remove_file(&self, path: &str) -> Result<(), String> {
        use std::io::ErrorKind::{NotADirectory, NotFound};
        let full = self.root.join(path);
        let found = tokio::fs::symlink_metadata(&full).await;
        if found.is_ok_and(|found| found.is_dir()) {
            return Ok(());
        }
        match tokio::fs::remove_file(&full).await {
            Ok(()) => {}
            Err(error) if matches!(error.kind(), NotFound | NotADirectory) => {}
            Err(error) => return Err(format!("{path}: {error}")),
        }
        for above in full.ancestors().skip(1).take_while(|at| *at != self.root) {
            if tokio::fs::remove_dir(above).await.is_err() {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::build_file;

    #[test]
    fn a_folder_goes_with_rebuilt_files_and_stays_for_the_persons_own() {
        for rebuilt in [
            "target/debug/x",
            "web/node_modules/sdk/lib/credentials/a.js",
            "node_modules/p/.env.example",
            ".venv/lib/cacert.pem",
            "frontend/dist/app.js",
            "a/__pycache__/m.pyc",
            "web/tsconfig.tsbuildinfo",
        ] {
            assert!(build_file(rebuilt.as_bytes()), "{rebuilt}");
        }
        for kept in [
            ".env",
            "web/.env.local",
            "data/app.sqlite3",
            "dist/.env",
            "build/server.key",
            "build/other/",
            "dist",
            "notes/todo.txt",
        ] {
            assert!(!build_file(kept.as_bytes()), "{kept}");
        }
    }
}
