//! One job: running Git for workspaces, through `shadows-process`.
//!
//! Each call is one `git` child with a built environment, no shell, no prompt, no hook and a
//! time limit. Every checkout of a repository shares one `.git`, so a hook or a setting an agent
//! put there would otherwise run inside Shadows' own commits and merges. A filter or a merge
//! driver named there cannot be left out without a false answer, so it waits for the person.
//! Paths go out and come back relative to the repository's top, with `/`.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use core_db::Storage;
use core_projects::{GitPrograms, ProjectId, Projects};
use shadows_process::{ProcessSpec, spawn};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::model::{ChangedFile, FileChange};

/// How many paths one call names: Windows bounds a command line's length.
const AT_ONCE: usize = 60;

/// For a call that reads, and for one that writes a folder's files.
const SHORT: Duration = Duration::from_secs(120);
const LONG: Duration = Duration::from_secs(900);

/// A submodule's entry: a commit of another repository, never a file.
const SUBMODULE: &str = "160000";

/// What Shadows' own calls set over the person's configuration, for that call only, as `-c`
/// does. Signing can wait for a passphrase; an automatic stash turns the person's edit into a
/// conflict; a submodule's checkout can reach the network.
const OVER: &[(&str, &str)] = &[
    ("commit.gpgsign", "false"),
    ("merge.autostash", "false"),
    ("submodule.recurse", "false"),
    ("core.safecrlf", "false"),
    ("merge.conflictstyle", "merge"),
    ("core.fsmonitor", "false"),
    ("gc.auto", "0"),
    ("maintenance.auto", "false"),
    // A hook named in the configuration runs whatever `core.hooksPath` is.
    ("hook.post-checkout.enabled", "false"),
    ("hook.post-merge.enabled", "false"),
    ("hook.pre-merge-commit.enabled", "false"),
    ("hook.pre-commit.enabled", "false"),
    ("hook.prepare-commit-msg.enabled", "false"),
    ("hook.commit-msg.enabled", "false"),
    ("hook.post-commit.enabled", "false"),
    ("hook.post-index-change.enabled", "false"),
    ("hook.reference-transaction.enabled", "false"),
    ("hook.pre-auto-gc.enabled", "false"),
];

const SHADOWS: (&str, &str) = ("Shadows", "shadows@localhost");

/// How Git tells a file it could not combine: the commit both come from, ours, theirs.
pub(crate) type Sides = [Option<Entry>; 3];

/// The address an agent's commits carry, so one that was never recorded is still known.
pub(crate) const AGENT_MAIL: &str = "agent@shadows.localhost";

#[derive(Debug, thiserror::Error)]
pub(crate) enum GitError {
    #[error("not a git repository")]
    NotRepository,
    #[error("the folder `{0}` is not there")]
    NoFolder(String),
    #[error("git could not run: {0}")]
    Start(String),
    #[error("git {0} took too long and was stopped")]
    TimedOut(String),
    #[error("git {command}: {message}")]
    Failed { command: String, message: String },
    #[error("a file's name is not valid UTF-8, so it cannot be compared")]
    NotUtf8,
    #[error("programs nobody accepted yet: {}", .0.join(", "))]
    Programs(Vec<String>),
}

struct Output {
    code: Option<i32>,
    out: Vec<u8>,
    err: String,
}

/// Where a folder stands in its repository.
pub(crate) struct Place {
    pub(crate) top: PathBuf,
    /// `""` at the top, `sub/` below it.
    pub(crate) prefix: String,
    /// The folder every checkout of the repository shares: one lock for all of them.
    pub(crate) common: String,
}

/// A file as a tree or the index holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) mode: String,
    pub(crate) blob: String,
}

/// One path that differs between two commits; a rename is two of them.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    pub(crate) path: String,
    pub(crate) old: Option<Entry>,
    pub(crate) new: Option<Entry>,
}

impl Change {
    /// Whether it is a file on the disk; a submodule's entry is not.
    pub(crate) fn on_disk(&self) -> bool {
        ![&self.old, &self.new]
            .into_iter()
            .flatten()
            .any(|entry| entry.mode == SUBMODULE)
    }
}

/// One line of `git status`.
pub(crate) struct Unsaved {
    index: u8,
    folder: u8,
    pub(crate) path: String,
}

impl Unsaved {
    pub(crate) fn ignored(&self) -> bool {
        self.index == b'!'
    }

    /// A repository somebody made inside: Git lists its folder and none of its files.
    pub(crate) fn nested(&self) -> bool {
        self.index == b'?' && self.path.ends_with('/')
    }
}

pub(crate) enum Merged {
    Clean(String),
    Conflict(Clash),
}

/// Two commits that change the same lines.
pub(crate) struct Clash {
    /// All that Git made of them, with its marks where it could write both versions of a text.
    pub(crate) tree: String,
    pub(crate) files: BTreeMap<String, Sides>,
}

impl Clash {
    pub(crate) fn names(self) -> Vec<String> {
        self.files.into_keys().collect()
    }
}

/// What `.gitattributes` says of a file's line ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EolRule {
    /// Nothing: the person's settings decide.
    None,
    /// It is text; with which ends it is written, the person's settings decide.
    Text,
    /// The very ends, or that no end is ever changed.
    Named,
}

/// How a file ends its lines: `lf`, `crlf`, `mixed`, `none`, or `-text` for no text.
pub(crate) struct Eol {
    pub(crate) index: String,
    pub(crate) folder: String,
    pub(crate) rule: EolRule,
}

/// The person's settings of line ends.
pub(crate) struct EolSetting {
    auto: Option<&'static str>,
    text: &'static str,
}

