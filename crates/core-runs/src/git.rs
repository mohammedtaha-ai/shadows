//! One job: running git in a project's folder, through `shadows-process`.
//!
//! Each call is one `git` child with the folder as its working directory and
//! no shell between. Paths are relative to the project folder, with `/`.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use shadows_process::{ProcessSpec, spawn};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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

    /// The id of the file's own bytes; none for a link, or where there is no file.
    pub(crate) fn bytes(&self) -> Option<&str> {
        let hash = |id: &str| id.bytes().all(|byte| byte.is_ascii_hexdigit());
        Some(self.folder.as_str()).filter(|id| hash(id))
    }

    /// Whether the folder holds the same here, byte for byte.
    pub(crate) fn as_in_folder(&self, other: &Self) -> bool {
        self.folder == other.folder
    }

    /// The index entry, `<mode> <blob>`; none when the path is not in the index.
    pub(crate) fn staged(&self) -> Option<&String> {
        Some(&self.staged).filter(|entry| *entry != UNSTAGED)
    }
}

/// How `Git::differs` has git name what differs.
const RAW: [&str; 4] = ["-z", "--no-abbrev", "--no-renames", "--relative"];

/// One path that differs between two sides: the mode and the id of its file on each, None where
/// there is none. The id of a file that is in the folder only is not known.
struct Entry {
    then: Option<(String, String)>,
    now: Option<(String, String)>,
    /// Not in the middle of a merge.
    settled: bool,
}

type Entries = BTreeMap<String, Entry>;

impl Entry {
    /// Whether this edit of the folder could leave the file as the first side of `apart` has it,
    /// so that only its bytes can tell.
    fn needs_id(&self, apart: &Self) -> bool {
        match (&apart.then, &self.now) {
            // A plain file, and no link or repository of its own.
            (Some((then, _)), Some((now, _))) => {
                self.settled && then == now && now.starts_with("100")
            }
            _ => false,
        }
    }

    /// Whether this edit of the folder leaves the file as the first side of `apart` has it; `id`
    /// is that of the file now.
    fn brings_back(&self, apart: &Self, id: Option<&String>) -> bool {
        match (&apart.then, &self.now) {
            _ if !self.settled => false,
            (None, None) => true,
            (Some((mode, then)), Some((now, _))) => mode == now && Some(then) == id,
            _ => false,
        }
    }

    /// The records git gives with `RAW`, by the first tree of the pair each follows; those of a
    /// call that names no pair are under an empty name.
    fn read(out: &[u8]) -> Result<BTreeMap<String, Entries>, String> {
        fn until(end: u8, rest: &mut &[u8]) -> Result<String, String> {
            let (field, after) = rest
                .iter()
                .position(|b| *b == end)
                .map(|at| (&rest[..at], &rest[at + 1..]))
                .ok_or("git named a change in a way that cannot be read")?;
            *rest = after;
            Ok(String::from_utf8_lossy(field).into_owned())
        }
        let mut all: BTreeMap<String, Entries> = BTreeMap::new();
        let (mut tree, mut rest) = (String::new(), out);
        while let Some(first) = rest.first() {
            if *first != b':' {
                let pair = until(b'\n', &mut rest)?;
                tree = pair.split(' ').next().unwrap_or_default().to_string();
                continue;
            }
            let (record, path) = (until(0, &mut rest)?, until(0, &mut rest)?);
            let fields: Vec<&str> = record[1..].split(' ').collect();
            let [mode_then, mode_now, id_then, id_now, how] = fields[..] else {
                return Err(format!("git named a change as {record}"));
            };
            let side = |mode: &str, id: &str| {
                (mode != "000000").then(|| (mode.to_string(), id.to_string()))
            };
            let entries = all.entry(tree.clone()).or_default();
            let entry = Entry {
                then: side(mode_then, id_then),
                now: side(mode_now, id_now),
                // A path in the middle of a merge comes twice.
                settled: how != "U" && entries.get(&path).is_none_or(|entry| entry.settled),
            };
            entries.insert(path, entry);
        }
        Ok(all)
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
    /// Git's id of the bytes of each of `paths`, `deleted` for one with no file.
    pub(crate) async fn hash(&self, paths: &[String]) -> Result<Vec<(String, String)>, String> {
        let there = paths.iter().filter(|path| self.root.join(path).exists());
        let ids = self.ids(&["--no-filters"], there.collect()).await?;
        let id = |path: &String| ids.get(path).cloned().unwrap_or("deleted".into());
        Ok(paths.iter().map(|path| (path.clone(), id(path))).collect())
    }

    /// Git's id of the file at each of `paths`, taken as `how` says.
    async fn ids(
        &self,
        how: &[&str],
        paths: Vec<&String>,
    ) -> Result<HashMap<String, String>, String> {
        let mut ids = HashMap::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["hash-object"];
            args.extend(how);
            args.push("--");
            args.extend(chunk.iter().map(|path| path.as_str()));
            let out = self.run(&args).await?;
            let out = String::from_utf8_lossy(&out);
            let found = out.lines().map(|id| id.trim().to_string());
            ids.extend(chunk.iter().map(|path| path.to_string()).zip(found));
        }
        Ok(ids)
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
        self.run_fed(args, extra, &[]).await
    }

