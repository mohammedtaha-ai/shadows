//! One job: running git in a project's folder, through `shadows-process`.
//!
//! Each call is one `git` child with the folder as its working directory and
//! no shell between. Paths are relative to the project folder, with `/`.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use shadows_process::{ProcessSpec, spawn};
use tokio::io::AsyncReadExt;

pub(crate) struct Git {
    root: PathBuf,
}

/// Where Shadows' git looks for hooks: an empty folder of its own, new in each run of the
/// program, so nothing that ran before knew its name.
static NO_HOOKS: LazyLock<String> = LazyLock::new(|| {
    let folder = format!("shadows-no-hooks-{}", uuid::Uuid::new_v4());
    let folder = std::env::temp_dir().join(folder);
    // Git reads a relative one from the repository, which could hold it.
    let folder = std::path::absolute(&folder).unwrap_or(folder);
    // Not made, it holds no hook all the same.
    let _ = std::fs::create_dir(&folder);
    format!("core.hooksPath={}", folder.display())
});

/// Before every call: none of the programs a repository's configuration can name for git to
/// start by itself. An agent can write that configuration, and a commit of Shadows' runs
/// outside every permission the agent has.
const NO_PROGRAMS: [&str; 13] = [
    "core.fsmonitor=false",
    "commit.gpgsign=false",
    // A hook named in the configuration runs whatever `core.hooksPath` is.
    "hook.applypatch-msg.enabled=false",
    "hook.commit-msg.enabled=false",
    "hook.post-checkout.enabled=false",
    "hook.post-commit.enabled=false",
    "hook.post-index-change.enabled=false",
    "hook.post-merge.enabled=false",
    "hook.pre-auto-gc.enabled=false",
    "hook.pre-commit.enabled=false",
    "hook.pre-merge-commit.enabled=false",
    "hook.prepare-commit-msg.enabled=false",
    "hook.reference-transaction.enabled=false",
];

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
            let hash = if !self.root.join(path).exists() {
                "deleted".into()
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
        for setting in std::iter::once(NO_HOOKS.as_str()).chain(NO_PROGRAMS) {
            argv.extend(["-c".to_string(), setting.to_string()]);
        }
        argv.extend(args.iter().map(|a| a.to_string()));
        let mut handle = spawn(ProcessSpec {
            executable: PathBuf::from("git"),
            args: argv,
            cwd: self.root.clone(),
            env: vars,
            capture_stdout: true,
            pipe_stdin: true,
        })
        .map_err(|error| format!("git could not start: {error}"))?;
        let (stdin, mut stdout, mut stderr) = handle
            .take_stdio()
            .ok_or_else(|| "git's output could not be read".to_string())?;
        drop(stdin);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let (read_out, read_err) =
            tokio::join!(stdout.read_to_end(&mut out), stderr.read_to_end(&mut err));
        read_out.and(read_err).map_err(|error| error.to_string())?;
        let status = handle.wait().await.map_err(|error| error.to_string())?;
        if status.success() {
            Ok(out)
        } else {
            let first = args.first().copied().unwrap_or_default();
            Err(format!(
                "git {first}: {}",
                String::from_utf8_lossy(&err).trim()
            ))
        }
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

    /// The commit HEAD names, or `None` on a branch with no commit yet.
    pub(crate) async fn head(&self) -> Option<String> {
        self.commit("HEAD").await
    }

    /// The branch checked out, or `None` when HEAD names a commit itself.
    pub(crate) async fn branch(&self) -> Option<String> {
        let out = self.run(&["symbolic-ref", "-q", "--short", "HEAD"]).await;
        Some(String::from_utf8_lossy(&out.ok()?).trim().to_string())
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

    /// The last commit that changed `path`, or `None` when none holds it.
    pub(crate) async fn last_change(&self, path: &str) -> Result<Option<String>, String> {
        let out = self.run(&["log", "-1", "--format=%H", "--", path]).await?;
        let commit = String::from_utf8_lossy(&out).trim().to_string();
        Ok(Some(commit).filter(|commit| !commit.is_empty()))
    }

    /// The files of `commit` as one id.
    pub(crate) async fn tree_of(&self, commit: &str) -> Result<String, String> {
        let tree = format!("{commit}^{{tree}}");
        let out = self.run(&["rev-parse", "--verify", "-q", &tree]).await?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Whether the repository still holds the files `tree`.
    pub(crate) async fn holds(&self, tree: &str) -> bool {
        self.run(&["cat-file", "-e", tree]).await.is_ok()
    }

    /// The paths below the folder that differ between the files `tree` and those of `commit`, or
    /// the folder's as they are now, without what Git ignores.
    pub(crate) async fn differs(
        &self,
        tree: &str,
        commit: Option<&str>,
    ) -> Result<BTreeSet<String>, String> {
        let mut args = vec![
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--relative",
            tree,
        ];
        args.extend(commit);
        args.push("--");
        let mut out = self.run(&args).await?;
        if commit.is_none() {
            let added = ["ls-files", "--others", "--exclude-standard", "-z"];
            out.extend(self.run(&added).await?);
        }
        let paths = out.split(|b| *b == 0).filter(|path| !path.is_empty());
        Ok(paths
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect())
    }

    /// Whether `commit` is `of` or one of its ancestors.
    pub(crate) async fn reaches(&self, of: &str, commit: &str) -> bool {
        self.run(&["merge-base", "--is-ancestor", commit, of])
            .await
            .is_ok()
    }

    /// Every path `commit` changes against its first parent (against nothing
    /// for a root commit), a rename as both ends.
    pub(crate) async fn changes(&self, commit: &str) -> Result<Vec<Change>, String> {
        let parent = self.commit(&format!("{commit}^1")).await;
        self.between(parent.as_deref(), commit).await
    }

    /// Every path that differs from commit `from` (from nothing) to `commit`, a rename as both
    /// ends.
    pub(crate) async fn between(
        &self,
        from: Option<&str>,
        commit: &str,
    ) -> Result<Vec<Change>, String> {
        let mut args = vec!["diff-tree", "-r", "-z", "--no-renames", "--no-commit-id"];
        let trees: Vec<&str> = match from {
            Some(from) => vec![from, commit],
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
            args.extend(["--no-textconv", "--no-renames", "--relative", "--"]);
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