impl EolSetting {
    /// The ends Git writes a file with; none when it leaves it as it is.
    pub(crate) fn written(&self, is_text: bool) -> Option<&'static str> {
        self.auto.or(is_text.then_some(self.text))
    }
}

/// The name and address a commit is signed with.
#[derive(Debug, Clone)]
pub(crate) struct Who {
    pub(crate) name: String,
    pub(crate) mail: String,
}

/// One commit of a work, as Git tells it.
pub(crate) struct Logged {
    pub(crate) commit: String,
    pub(crate) name: String,
    pub(crate) mail: String,
    pub(crate) at: String,
    pub(crate) subject: String,
    pub(crate) files: Vec<String>,
}

/// Whose answer lets Git start the programs a folder's own settings name.
pub(crate) struct Trust {
    pub(crate) storage: Arc<Storage>,
    pub(crate) project: ProjectId,
}

pub(crate) struct Git {
    folder: PathBuf,
    trust: Trust,
    /// An empty folder of Shadows' own, in place of the repository's hooks.
    no_hooks: String,
    long_paths: bool,
}

fn line(out: Vec<u8>) -> Result<String, GitError> {
    let mut text = String::from_utf8(out).map_err(|_| GitError::NotUtf8)?;
    while text.ends_with(['\n', '\r']) {
        text.pop();
    }
    Ok(text)
}

/// The `\0` separated fields of an answer.
fn fields(out: Vec<u8>) -> Result<Vec<String>, GitError> {
    let text = String::from_utf8(out).map_err(|_| GitError::NotUtf8)?;
    let mut fields: Vec<String> = text.split('\0').map(str::to_string).collect();
    if fields.last().is_some_and(String::is_empty) {
        fields.pop();
    }
    Ok(fields)
}

/// `paths` as Git reads a list of them from its input.
fn listed<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<u8> {
    paths
        .into_iter()
        .flat_map(|path| path.bytes().chain([0]))
        .collect()
}

/// `entries` as Git reads them into an index; one without content is removed.
fn index_lines(entries: &[(&str, Option<&Entry>)]) -> Vec<u8> {
    let mut list = Vec::new();
    for (path, entry) in entries {
        let about = match entry {
            Some(entry) => format!("{} {}\t", entry.mode, entry.blob),
            None => format!("0 {}\t", "0".repeat(40)),
        };
        list.extend_from_slice(about.as_bytes());
        list.extend(listed([*path]));
    }
    list
}

/// Whether Shadows made this commit itself: it brings other commits together and is nobody's
/// work.
pub(crate) fn made_here(commit: &Logged) -> bool {
    commit.mail == SHADOWS.1
}

impl Git {
    pub(crate) fn at(folder: impl Into<PathBuf>, no_hooks: &Path, trust: Trust) -> Self {
        Self {
            folder: folder.into(),
            trust,
            no_hooks: no_hooks.to_string_lossy().into_owned(),
            long_paths: true,
        }
    }

    /// Long paths as the person set them, where a call writes a folder others will read: their
    /// own Git, or an agent's, would take a long file it cannot open for a deleted one.
    pub(crate) fn with_their_long_paths(mut self) -> Self {
        self.long_paths = false;
        self
    }

    /// Refused while the folder's own settings name a program nobody accepted. An agent can
    /// write those settings, and a program Git starts here runs outside every permission it has.
    /// Asked before each call, for one can be planted between two.
    pub(crate) async fn accepted(&self) -> Result<(), GitError> {
        let Trust { storage, project } = &self.trust;
        let found = Projects::git_programs(storage, project, &self.folder).await;
        let found = found.map_err(|error| GitError::Start(error.to_string()))?;
        if !found.waits() {
            return Ok(());
        }
        Err(GitError::Programs(found.named()))
    }

    async fn call(
        &self,
        args: &[&str],
        extra: &[(&str, &str)],
        input: &[u8],
        limit: Duration,
    ) -> Result<Output, GitError> {
        if !self.folder.is_dir() {
            return Err(GitError::NoFolder(self.folder.display().to_string()));
        }
        if GitPrograms::started_by(args) {
            // On the heap: every operation holds many such calls, one inside another.
            Box::pin(self.accepted()).await?;
        }
        // The child's environment is built, never inherited: Git needs to be found, to read
        // the person's identity and filters, and never to prompt or fetch.
        let mut vars: Vec<(String, String)> =
            ["PATH", "HOME", "XDG_CONFIG_HOME", "GIT_CEILING_DIRECTORIES"]
                .iter()
                .filter_map(|name| std::env::var(name).ok().map(|v| (name.to_string(), v)))
                .collect();
        for (name, value) in [
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_NO_LAZY_FETCH", "1"),
            ("GIT_OPTIONAL_LOCKS", "0"),
            // Some of its answers are told apart by their words.
            ("LC_ALL", "C"),
        ] {
            vars.push((name.into(), value.into()));
        }
        let mut over = OVER.to_vec();
        over.push(("core.hookspath", &self.no_hooks));
        if self.long_paths {
            over.push(("core.longpaths", "true"));
        }
        vars.push(("GIT_CONFIG_COUNT".into(), over.len().to_string()));
        for (at, (key, value)) in over.into_iter().enumerate() {
            vars.push((format!("GIT_CONFIG_KEY_{at}"), key.to_string()));
            vars.push((format!("GIT_CONFIG_VALUE_{at}"), value.to_string()));
        }
        vars.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        // A `*` in a file's name is that letter. One command reads names only, and refuses this.
        let literal = (args.first() != Some(&"check-ignore")).then_some("--literal-pathspecs");
        let argv = literal.iter().chain(args).map(|arg| arg.to_string());
        let mut handle = spawn(ProcessSpec {
            executable: PathBuf::from("git"),
            args: argv.collect(),
            cwd: self.folder.clone(),
            env: vars,
            capture_stdout: true,
            pipe_stdin: true,
        })
        .map_err(|error| GitError::Start(error.to_string()))?;
        let (mut stdin, mut stdout, mut stderr) = handle
            .take_stdio()
            .ok_or_else(|| GitError::Start("its output could not be read".into()))?;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let talk = async {
            let write = async move {
                // Git may answer without reading all of it; its exit says whether that is wrong.
                let _ = stdin.write_all(input).await;
                drop(stdin);
            };
            let ((), read, _) = tokio::join!(
                write,
                stdout.read_to_end(&mut out),
                stderr.read_to_end(&mut err)
            );
            read?;
            handle.wait().await
        };
        let Ok(status) = tokio::time::timeout(limit, talk).await else {
            let _ = handle.terminate_tree();
            let _ = tokio::time::timeout(Duration::from_secs(5), handle.wait()).await;
            let command = args.first().copied().unwrap_or_default();
            return Err(GitError::TimedOut(command.to_string()));
        };
        let status = status.map_err(|error| GitError::Start(error.to_string()))?;
        Ok(Output {
            code: status.code(),
            out,
            err: String::from_utf8_lossy(&err)
                .trim()
                .chars()
                .take(2000)
                .collect(),
        })
    }