    /// `run_with`, with `input` on its standard input.
    async fn run_fed(
        &self,
        args: &[&str],
        extra: &[(&str, &str)],
        input: &[u8],
    ) -> Result<Vec<u8>, String> {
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
        let (mut stdin, mut stdout, mut stderr) = handle
            .take_stdio()
            .ok_or_else(|| "git's output could not be read".to_string())?;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let feed = async move {
            // A git that ends before it read all of it says why itself.
            let _ = stdin.write_all(input).await;
        };
        let ((), read_out, read_err) = tokio::join!(
            feed,
            stdout.read_to_end(&mut out),
            stderr.read_to_end(&mut err)
        );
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

    /// The tree each of `names` names, in their order; None for one the repository does not hold.
    /// A repository that cannot be read is an error, and never a tree that is gone.
    async fn trees(&self, names: &[&str]) -> Result<Vec<Option<String>>, String> {
        let input: String = names.iter().map(|name| format!("{name}\n")).collect();
        let args = ["cat-file", "--batch-check=%(objectname)"];
        let out = self.run_fed(&args, &[], input.as_bytes()).await?;
        let out = String::from_utf8_lossy(&out);
        let trees = out.lines().map(|line| match line.rsplit_once(' ') {
            None => Ok(Some(line.to_string())),
            Some((_, "missing")) => Ok(None),
            Some(_) => Err(format!("git cat-file: {line}")),
        });
        let trees = trees.collect::<Result<Vec<_>, _>>()?;
        match trees.len() == names.len() {
            true => Ok(trees),
            false => Err("git cat-file did not answer for every name".into()),
        }
    }

    /// For each tree of `names`, the paths below the folder that differ between it and the files of
    /// `commit`, or the folder's as they are now, without what Git ignores; None for a tree the
    /// repository no longer holds. The folder is read once, against one commit, and every tree is
    /// compared with that commit in one call: a hundred names start no more programs than two.
    pub(crate) async fn differs(
        &self,
        names: &BTreeSet<String>,
        commit: Option<&str>,
    ) -> Result<BTreeMap<String, Option<BTreeSet<String>>>, String> {
        if names.is_empty() {
            return Ok(BTreeMap::new());
        }
        let top = format!("{}^{{tree}}", commit.unwrap_or("HEAD"));
        let mut asked = vec![top.as_str()];
        asked.extend(names.iter().map(String::as_str));
        let mut trees = self.trees(&asked).await?;
        let top = trees.remove(0);
        let held: BTreeSet<&String> = trees.iter().flatten().collect();
        // A branch without a commit yet has no tree, and any other serves as well.
        let any = held.first().copied().filter(|_| commit.is_none());
        let middle = match top.as_ref().or(any) {
            Some(middle) => middle,
            None if held.is_empty() => {
                return Ok(names.iter().map(|n| (n.clone(), None)).collect());
            }
            None => return Err("git does not hold the commit to compare with".into()),
        };
        let folder = async {
            if commit.is_some() {
                return Ok::<(Entries, BTreeSet<String>), String>(Default::default());
            }
            let mut diff = vec!["diff", "--raw"];
            diff.extend(RAW);
            diff.extend([middle.as_str(), "--"]);
            let others = ["ls-files", "--others", "--exclude-standard", "-z"];
            let (edited, others) = tokio::try_join!(self.run(&diff), self.run(&others))?;
            let others = others.split(|b| *b == 0).filter(|path| !path.is_empty());
            let others = others.map(|path| String::from_utf8_lossy(path).into_owned());
            let edited = Entry::read(&edited)?.remove("").unwrap_or_default();
            Ok((edited, others.collect()))
        };
        let apart = async {
            let pairs = held.iter().filter(|tree| **tree != middle);
            let pairs: String = pairs.map(|tree| format!("{tree} {middle}\n")).collect();
            if pairs.is_empty() {
                return Ok(BTreeMap::new());
            }
            let mut diff = vec!["diff-tree", "--stdin", "-r"];
            diff.extend(RAW);
            Entry::read(&self.run_fed(&diff, &[], pairs.as_bytes()).await?)
        };
        let ((edited, others), apart) = tokio::try_join!(folder, apart)?;
        let unsure = edited.iter().filter(|(path, entry)| {
            let mut trees = apart.values().filter_map(|tree| tree.get(*path));
            trees.any(|tree| entry.needs_id(tree))
        });
        let ids = self.ids(&[], unsure.map(|(path, _)| path).collect());
        let ids = ids.await?;
        let none = Entries::new();
        let since = |tree: &String| {
            let apart = apart.get(tree).unwrap_or(&none);
            let only_edited = edited.keys().filter(|path| !apart.contains_key(*path));
            let differ = apart
                .iter()
                .filter(|(path, entry)| match edited.get(*path) {
                    None => true,
                    Some(edit) => !edit.brings_back(entry, ids.get(*path)),
                });
            let differ = differ.map(|(path, _)| path);
            (others.iter().chain(only_edited).chain(differ).cloned()).collect::<BTreeSet<_>>()
        };
        let since = trees.iter().map(|tree| tree.as_ref().map(since));
        Ok(names.iter().cloned().zip(since).collect())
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
    /// parent. Files that Git would write back with other bytes, such as other line endings, are
    /// kept with their own in one more commit, the last parent, for `write_bytes`. No file,
    /// branch or index entry of the project changes. A branch with no commit gets an empty first parent, so the first parent always tells what the work began from.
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
        let tree = self.tree_in(index).await?;
        if self.index_bytes(index, &tree, paths).await? {
            parents.push(self.record_index(index, &[&base], "Own bytes").await?);
        }
        let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
        self.record_tree(&tree, &parents, message).await
    }

    /// Gives the entries of `index` whose files have other bytes than `tree` keeps of them those
    /// bytes. Answers whether there was one.
    async fn index_bytes(
        &self,
        index: &[(&str, &str)],
        tree: &str,
        paths: &[String],
    ) -> Result<bool, String> {
        let kept = self.entries_at(Some(tree), paths).await?;
        let plain = |path: &&String| {
            let entry = kept.get(*path);
            entry.is_some_and(|entry| entry.starts_with("100"))
        };
        let files = paths.iter().filter(plain).collect();
        let ids = self.ids(&["-w", "--no-filters"], files).await?;
        let prefix = self.prefix().await.unwrap_or_default();
        let mut entries = String::new();
        for (path, id) in &ids {
            let (mode, blob) = kept[path].split_once(' ').unwrap_or_default();
            if blob != id {
                entries.push_str(&format!("{mode} {id}\t{prefix}{path}\0"));
            }
        }
        if entries.is_empty() {
            return Ok(false);
        }
        let args = ["update-index", "-z", "--index-info"];
        self.run_fed(&args, index, entries.as_bytes()).await?;
        Ok(true)
    }

    async fn tree_in(&self, index: &[(&str, &str)]) -> Result<String, String> {
        let tree = self.run_with(&["write-tree"], index).await?;
        Ok(String::from_utf8_lossy(&tree).trim().to_string())
    }

    async fn record_index(
        &self,
        index: &[(&str, &str)],
        parents: &[&str],
        message: &str,
    ) -> Result<String, String> {
        let tree = self.tree_in(index).await?;
        self.record_tree(&tree, parents, message).await
    }

    /// Commits `tree` in Shadows' name: a machine with no Git identity still records it.
    async fn record_tree(
        &self,
        tree: &str,
        parents: &[&str],
        message: &str,
    ) -> Result<String, String> {
        let text = |out: Vec<u8>| String::from_utf8_lossy(&out).trim().to_string();
        let mut args = vec!["commit-tree", tree, "-m", message];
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

    /// Gives the file that `write_file` wrote at `path` the bytes that `id` names, where Git
    /// wrote others. A copy from before a file's own bytes were kept has none under that id, and
    /// what Git wrote stays. Refused when somebody writes the file meanwhile.
    pub(crate) async fn write_bytes(&self, path: &str, id: &str) -> Result<(), String> {
        let at = self.root.join(path);
        let failed = |error: std::io::Error| format!("{path}: {error}");
        let written = tokio::fs::read(&at).await.map_err(failed)?;
        let Ok(bytes) = self.run(&["cat-file", "blob", id]).await else {
            return Ok(());
        };
        if written == bytes {
            return Ok(());
        }
        let replace = move || codebase::Codebase::replace_file(&at, &written, &bytes);
        let replaced = tokio::task::spawn_blocking(replace).await;
        match replaced.map_err(|error| format!("{path}: {error}"))? {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("{path} was changed meanwhile")),
            Err(error) => Err(failed(error)),
        }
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
    use super::*;

    struct Repo(PathBuf);

    impl Repo {
        fn new() -> Self {
            let name = format!("shadows-differs-{}", uuid::Uuid::new_v4());
            let root = std::env::temp_dir().join(name);
            std::fs::create_dir(&root).unwrap();
            let repo = Self(root);
            repo.git(&["init", "-q"]);
            repo.git(&["config", "core.autocrlf", "false"]);
            repo
        }

        fn git(&self, args: &[&str]) -> Vec<u8> {
            let mut git = std::process::Command::new("git");
            git.args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]);
            let out = git.args(args).current_dir(&self.0).output().unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            out.stdout
        }

        fn put(&self, files: &[(&str, &str)]) {
            for (path, text) in files {
                let path = self.0.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }

        fn commit(&self) -> String {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", "one"]);
            let tree = self.git(&["rev-parse", "HEAD^{tree}"]);
            String::from_utf8(tree).unwrap().trim().to_string()
        }

        /// What git says of one tree by itself.
        fn alone(&self, folder: &str, tree: &str) -> BTreeSet<String> {
            let mut out = Vec::new();
            let place = self.0.join(folder);
            let place = place.to_str().unwrap();
            for args in [
                &[
                    "diff",
                    "--name-only",
                    "-z",
                    "--no-renames",
                    "--relative",
                    tree,
                    "--",
                ][..],
                &["ls-files", "--others", "--exclude-standard", "-z"],
            ] {
                out.extend(self.git(&[&["-C", place], args].concat()));
            }
            let paths = String::from_utf8(out).unwrap();
            let paths = paths.split('\0').filter(|path| !path.is_empty());
            paths.map(String::from).collect()
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn many_trees_differ_from_the_folder_as_each_does_alone() {
        let repo = Repo::new();
        repo.put(&[
            (".gitignore", "*.log\n"),
            ("src/one.txt", "1\n"),
            ("src/a name.txt", "1\n"),
            ("src/\u{0637}\u{0644}\u{0628}.txt", "1\n"),
            ("src/leaves.txt", "1\n"),
            ("top.txt", "1\n"),
        ]);
        let mut trees = BTreeSet::from([repo.commit()]);
        repo.put(&[("src/one.txt", "2\n"), ("src/new.txt", "2\n")]);
        std::fs::remove_file(repo.0.join("src/leaves.txt")).unwrap();
        trees.insert(repo.commit());
        repo.put(&[
            ("src/one.txt", "3\n"),
            ("src/\u{0637}\u{0644}\u{0628}.txt", "3\n"),
            ("src/moved.txt", "3\n"),
        ]);
        trees.insert(repo.commit());
        // Back as the first had it, back as the second had it, edited, staged, gone, unknown to
        // git, and ignored.
        repo.put(&[
            ("src/one.txt", "1\n"),
            ("src/leaves.txt", "1\n"),
            ("src/a name.txt", "4\n"),
            ("src/staged.txt", "4\n"),
            ("src/unknown.txt", "4\n"),
            ("src/run.log", "4\n"),
        ]);
        repo.git(&["add", "src/staged.txt", "src/leaves.txt"]);
        std::fs::remove_file(repo.0.join("src/new.txt")).unwrap();
        std::fs::remove_file(repo.0.join("src/moved.txt")).unwrap();

        for folder in ["", "src"] {
            let git = Git::at(&repo.0.join(folder));
            let differs = git.differs(&trees, None).await.unwrap();
            assert_eq!(differs.len(), 3);
            for tree in &trees {
                let alone = repo.alone(folder, tree);
                assert_eq!(differs[tree].as_ref(), Some(&alone), "{folder} {tree}");
            }
        }
    }

    #[tokio::test]
    async fn a_tree_that_is_gone_is_told_from_a_repository_that_cannot_be_read() {
        let repo = Repo::new();
        repo.put(&[("one.txt", "1\n")]);
        let (kept, gone) = (repo.commit(), "1".repeat(40));
        let names = BTreeSet::from([kept.clone(), gone.clone()]);
        let differs = Git::at(&repo.0).differs(&names, None).await.unwrap();
        assert_eq!(differs[&gone], None);
        assert_eq!(differs[&kept], Some(BTreeSet::new()));

        // Broken, so that no repository above it is taken for this one.
        std::fs::remove_dir_all(repo.0.join(".git")).unwrap();
        std::fs::write(repo.0.join(".git"), "nothing git can follow").unwrap();
        assert!(Git::at(&repo.0).differs(&names, None).await.is_err());
    }
}