    fn failed(args: &[&str], output: Output) -> GitError {
        GitError::Failed {
            command: args.first().copied().unwrap_or_default().to_string(),
            message: output.err,
        }
    }

    async fn run_with(
        &self,
        args: &[&str],
        extra: &[(&str, &str)],
        input: &[u8],
        limit: Duration,
    ) -> Result<Vec<u8>, GitError> {
        let output = self.call(args, extra, input, limit).await?;
        match output.code {
            Some(0) => Ok(output.out),
            _ => Err(Self::failed(args, output)),
        }
    }

    async fn run(&self, args: &[&str]) -> Result<Vec<u8>, GitError> {
        self.run_with(args, &[], &[], SHORT).await
    }

    /// A question Git answers with its exit: yes, no, or an error.
    async fn asks(&self, args: &[&str]) -> Result<bool, GitError> {
        let output = self.call(args, &[], &[], SHORT).await?;
        match output.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(Self::failed(args, output)),
        }
    }

    /// Runs a call that writes an index. One that finds it locked by another program's call,
    /// such as the person's own commit, is tried again; the lock is never removed.
    async fn run_on_index(
        &self,
        args: &[&str],
        extra: &[(&str, &str)],
        input: &[u8],
    ) -> Result<Vec<u8>, GitError> {
        let mut wait = Duration::from_millis(200);
        loop {
            match self.run_with(args, extra, input, LONG).await {
                Err(GitError::Failed { message, .. })
                    if message.contains("index.lock") && wait < Duration::from_secs(3) =>
                {
                    tokio::time::sleep(wait).await;
                    wait *= 2;
                }
                done => return done,
            }
        }
    }

    /// Where the folder stands, or why it is in no repository.
    pub(crate) async fn place(&self) -> Result<Place, GitError> {
        let args = [
            "rev-parse",
            "--path-format=absolute",
            "--show-toplevel",
            "--git-common-dir",
            "--show-prefix",
        ];
        let out = match self.run(&args).await {
            Err(GitError::Failed { message, .. })
                if message.contains("not a git repository")
                    || message.contains("must be run in a work tree") =>
            {
                return Err(GitError::NotRepository);
            }
            other => String::from_utf8(other?).map_err(|_| GitError::NotUtf8)?,
        };
        let mut lines = out.lines();
        let top = PathBuf::from(lines.next().unwrap_or_default());
        let common = PathBuf::from(lines.next().unwrap_or_default());
        let prefix = lines.next().unwrap_or_default().to_string();
        let common = dunce::canonicalize(&common).unwrap_or(common);
        Ok(Place {
            top,
            prefix,
            common: common.to_string_lossy().into_owned(),
        })
    }

    /// The full name of the branch checked out here; none when HEAD is on a bare commit.
    pub(crate) async fn branch(&self) -> Result<Option<String>, GitError> {
        let args = ["symbolic-ref", "-q", "HEAD"];
        let output = self.call(&args, &[], &[], SHORT).await?;
        match output.code {
            Some(0) => line(output.out).map(Some),
            Some(1) => Ok(None),
            _ => Err(Self::failed(&args, output)),
        }
    }

    /// The commit `name` names, or none.
    pub(crate) async fn commit(&self, name: &str) -> Result<Option<String>, GitError> {
        let wanted = format!("{name}^{{commit}}");
        let args = ["rev-parse", "--verify", "-q", &wanted];
        let output = self.call(&args, &[], &[], SHORT).await?;
        match output.code {
            Some(0) => line(output.out).map(Some),
            // 128 is an id whose object this repository does not have.
            Some(1 | 128) => Ok(None),
            _ => Err(Self::failed(&args, output)),
        }
    }

    pub(crate) async fn tree(&self, commit: &str) -> Result<String, GitError> {
        let wanted = format!("{commit}^{{tree}}");
        line(self.run(&["rev-parse", "--verify", &wanted]).await?)
    }

    /// Whether `commit` is `of` or one of its ancestors.
    pub(crate) async fn reaches(&self, of: &str, commit: &str) -> Result<bool, GitError> {
        self.asks(&["merge-base", "--is-ancestor", commit, of])
            .await
    }

    pub(crate) async fn subject(&self, commit: &str) -> Result<String, GitError> {
        let args = ["log", "-1", "--no-show-signature", "--format=%s", commit];
        Ok(String::from_utf8_lossy(&self.run(&args).await?)
            .trim()
            .to_string())
    }

    /// How many commits `tips` have that none of `not` has.
    pub(crate) async fn count(&self, tips: &[&str], not: &[&str]) -> Result<u32, GitError> {
        let mut args = vec!["rev-list", "--count"];
        args.extend(tips);
        args.push("--not");
        args.extend(not);
        let text = line(self.run(&args).await?)?;
        text.parse().map_err(|_| GitError::Failed {
            command: "rev-list".into(),
            message: format!("`{text}` is not a count"),
        })
    }

    /// The commits from `base` to `tip`, oldest first.
    pub(crate) async fn log(&self, base: &str, tip: &str) -> Result<Vec<Logged>, GitError> {
        let range = format!("{base}..{tip}");
        let mut args = vec!["log", "--reverse", "--topo-order", "--no-show-signature"];
        // Of a merge, only the files somebody changed while they made it.
        args.extend(["-z", "--name-only", "--no-renames", "-c"]);
        args.extend(["--format=%x1e%H%x1f%an%x1f%ae%x1f%aI%x1f%s%x1f", &range]);
        let out = self.run(&args).await?;
        // A commit's text can be in any encoding; a letter that is not UTF-8 is shown as such.
        let text = String::from_utf8_lossy(&out).into_owned();
        Ok(text
            .split('\u{1e}')
            .filter_map(|record| {
                let mut parts = record.splitn(6, '\u{1f}').map(str::to_string);
                Some(Logged {
                    commit: parts.next().filter(|commit| !commit.is_empty())?,
                    name: parts.next()?,
                    mail: parts.next()?,
                    at: parts.next()?,
                    subject: parts.next()?,
                    files: (parts.next()?.split('\0'))
                        .map(|name| name.trim_start_matches('\n').to_string())
                        .filter(|name| !name.is_empty())
                        .collect(),
                })
            })
            .collect())
    }

    /// Combines two commits without a folder. `base` replaces the commit they both come from.
    pub(crate) async fn combine(
        &self,
        ours: &str,
        theirs: &str,
        base: Option<&str>,
    ) -> Result<Merged, GitError> {
        let base = base.map(|base| format!("--merge-base={base}"));
        let mut args = vec!["merge-tree", "--write-tree", "-z", "--no-messages"];
        args.extend(base.as_deref());
        args.extend([ours, theirs]);
        let output = self.call(&args, &[], &[], LONG).await?;
        let clean = match output.code {
            Some(0) => true,
            Some(1) => false,
            _ => return Err(Self::failed(&args, output)),
        };
        let mut told = fields(output.out)?.into_iter();
        let tree = told.next().filter(|tree| !tree.is_empty());
        let tree = tree.ok_or_else(|| GitError::Failed {
            command: "merge-tree".into(),
            message: "it named no tree".into(),
        })?;
        if clean {
            return Ok(Merged::Clean(tree));
        }
        let mut files: BTreeMap<String, Sides> = BTreeMap::new();
        for record in told {
            let Some((about, path)) = record.split_once('\t') else {
                continue;
            };
            let sides = files.entry(path.to_string()).or_default();
            if let [mode, blob, stage] = about.split(' ').collect::<Vec<_>>()[..]
                && let Some(side) = stage.parse::<usize>().ok().and_then(|at| at.checked_sub(1))
                && let Some(side) = sides.get_mut(side)
            {
                let (mode, blob) = (mode.to_string(), blob.to_string());
                *side = Some(Entry { mode, blob });
            }
        }
        Ok(Merged::Conflict(Clash { tree, files }))
    }

    /// `tree` with each of `entries` in it, or without the file where there is none.
    pub(crate) async fn with_entries(
        &self,
        tree: &str,
        entries: &[(&str, Option<&Entry>)],
    ) -> Result<String, GitError> {
        let index = Scratch::new();
        let own = [("GIT_INDEX_FILE", index.text.as_str())];
        self.run_with(&["read-tree", tree], &own, &[], SHORT)
            .await?;
        let args = ["update-index", "-z", "--index-info"];
        self.run_with(&args, &own, &index_lines(entries), SHORT)
            .await?;
        line(self.run_with(&["write-tree"], &own, &[], SHORT).await?)
    }

    /// The content of each file named as `commit:path`, as Git holds it; none for one that is
    /// not there.
    pub(crate) async fn contents(
        &self,
        names: &[String],
    ) -> Result<Vec<Option<Vec<u8>>>, GitError> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let broken = || GitError::Failed {
            command: "cat-file".into(),
            message: "its answer is cut short".into(),
        };
        let args = ["cat-file", "--batch=%(objecttype) %(objectsize)", "-z"];
        let list = listed(names.iter().map(String::as_str));
        let out = self.run_with(&args, &[], &list, LONG).await?;
        let (mut rest, mut found) = (&out[..], Vec::new());
        for name in names {
            // One that is not there is told by its name, which can hold any letter.
            let missing = format!("{name} missing\n");
            if let Some(after) = rest.strip_prefix(missing.as_bytes()) {
                rest = after;
                found.push(None);
                continue;
            }
            let end = rest.iter().position(|byte| *byte == b'\n');
            let (about, after) = rest.split_at(end.ok_or_else(broken)?);
            let size = std::str::from_utf8(about).ok();
            let size = size.and_then(|about| about.rsplit_once(' ')?.1.parse::<usize>().ok());
            let size = size.ok_or_else(broken)?;
            let text = after.get(1..size + 1).ok_or_else(broken)?;
            found.push(Some(text.to_vec()));
            rest = after.get(size + 2..).ok_or_else(broken)?;
        }
        Ok(found)
    }

    /// Records `tree` as a commit no branch holds yet. `by` is who wrote it; Shadows makes it.
    pub(crate) async fn record(
        &self,
        tree: &str,
        parents: &[&str],
        message: &str,
        by: Option<&Who>,
    ) -> Result<String, GitError> {
        let mut args = vec!["commit-tree", tree, "-m", message];
        for parent in parents {
            args.extend(["-p", *parent]);
        }
        let signed = Self::signed(by);
        line(self.run_with(&args, &signed, &[], SHORT).await?)
    }

    fn signed(by: Option<&Who>) -> [(&str, &str); 4] {
        let (name, mail) = by.map_or(SHADOWS, |who| (who.name.as_str(), who.mail.as_str()));
        [
            ("GIT_AUTHOR_NAME", name),
            ("GIT_AUTHOR_EMAIL", mail),
            ("GIT_COMMITTER_NAME", SHADOWS.0),
            ("GIT_COMMITTER_EMAIL", SHADOWS.1),
        ]
    }

    /// The person, as their own Git names them here.
    pub(crate) async fn person(&self) -> Who {
        let known = self.run(&["var", "GIT_AUTHOR_IDENT"]).await.ok();
        known
            .and_then(|out| {
                let text = line(out).ok()?;
                let (name, rest) = text.split_once(" <")?;
                let (mail, _) = rest.split_once('>')?;
                Some(Who {
                    name: name.to_string(),
                    mail: mail.to_string(),
                })
            })
            .unwrap_or_else(|| Who {
                name: "Person".into(),
                mail: "person@localhost".into(),
            })
    }

    /// Sets `name` to `commit`; `was` is what it must hold now, empty for nothing.
    pub(crate) async fn set_ref(
        &self,
        name: &str,
        commit: &str,
        was: Option<&str>,
    ) -> Result<(), GitError> {
        let mut args = vec!["update-ref", name, commit];
        args.extend(was);
        self.run(&args).await.map(|_| ())
    }

    /// Removes `name`, only while it holds `was`.
    pub(crate) async fn drop_ref(&self, name: &str, was: &str) -> Result<(), GitError> {
        self.run(&["update-ref", "-d", name, was]).await.map(|_| ())
    }

    /// Removes `name`, whatever it holds; one that is not there is fine.
    pub(crate) async fn forget_ref(&self, name: &str) -> Result<(), GitError> {
        self.run(&["update-ref", "-d", name]).await.map(|_| ())
    }

    /// Every path that differs between two commits, a rename as both ends.
    pub(crate) async fn between(&self, old: &str, new: &str) -> Result<Vec<Change>, GitError> {
        let args = ["diff-tree", "-r", "-z", "--raw", "--no-renames", old, new];
        let mut fields = fields(self.run(&args).await?)?.into_iter().peekable();
        Ok(Self::raw(&mut fields))
    }

    /// The changes `--raw` tells, two fields each, up to the first that is no such field.
    fn raw(fields: &mut Peekable<std::vec::IntoIter<String>>) -> Vec<Change> {
        let mut changes = Vec::new();
        while let Some(about) = fields.next_if(|field| field.starts_with(':')) {
            let Some(path) = fields.next() else { break };
            let about: Vec<&str> = about.trim_start_matches(':').split(' ').collect();
            let [old_mode, new_mode, old_blob, new_blob, _] = about[..] else {
                continue;
            };
            let entry = |mode: &str, blob: &str| {
                (mode != "000000").then(|| Entry {
                    mode: mode.to_string(),
                    blob: blob.to_string(),
                })
            };
            changes.push(Change {
                old: entry(old_mode, old_blob),
                new: entry(new_mode, new_blob),
                path,
            });
        }
        changes
    }

    /// `between`, as a person reads it: each file with its lines.
    pub(crate) async fn changed(&self, old: &str, new: &str) -> Result<Vec<ChangedFile>, GitError> {
        let mut args = vec!["diff-tree", "-r", "-z", "--raw", "--numstat"];
        args.extend(["--no-renames", old, new]);
        // Every file's entries come first, then every file's lines.
        let mut fields = fields(self.run(&args).await?)?.into_iter().peekable();
        let changes = Self::raw(&mut fields);
        let mut lines = HashMap::new();
        for record in fields {
            let mut parts = record.splitn(3, '\t');
            if let (Some(added), Some(removed), Some(path)) =
                (parts.next(), parts.next(), parts.next())
            {
                let counts = (added.parse::<u32>().ok(), removed.parse::<u32>().ok());
                lines.insert(path.to_string(), counts);
            }
        }
        Ok(changes
            .into_iter()
            .map(|change| {
                let (added, removed) = lines.get(&change.path).copied().unwrap_or_default();
                ChangedFile {
                    change: match (&change.old, &change.new) {
                        (None, _) => FileChange::Added,
                        (_, None) => FileChange::Deleted,
                        _ => FileChange::Modified,
                    },
                    path: change.path,
                    added,
                    removed,
                }
            })
            .collect())
    }

    /// Everything uncommitted below this folder, and what Git ignores when `ignored`. An
    /// ignored folder is one line.
    pub(crate) async fn unsaved(&self, ignored: bool) -> Result<Vec<Unsaved>, GitError> {
        let mut args = vec!["status", "--porcelain=v1", "-z", "-uall", "--no-renames"];
        if ignored {
            args.push("--ignored=matching");
        }
        args.extend(["--", "."]);
        Ok(fields(self.run(&args).await?)?
            .into_iter()
            .filter(|record| record.len() > 3)
            .map(|record| Unsaved {
                index: record.as_bytes()[0],
                folder: record.as_bytes()[1],
                path: record[3..].to_string(),
            })
            .collect())
    }

    /// Commits what is `unsaved` here on the branch checked out, written `by`, or by the person
    /// as their own Git names them. None when there is nothing. A repository somebody made
    /// inside is no file of this one.
    pub(crate) async fn commit_all(
        &self,
        unsaved: &[Unsaved],
        message: &str,
        by: Option<Who>,
    ) -> Result<Option<String>, GitError> {
        if unsaved.iter().all(Unsaved::nested) {
            return Ok(None);
        }
        let by = match by {
            Some(by) => by,
            None => self.person().await,
        };
        // A staged removal is in neither place any more, and Git refuses to be told of it.
        let paths = unsaved
            .iter()
            .filter(|one| !one.nested() && !(one.index == b'D' && one.folder == b' '))
            .map(|one| one.path.as_str());
        self.stage(paths, &[]).await?;
        if self.asks(&["diff", "--cached", "--quiet"]).await? {
            return Ok(None);
        }
        let args = ["commit", "-q", "--no-verify", "-m", message];
        self.run_on_index(&args, &Self::signed(Some(&by)), &[])
            .await?;
        self.commit("HEAD").await
    }

    async fn stage<'a>(
        &self,
        paths: impl Iterator<Item = &'a str>,
        extra: &[(&str, &str)],
    ) -> Result<(), GitError> {
        let list = listed(paths);
        if list.is_empty() {
            return Ok(());
        }
        let mut args = vec!["add", "-A", "--pathspec-from-file=-"];
        args.push("--pathspec-file-nul");
        self.run_on_index(&args, extra, &list).await.map(|_| ())
    }

    /// Everything here that is in no commit, as a commit on HEAD that no branch holds, and how
    /// many files that is. Nothing here changes. `also` is another commit it must keep alive.
    /// Content that was staged and then changed again is a parent of its own.
    pub(crate) async fn snapshot(
        &self,
        also: Option<&str>,
        message: &str,
        by: &Who,
    ) -> Result<Option<(String, u32)>, GitError> {
        let Some(head) = self.commit("HEAD").await? else {
            return Ok(None);
        };
        let unsaved = self.unsaved(false).await?;
        let index = Scratch::new();
        let own = [("GIT_INDEX_FILE", index.text.as_str())];
        self.run_with(&["read-tree", &head], &own, &[], SHORT)
            .await?;
        // A file staged as new and then removed is in neither HEAD nor the folder.
        let paths = unsaved
            .iter()
            .filter(|one| !one.nested() && !(one.index == b'A' && one.folder == b'D'))
            .map(|one| one.path.as_str());
        self.stage(paths, &own).await?;
        let tree = line(self.run_with(&["write-tree"], &own, &[], SHORT).await?)?;
        let was = self.tree(&head).await?;
        let mut parents = vec![head.clone()];
        if let Some(also) = also
            && !self.reaches(&head, also).await?
        {
            parents.push(also.to_string());
        }
        // An index in the middle of a merge has no tree; the folder's own content is above.
        if let Ok(staged) = self.run(&["write-tree"]).await {
            let staged = line(staged)?;
            if staged != tree && staged != was {
                let commit = self
                    .record(&staged, &[&head], "Staged content", Some(by))
                    .await?;
                parents.push(commit);
            }
        }
        let files = unsaved.iter().filter(|one| !one.nested()).count() as u32;
        if tree == was && parents.len() == 1 {
            return Ok(Some((head, files)));
        }
        let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
        let kept = self.record(&tree, &parents, message, Some(by)).await?;
        Ok(Some((kept, files)))
    }

    /// The files among `paths` that `commit` holds.
    pub(crate) async fn entries(
        &self,
        commit: &str,
        paths: &[&str],
    ) -> Result<HashMap<String, Entry>, GitError> {
        let mut entries = HashMap::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["ls-tree", "-r", "-z", commit, "--"];
            args.extend(chunk);
            for record in fields(self.run(&args).await?)? {
                let Some((about, path)) = record.split_once('\t') else {
                    continue;
                };
                if let [mode, _, blob] = about.split(' ').collect::<Vec<_>>()[..] {
                    let (mode, blob) = (mode.to_string(), blob.to_string());
                    entries.insert(path.to_string(), Entry { mode, blob });
                }
            }
        }
        Ok(entries)
    }

    /// The submodules of `commit`.
    pub(crate) async fn submodules(&self, commit: &str) -> Result<Vec<String>, GitError> {
        let out = self.run(&["ls-tree", "-r", "-z", commit]).await?;
        Ok(fields(out)?
            .into_iter()
            .filter(|record| record.starts_with(SUBMODULE))
            .filter_map(|record| record.split_once('\t').map(|(_, path)| path.to_string()))
            .collect())
    }

    /// How the index holds each of `paths`; one in the middle of a merge has the mode `merge`.
    pub(crate) async fn staged(&self, paths: &[&str]) -> Result<HashMap<String, Entry>, GitError> {
        let mut entries = HashMap::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["ls-files", "-s", "-z", "--"];
            args.extend(chunk);
            for record in fields(self.run(&args).await?)? {
                let Some((about, path)) = record.split_once('\t') else {
                    continue;
                };
                if let [mode, blob, stage] = about.split(' ').collect::<Vec<_>>()[..] {
                    let mode = if stage == "0" { mode } else { "merge" };
                    let (mode, blob) = (mode.to_string(), blob.to_string());
                    entries.insert(path.to_string(), Entry { mode, blob });
                }
            }
        }
        Ok(entries)
    }

    /// How each of `paths` ends its lines, in the index and in the folder.
    pub(crate) async fn eols(&self, paths: &[&str]) -> Result<HashMap<String, Eol>, GitError> {
        let mut found = HashMap::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["ls-files", "--eol", "-z", "--"];
            args.extend(chunk);
            for record in fields(self.run(&args).await?)? {
                let Some((about, path)) = record.split_once('\t') else {
                    continue;
                };
                let (ends, rule) = about.split_once("attr/").unwrap_or((about, ""));
                let mut ends = ends
                    .split_whitespace()
                    .map(|end| match end.split_once('/') {
                        Some((_, end)) => end.to_string(),
                        None => String::new(),
                    });
                let eol = Eol {
                    index: ends.next().unwrap_or_default(),
                    folder: ends.next().unwrap_or_default(),
                    rule: match rule.trim() {
                        "" => EolRule::None,
                        rule if rule.contains("eol=") || rule.contains("-text") => EolRule::Named,
                        _ => EolRule::Text,
                    },
                };
                found.insert(path.to_string(), eol);
            }
        }
        Ok(found)
    }

    pub(crate) async fn eol_setting(&self) -> Result<EolSetting, GitError> {
        let args = ["config", "-z", "--get-regexp", r"^core\.(autocrlf|eol)$"];
        let output = self.call(&args, &[], &[], SHORT).await?;
        let told = match output.code {
            Some(0) => fields(output.out)?,
            Some(1) => Vec::new(),
            _ => return Err(Self::failed(&args, output)),
        };
        let native = if cfg!(windows) { "crlf" } else { "lf" };
        let mut setting = EolSetting {
            auto: None,
            text: native,
        };
        for one in told {
            // A key without a value stands for true.
            let (key, value) = one.split_once('\n').unwrap_or((&one, "true"));
            let value = value.to_ascii_lowercase();
            match (key, value.as_str()) {
                ("core.autocrlf", "input") => setting.auto = Some("lf"),
                ("core.autocrlf", "true" | "yes" | "on" | "1") => setting.auto = Some("crlf"),
                ("core.autocrlf", _) => setting.auto = None,
                (_, "lf") => setting.text = "lf",
                (_, "crlf") => setting.text = "crlf",
                _ => setting.text = native,
            }
        }
        Ok(setting)
    }

    /// Has Git compare the files whose entries remember nothing, and remember them.
    pub(crate) async fn look_again(&self) -> Result<(), GitError> {
        let args = ["update-index", "-q", "--refresh"];
        self.run_on_index(&args, &[], &[]).await.map(|_| ())
    }

    /// Those of `paths` Git would not write over. It takes a file for edited when its size is
    /// not the one it remembers, even with the same content, as after an editor that changed
    /// nothing but the line ends.
    pub(crate) async fn taken_for_edited(&self, paths: &[&str]) -> Result<Vec<String>, GitError> {
        let mut edited = Vec::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec![
                "status",
                "--porcelain=v1",
                "-z",
                "-uno",
                "--no-renames",
                "--",
            ];
            args.extend(chunk);
            for record in fields(self.run(&args).await?)? {
                edited.extend(record.get(3..).map(str::to_string));
            }
        }
        Ok(edited)
    }

    /// The files among `paths` the person's sparse checkout leaves out of the folder.
    async fn left_out(&self, paths: &[&str]) -> Result<HashSet<String>, GitError> {
        let mut out = HashSet::new();
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["ls-files", "-t", "-z", "--"];
            args.extend(chunk);
            for record in fields(self.run(&args).await?)? {
                out.extend(record.strip_prefix("S ").map(str::to_string));
            }
        }
        Ok(out)
    }

    /// The files among `paths` that the folder does not hold as `commit` does, a missing one
    /// included. Every path is one of `commit`'s. Git compares them through an index of our
    /// own, so a mark in the person's index that hides an edit hides nothing here, and a file
    /// written with other line ends is the same file.
    pub(crate) async fn differing(
        &self,
        commit: &str,
        paths: &[&str],
    ) -> Result<HashSet<String>, GitError> {
        let mut differ = HashSet::new();
        if paths.is_empty() {
            return Ok(differ);
        }
        let index = Scratch::new();
        let own = [("GIT_INDEX_FILE", index.text.as_str())];
        self.run_with(&["read-tree", commit], &own, &[], SHORT)
            .await?;
        for chunk in paths.chunks(AT_ONCE) {
            let mut args = vec!["diff", "--name-only", "-z", "--no-ext-diff"];
            args.extend(["--no-textconv", "--no-renames", "--"]);
            args.extend(chunk);
            differ.extend(fields(self.run_with(&args, &own, &[], LONG).await?)?);
        }
        if !differ.is_empty() {
            let left_out = self.left_out(paths).await?;
            differ.retain(|path| {
                let gone = std::fs::symlink_metadata(self.folder.join(path)).is_err();
                !(gone && left_out.contains(path))
            });
        }
        Ok(differ)
    }

    /// Writes `paths` in the folder as `commit` has them. No index of the person's is touched.
    pub(crate) async fn write_files(&self, commit: &str, paths: &[&str]) -> Result<(), GitError> {
        self.write_below("", commit, paths).await
    }

    /// Writes `paths` below `folder` as `commit` would have them in this checkout.
    pub(crate) async fn write_files_in(
        &self,
        commit: &str,
        paths: &[&str],
        folder: &Path,
    ) -> Result<(), GitError> {
        let folder = folder.to_string_lossy().replace('\\', "/");
        self.write_below(&format!("{folder}/"), commit, paths).await
    }

    async fn write_below(
        &self,
        prefix: &str,
        commit: &str,
        paths: &[&str],
    ) -> Result<(), GitError> {
        if paths.is_empty() {
            return Ok(());
        }
        let index = Scratch::new();
        let own = [("GIT_INDEX_FILE", index.text.as_str())];
        self.run_with(&["read-tree", commit], &own, &[], SHORT)
            .await?;
        let below = format!("--prefix={prefix}");
        let mut args = vec!["checkout-index", "-f", "-q", "-z", "--stdin"];
        if !prefix.is_empty() {
            args.push(&below);
        }
        let list = listed(paths.iter().copied());
        self.run_with(&args, &own, &list, LONG).await.map(|_| ())
    }

    /// What changed from the file `base` to `one` and to `other`, in one; none when they change
    /// the same lines, or are no text.
    pub(crate) async fn merge_file(
        &self,
        one: &Path,
        base: &Path,
        other: &Path,
    ) -> Result<Option<Vec<u8>>, GitError> {
        let files = [one, base, other].map(|file| file.to_string_lossy().into_owned());
        let mut args = vec!["merge-file", "-p", "-q", "--"];
        args.extend(files.iter().map(String::as_str));
        let output = self.call(&args, &[], &[], SHORT).await?;
        Ok((output.code == Some(0)).then_some(output.out))
    }

    /// `path` as Git writes it from `commit` into this folder.
    pub(crate) async fn as_written(&self, commit: &str, path: &str) -> Result<Vec<u8>, GitError> {
        let wanted = format!("{commit}:{path}");
        self.run(&["cat-file", "--filters", &wanted]).await
    }

    /// Sets the person's index entry of each path, or removes it. A set entry remembers nothing
    /// of the file on the disk, so Git's next look compares the content.
    pub(crate) async fn set_index(
        &self,
        entries: &[(&str, Option<&Entry>)],
    ) -> Result<(), GitError> {
        if entries.is_empty() {
            return Ok(());
        }
        let args = ["update-index", "-z", "--index-info"];
        self.run_on_index(&args, &[], &index_lines(entries))
            .await
            .map(|_| ())
    }

    /// Every file below `folder` that the index does not have, ignored or not.
    pub(crate) async fn others(&self, folder: &str) -> Result<Vec<String>, GitError> {
        fields(self.run(&["ls-files", "-o", "-z", "--", folder]).await?)
    }

    /// Those of `paths` that Git ignores here.
    pub(crate) async fn ignored(&self, paths: &[String]) -> Result<HashSet<String>, GitError> {
        if paths.is_empty() {
            return Ok(HashSet::new());
        }
        let args = ["check-ignore", "-z", "--stdin"];
        // Behind `./`, a name that begins with `:` is a name.
        let named: Vec<String> = paths.iter().map(|path| format!("./{path}")).collect();
        let list = listed(named.iter().map(String::as_str));
        let output = self.call(&args, &[], &list, SHORT).await?;
        match output.code {
            Some(0) => Ok(fields(output.out)?
                .into_iter()
                .filter_map(|name| name.strip_prefix("./").map(str::to_string))
                .collect()),
            Some(1) => Ok(HashSet::new()),
            _ => Err(Self::failed(&args, output)),
        }
    }

    /// Moves the branch checked out here to `commit`, which must be ahead of it, and its files
    /// with it. Git refuses when that would overwrite what the person did not commit.
    pub(crate) async fn fast_forward(&self, commit: &str) -> Result<(), GitError> {
        let mut args = vec!["merge", "--ff-only", "--no-overwrite-ignore"];
        // A branch can carry merge options of the person's own; these come after them. That only
        // signed commits come in can be their rule, so it stays.
        args.extend(["--no-autostash", "--no-squash"]);
        args.extend(["--no-stat", "-q", commit]);
        self.run_on_index(&args, &[], &[]).await.map(|_| ())
    }

    /// Makes `top` a checkout of `commit`, on the new branch `branch` or on none.
    pub(crate) async fn add_worktree(
        &self,
        top: &str,
        commit: &str,
        branch: Option<&str>,
    ) -> Result<(), GitError> {
        let mut args = vec!["worktree", "add", "-q"];
        match branch {
            Some(branch) => args.extend(["--no-track", "-b", branch]),
            None => args.push("--detach"),
        }
        args.extend([top, commit]);
        self.run_with(&args, &[], &[], LONG).await.map(|_| ())
    }

    /// Whether any folder has the branch `name` checked out.
    pub(crate) async fn checked_out(&self, name: &str) -> Result<bool, GitError> {
        let args = ["for-each-ref", "--format=%(worktreepath)", name];
        Ok(!line(self.run(&args).await?)?.is_empty())
    }

    /// Forgets the checkout at `top`, whose folder is gone. One Git never knew is no error.
    pub(crate) async fn forget_worktree(&self, top: &str) -> Result<(), GitError> {
        let args = ["worktree", "remove", "--force", "--force", top];
        match self.run(&args).await {
            Err(GitError::Failed { message, .. }) if message.contains("is not a working tree") => {
                Ok(())
            }
            done => done.map(|_| ()),
        }
    }

    /// Whether `top` is a checkout of the repository at `common`, made at that very path. Read
    /// from its files, so a half-made one is told too, and never by asking Git inside a folder
    /// that may not be one: it would answer for a repository further up.
    pub(crate) fn is_worktree(top: &Path, common: &str) -> bool {
        let read = || {
            let link = top.join(".git");
            let text = std::fs::read_to_string(&link).ok()?;
            let admin = top.join(text.trim().strip_prefix("gitdir:")?.trim());
            let admin = dunce::canonicalize(admin).ok()?;
            let trees = dunce::canonicalize(Path::new(common).join("worktrees")).ok()?;
            let back = std::fs::read_to_string(admin.join("gitdir")).ok()?;
            let back = dunce::canonicalize(admin.join(back.trim())).ok()?;
            Some(admin.parent()? == trees && back == dunce::canonicalize(&link).ok()?)
        };
        read().unwrap_or(false)
    }
}

/// An index file of Shadows' own, outside every project, gone when dropped.
struct Scratch {
    path: PathBuf,
    text: String,
}

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("shadows-index-{}", uuid::Uuid::new_v4()));
        // Git resolves a relative one against the folder it runs in.
        let path = std::path::absolute(&path).unwrap_or(path);
        Self {
            text: path.to_string_lossy().into_owned(),
            path,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
