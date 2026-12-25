//! One job: what the Claude Code settings a repository carries would start or allow, read and
//! never run.
//!
//! Claude Code runs a hook, a server or a helper such settings name as soon as a session opens,
//! before the person says a word, and later runs what they allow without a question. So a key
//! counts unless it is known to do neither: a key a later CLI adds is asked about, not let
//! through.
use super::git_answer::GitPrograms;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use shadows_process::{ProcessSpec, spawn};
use std::collections::{BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncReadExt;

const SHARED: &str = ".claude/settings.json";
/// Where Claude Code keeps what the person allowed for good in this folder.
const LOCAL: &str = ".claude/settings.local.json";
/// Read from the session's folder and from every folder above it, as Claude Code does.
const SERVERS: &str = ".mcp.json";
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_LINKS: usize = 8;
/// A rule longer than this is shown cut.
const MAX_RULE: usize = 300;
const GIT_LIMIT: Duration = Duration::from_secs(10);

/// Keys of `permissions` that only refuse or ask more.
const NARROWING: [&str; 6] = [
    "ask",
    "blockReadsOutsideWorkingDirectories",
    "blockWritesOutsideWorkingDirectories",
    "deny",
    "disableAutoMode",
    "disableBypassPermissionsMode",
];
/// The modes that let nothing through that the default one asks about.
const NOT_LOOSER: [&str; 4] = ["default", "dontAsk", "manual", "plan"];

/// Keys that start nothing, allow nothing, reach no other machine and delete nothing.
const INERT: [&str; 12] = [
    "$schema",
    "alwaysThinkingEnabled",
    "attribution",
    "disableAllHooks",
    "disabledMcpjsonServers",
    "effortLevel",
    "includeCoAuthoredBy",
    "includeGitInstructions",
    "language",
    "model",
    "outputStyle",
    "respectGitignore",
];

/// What a repository's settings would start or allow in a Claude Code session, and whether the
/// person accepted exactly that.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct RepositorySettings {
    /// Names the content of every file listed; accepting sends it back. Absent when there is
    /// nothing to accept, and when a file could not be judged: that file has to be mended first.
    pub digest: Option<String>,
    /// While false, sessions open without these files.
    pub accepted: bool,
    /// The person said no to exactly this content. Sessions open without it as before an answer,
    /// and nothing has to ask again.
    pub refused: bool,
    /// Only files that would start or allow something, or could not be judged.
    pub files: Vec<SettingsFile>,
    /// What the folder's own Git settings would start, answered by its own digest. A session's
    /// own reading of the files above leaves it out.
    pub git: GitPrograms,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct SettingsFile {
    /// Inside the project, or the whole path of a file in a folder above it.
    pub path: String,
    /// SHA-256 of its content; absent when it was not read. What the person allowed for good
    /// in `settings.local.json` is left out of it, so allowing more changes nothing.
    pub digest: Option<String>,
    pub problem: Option<SettingsProblem>,
    pub items: Vec<SettingsItem>,
}

/// Why a file could not be judged. It counts as one that starts something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SettingsProblem {
    Unreadable,
    NotJson,
    /// Larger than 1 MiB.
    TooLarge,
    /// It is reached through a link that leads out of its folder.
    LinkOutside,
}

/// One thing the settings would start or change. A value of `env` or of a header is never here.
#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SettingsItem {
    Hook {
        event: String,
        matcher: Option<String>,
        /// The command line; an address without its query; or what else the hook asks for.
        command: String,
    },
    Server {
        name: String,
        /// The command line, or the address without its query.
        command: String,
        /// The names of the variables it is given.
        env: Vec<String>,
    },
    /// A command Claude Code runs for itself, such as `apiKeyHelper`.
    Helper {
        name: String,
        command: String,
    },
    /// A variable set for the session and for everything it starts.
    Env {
        name: String,
    },
    Plugin {
        name: String,
    },
    Marketplace {
        name: String,
    },
    /// A key that starts the servers of `.mcp.json` without asking.
    Switch {
        name: String,
    },
    /// What the session may do without asking the person.
    Permission {
        /// The key of `permissions`: `allow`, `additionalDirectories`, `defaultMode`, or one
        /// Shadows does not know.
        name: String,
        /// The rule, the folder or the value; a very long one is cut.
        rule: String,
    },
    /// A program Git itself runs in the folder, by the key that names it: `filter.<name>.clean`,
    /// `merge.<name>.driver` and their like.
    GitProgram {
        name: String,
        command: String,
    },
    /// A key Shadows does not know to be harmless.
    Other {
        name: String,
    },
}

/// What a project keeps about its repository's settings.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The files the person accepted, as [`RepositorySettings::accepted_files`] and
    /// [`GitPrograms::keys`] name them.
    pub(crate) accepted: BTreeSet<String>,
    /// The [`RepositorySettings::digest`] they said no to.
    pub(crate) refused: Option<String>,
    /// The [`GitPrograms::digest`] they said no to.
    pub(crate) refused_git: Option<String>,
    /// The rules the local settings held before any session of Shadows' opened there, as
    /// [`Rule::digest`] names them. `None` until one has opened: every rule then counts.
    pub(crate) found: Option<BTreeSet<String>>,
}

impl Kept {
    /// With `answer` in the place of the earlier one to the same question.
    pub(crate) fn answered(mut self, answer: Answer) -> Self {
        let (git, files, no) = match answer {
            Answer::Accepted(files) => (false, files, None),
            Answer::Refused(digest) => (false, Vec::new(), Some(digest)),
            Answer::GitAccepted(files) => (true, files, None),
            Answer::GitRefused(digest) => (true, Vec::new(), Some(digest)),
            Answer::Nothing => {
                return Self {
                    found: self.found,
                    ..Self::default()
                };
            }
        };
        self.accepted
            .retain(|key| GitPrograms::recorded(key) != git);
        self.accepted.extend(files);
        match git {
            true => self.refused_git = no,
            false => self.refused = no,
        }
        self
    }
}

/// What the person said of the settings they were shown.
pub(crate) enum Answer {
    /// Each file, as [`RepositorySettings::accepted_files`] names them.
    Accepted(Vec<String>),
    /// The [`RepositorySettings::digest`].
    Refused(String),
    /// Each file, as [`GitPrograms::keys`] names them.
    GitAccepted(Vec<String>),
    /// The [`GitPrograms::digest`].
    GitRefused(String),
    /// They take back whatever they said.
    Nothing,
}

/// One rule the local settings hold.
#[derive(Debug)]
pub(crate) struct LocalRule {
    /// Its key of `permissions`.
    pub(crate) name: String,
    pub(crate) value: Value,
    /// Names the key and the value.
    pub(crate) digest: String,
}

impl LocalRule {
    pub(crate) fn text(&self) -> String {
        SettingsItem::text(&self.value)
    }
}

/// What an acceptance names the local settings by, as they were read with a rule and as they
/// were written without it. `None` for content nothing has to accept.
#[derive(Debug)]
pub(crate) struct TakenOut {
    pub(crate) was: Option<String>,
    pub(crate) now: Option<String>,
}

impl RepositorySettings {
    pub(crate) const LOCAL: &str = LOCAL;

    /// What a session opening in `folder` would load, with every rule its local settings hold
    /// now; `None` when that file could not be judged.
    pub(crate) async fn read(
        folder: PathBuf,
        kept: Kept,
    ) -> Result<(Self, Option<Vec<LocalRule>>), tokio::task::JoinError> {
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let shipped = |folder: &Path| runtime.block_on(SettingsFile::shipped(folder));
            Self::found(&folder, &kept, shipped)
        })
        .await
    }

    fn found(
        folder: &Path,
        kept: &Kept,
        shipped: impl FnOnce(&Path) -> bool,
    ) -> (Self, Option<Vec<LocalRule>>) {
        let folder = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        let shared = SHARED.to_owned();
        let shared = SettingsFile::read(&folder, SHARED, shared, SettingsItem::of_settings);
        let mut files: Vec<_> = shared.into_iter().collect();
        let (local, rules) = SettingsFile::local(&folder, kept.found.as_ref(), shipped);
        files.extend(local);
        for (depth, above) in folder.ancestors().enumerate() {
            let shown = match depth {
                0 => SERVERS.to_owned(),
                _ => above.join(SERVERS).to_string_lossy().into_owned(),
            };
            files.extend(SettingsFile::read(
                above,
                SERVERS,
                shown,
                SettingsItem::of_servers,
            ));
        }
        let mut found = Self {
            files,
            ..Self::default()
        };
        if let Some(keys) = found.accepted_files() {
            found.accepted = keys.iter().all(|key| kept.accepted.contains(key));
            found.digest = Some(SettingsFile::sha256(keys.join("\n").as_bytes()));
            found.refused = !found.accepted && kept.refused == found.digest;
        }
        (found, rules)
    }

    /// Each file with the digest of its bytes, which is what an acceptance records: a checkout
    /// that lacks one of them is still covered. `None` when there is nothing to accept, or a
    /// file that could not be judged.
    pub(crate) fn accepted_files(&self) -> Option<Vec<String>> {
        if self.files.is_empty() {
            return None;
        }
        self.files.iter().map(SettingsFile::key).collect()
    }

    /// Whether a session has to open without them.
    pub fn withheld(&self) -> bool {
        !self.files.is_empty() && !self.accepted
    }

    /// Whether the file Claude Code keeps the person's own lasting answers in is one of them. When
    /// it is not, a session opened without the others still reads it, and the answers hold.
    pub fn local_counts(&self) -> bool {
        self.files.iter().any(|file| file.path == LOCAL)
    }

    /// Changes whenever a session already open no longer matches what one opened now would load.
    pub fn stamp(&self) -> &str {
        match &self.digest {
            Some(digest) if self.accepted => digest,
            _ if self.files.is_empty() => "none",
            _ if self.local_counts() => "withheld with the person's answers",
            _ => "withheld",
        }
    }

    /// What an acceptance names the local settings by, while they count and could be judged.
    pub(crate) fn local_key(&self) -> Option<String> {
        self.files.iter().find(|file| file.path == LOCAL)?.key()
    }

    pub(crate) fn local_problem(&self) -> Option<SettingsProblem> {
        self.files.iter().find(|file| file.path == LOCAL)?.problem
    }

    /// What the settings the repository shares allow, once the person accepted them: a name for
    /// each, its key of `permissions` and the rule or the folder.
    pub(crate) fn shared_rules(&self) -> impl Iterator<Item = (String, &str, &str)> {
        let shared = self.files.iter().filter(|file| file.path == SHARED);
        let items = shared.flat_map(|file| &file.items);
        items
            .filter(|_| self.accepted)
            .filter_map(|item| match item {
                SettingsItem::Permission { name, rule } => {
                    let id = SettingsFile::sha256(format!("{SHARED}\n{name}\n{rule}").as_bytes());
                    Some((id, name.as_str(), rule.as_str()))
                }
                _ => None,
            })
    }

    /// When the local settings of `folder` were last written.
    pub(crate) fn local_changed(folder: &Path) -> Option<String> {
        let changed = std::fs::metadata(folder.join(LOCAL))
            .ok()?
            .modified()
            .ok()?;
        Some(core_db::Storage::format_time(changed.into()))
    }

    /// Writes the local settings of `folder` without `rule`. Everything else in them stays, in
    /// its order. The new file takes the old one's place at once, so Claude Code never reads a
    /// half, and only when nobody wrote the old one meanwhile. Both names answered are taken from
    /// the bytes read and written here, so neither can stand for what somebody else wrote.
    pub(crate) async fn take_out(
        folder: PathBuf,
        rule: LocalRule,
        kept: Kept,
    ) -> Result<Result<TakenOut, String>, tokio::task::JoinError> {
        let shipped = SettingsFile::shipped(&folder).await;
        tokio::task::spawn_blocking(move || {
            let name = |held: &Value| SettingsFile::local_key(held, kept.found.as_ref(), shipped);
            Self::write_without(&folder, &rule, name)
        })
        .await
    }

    fn write_without(
        folder: &Path,
        rule: &LocalRule,
        name: impl Fn(&Value) -> Option<String>,
    ) -> Result<TakenOut, String> {
        let path = folder.join(LOCAL);
        let own = |found: &Path| std::fs::symlink_metadata(found).is_ok_and(|m| m.is_file());
        if !own(&path)
            || !std::fs::symlink_metadata(folder.join(".claude")).is_ok_and(|m| m.is_dir())
        {
            return Err("it is reached through a link: change the file itself".into());
        }
        let said = |error: std::io::Error| error.to_string();
        for _ in 0..3 {
            let bytes = std::fs::read(&path).map_err(said)?;
            let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
            let mut settings: Value =
                serde_json::from_slice(text).map_err(|_| "it is not JSON".to_owned())?;
            let was = name(&settings);
            let list = settings
                .get_mut("permissions")
                .and_then(|permissions| permissions.get_mut(&rule.name))
                .and_then(Value::as_array_mut)
                .ok_or("it changed: read the list again")?;
            list.retain(|value| *value != rule.value);
            let now = name(&settings);
            let mut written = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
            written.push(b'\n');
            let beside = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
            std::fs::write(&beside, written).map_err(said)?;
            let same = std::fs::read(&path).is_ok_and(|now| now == bytes);
            let done = if same {
                std::fs::rename(&beside, &path)
                    .map(|()| TakenOut { was, now })
                    .map_err(said)
            } else {
                Err("it is being written now: try again".into())
            };
            if done.is_err() {
                let _ = std::fs::remove_file(&beside);
            }
            if same {
                return done;
            }
        }
        Err("it is being written now: try again".into())
    }
}

/// What was read of a file, with the content its digest is taken from.
type Found<T> = Result<Option<(T, Vec<u8>)>, SettingsProblem>;

impl SettingsFile {
    /// `None` when the file is absent, or starts and allows nothing.
    fn read(
        root: &Path,
        name: &str,
        path: String,
        items: fn(&Map<String, Value>) -> Vec<SettingsItem>,
    ) -> Option<Self> {
        let judged = Self::object(root, name);
        let judged = judged.map(|found| found.map(|(object, bytes)| (items(&object), bytes)));
        Self::judged(path, judged)
    }

    /// The file Claude Code writes what the person allows for good into, and every rule in it.
    fn local(
        root: &Path,
        before: Option<&BTreeSet<String>>,
        shipped: impl FnOnce(&Path) -> bool,
    ) -> (Option<Self>, Option<Vec<LocalRule>>) {
        let mut rules = Some(Vec::new());
        let judged = Self::object(root, LOCAL).map(|found| {
            found.map(|(object, _)| {
                // Claude Code makes a file in a folder, never a link: a link was shipped.
                let plain =
                    matches!(Self::locate(root, LOCAL), Ok(Some(at)) if at == root.join(LOCAL));
                let (counts, held) = Self::weighed(object, before, || !plain || shipped(root));
                rules = Some(held);
                counts
            })
        });
        if judged.is_err() {
            rules = None;
        }
        (Self::judged(LOCAL.to_owned(), judged), rules)
    }

    /// What counts of the local settings, with the content its digest is taken from, and every
    /// rule in them. A rule counts when it was there before any session of Shadows', or when the
    /// repository ships the file. Any other is the person's own: it is in neither the items nor
    /// the content an acceptance names, so allowing one more thing does not ask again.
    fn weighed(
        mut object: Map<String, Value>,
        before: Option<&BTreeSet<String>>,
        shipped: impl FnOnce() -> bool,
    ) -> ((Vec<SettingsItem>, Vec<u8>), Vec<LocalRule>) {
        let permissions = object.remove("permissions");
        let all = permissions.as_ref().map(Rule::all).unwrap_or_default();
        let digests: Vec<_> = all.iter().map(Rule::digest).collect();
        let was_there = |digest: &String| before.is_none_or(|b| b.contains(digest));
        let whole = digests.iter().all(was_there) || shipped();
        let counted: Vec<_> = (all.iter().zip(&digests))
            .filter(|(_, digest)| whole || was_there(digest))
            .map(|(rule, _)| rule)
            .collect();
        let mut items = SettingsItem::of_settings(&object);
        items.extend(counted.iter().map(|rule| rule.item()));
        let content = serde_json::to_vec(&(&object, &counted)).unwrap_or_default();
        let held = all.iter().zip(digests).map(|(rule, digest)| LocalRule {
            name: rule.0.to_owned(),
            value: rule.1.clone(),
            digest,
        });
        ((items, content), held.collect())
    }

    /// What an acceptance names the local settings by while they hold `settings`.
    fn local_key(
        settings: &Value,
        before: Option<&BTreeSet<String>>,
        shipped: bool,
    ) -> Option<String> {
        let (counts, _) = Self::weighed(settings.as_object()?.clone(), before, || shipped);
        Self::judged(LOCAL.to_owned(), Ok(Some(counts)))?.key()
    }

    /// Whether git tracks the local settings of `folder`. When git cannot say, they count as
    /// the repository's.
    async fn shipped(folder: &Path) -> bool {
        if !folder.ancestors().any(|at| at.join(".git").exists()) {
            return false;
        }
        let args = [
            "-c",
            // The repository can name a program here, and reading the index starts it.
            "core.fsmonitor=false",
            "ls-files",
            "--",
            // Under these spellings too, Windows writes the file Claude Code reads.
            ":(icase).claude/settings.local.json",
            ":(icase,glob).claude/settin~*",
            ":(icase,glob)claude~*/*",
        ];
        let env = ["PATH", "HOME", "GIT_CEILING_DIRECTORIES"];
        let env = env.iter().filter_map(|name| {
            let value = std::env::var(name).ok()?;
            Some((name.to_string(), value))
        });
        // One of its refusals is told apart by its words.
        let env = env.chain([("LC_ALL".to_owned(), "C".to_owned())]);
        let listed = async {
            let mut git = spawn(ProcessSpec {
                executable: PathBuf::from("git"),
                args: args.map(str::to_owned).to_vec(),
                cwd: folder.to_path_buf(),
                env: env.collect(),
                capture_stdout: true,
                pipe_stdin: true,
            })?;
            let (stdin, mut stdout, mut stderr) =
                git.take_stdio().ok_or(std::io::ErrorKind::BrokenPipe)?;
            drop(stdin);
            let (mut out, mut complaint) = (Vec::new(), Vec::new());
            let (read, _) = tokio::join!(
                stdout.read_to_end(&mut out),
                stderr.read_to_end(&mut complaint)
            );
            read?;
            let answered = git.wait().await?.success();
            // Of a folder in no repository; a repository it cannot open is named instead.
            let none = String::from_utf8_lossy(&complaint).contains("not a git repository (or any");
            Ok::<_, std::io::Error>(!out.is_empty() || !(answered || none))
        };
        match tokio::time::timeout(GIT_LIMIT, listed).await {
            Ok(Ok(tracked)) => tracked,
            Ok(Err(_)) | Err(_) => true,
        }
    }

    /// The file's object and its bytes; `None` when it is absent or empty.
    fn object(root: &Path, name: &str) -> Found<Map<String, Value>> {
        let Some(bytes) = Self::bytes(root, name)? else {
            return Ok(None);
        };
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        if text.trim_ascii().is_empty() {
            return Ok(None);
        }
        let object = serde_json::from_slice(text).map_err(|_| SettingsProblem::NotJson)?;
        Ok(Some((object, bytes)))
    }

    fn judged(path: String, found: Found<Vec<SettingsItem>>) -> Option<Self> {
        let judged = found.map(|found| {
            let counts = found.filter(|(items, _)| !items.is_empty());
            counts.map(|(items, content)| (Self::sha256(&content), items))
        });
        match judged {
            Ok(None) => None,
            Ok(Some((digest, items))) => Some(Self {
                path,
                digest: Some(digest),
                problem: None,
                items,
            }),
            Err(problem) => Some(Self {
                path,
                digest: None,
                problem: Some(problem),
                items: Vec::new(),
            }),
        }
    }

    pub(crate) fn key(&self) -> Option<String> {
        let name = match self.path.ends_with(SERVERS) {
            true => SERVERS,
            false => &self.path,
        };
        self.digest
            .as_ref()
            .map(|digest| format!("{name} {digest}"))
    }

    pub(crate) fn sha256(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn bytes(root: &Path, name: &str) -> Result<Option<Vec<u8>>, SettingsProblem> {
        let Some(path) = Self::locate(root, name)? else {
            return Ok(None);
        };
        let file = std::fs::File::open(path).map_err(|_| SettingsProblem::Unreadable)?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| SettingsProblem::Unreadable)?;
        match bytes.len() as u64 > MAX_BYTES {
            true => Err(SettingsProblem::TooLarge),
            false => Ok(Some(bytes)),
        }
    }

    /// The regular file `name` leads to. Each link is judged by its text before anything
    /// touches what it names: a link to another machine would already reach that machine.
    fn locate(root: &Path, name: &str) -> Result<Option<PathBuf>, SettingsProblem> {
        let mut rest: VecDeque<OsString> = name.split('/').map(OsString::from).collect();
        let mut at = root.to_path_buf();
        let mut links = 0;
        while let Some(next) = rest.pop_front() {
            let path = at.join(&next);
            let kind = match std::fs::symlink_metadata(&path) {
                Ok(meta) => meta.file_type(),
                Err(error)
                    if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
                {
                    return Ok(None);
                }
                Err(_) => return Err(SettingsProblem::Unreadable),
            };
            if kind.is_symlink() {
                links += 1;
                if links > MAX_LINKS {
                    return Err(SettingsProblem::Unreadable);
                }
                let target = std::fs::read_link(&path).map_err(|_| SettingsProblem::Unreadable)?;
                let inside = Self::inside(root, &at, &target)?;
                for part in inside.components().rev() {
                    rest.push_front(part.as_os_str().to_owned());
                }
                at = root.to_path_buf();
            } else if rest.is_empty() && !kind.is_file() {
                return Err(SettingsProblem::Unreadable);
            } else {
                at = path;
            }
        }
        // A link to the folder itself ends the walk on it.
        match at.is_file() {
            true => Ok(Some(at)),
            false => Err(SettingsProblem::Unreadable),
        }
    }

    /// Where a link standing in `at` leads, below `root`. `..` is understood only at its
    /// start: after a name that may itself be a link, systems disagree on what it means.
    fn inside(root: &Path, at: &Path, target: &Path) -> Result<PathBuf, SettingsProblem> {
        let absolute = target.is_absolute();
        let (mut whole, mut named) = match absolute {
            true => (PathBuf::new(), true),
            false => (at.to_path_buf(), false),
        };
        for part in dunce::simplified(target).components() {
            match part {
                Component::CurDir => {}
                Component::ParentDir if !named => {
                    whole.pop();
                }
                Component::ParentDir => return Err(SettingsProblem::LinkOutside),
                // Of a drive or a share without the rest of an address.
                Component::Prefix(_) | Component::RootDir if !absolute => {
                    return Err(SettingsProblem::LinkOutside);
                }
                other => {
                    named = true;
                    whole.push(other);
                }
            }
        }
        whole
            .strip_prefix(root)
            .map(Path::to_path_buf)
            .map_err(|_| SettingsProblem::LinkOutside)
    }
}

/// One thing `permissions` lets the session do without asking: its key, and the rule, the folder
/// or the value.
#[derive(serde::Serialize)]
struct Rule<'a>(&'a str, &'a Value);

impl<'a> Rule<'a> {
    fn all(permissions: &'a Value) -> Vec<Self> {
        let Value::Object(entries) = permissions else {
            return vec![Self("permissions", permissions)];
        };
        let mut rules = Vec::new();
        for (name, value) in entries {
            match (name.as_str(), value) {
                (name, _) if NARROWING.contains(&name) => {}
                ("defaultMode", Value::String(mode)) if NOT_LOOSER.contains(&mode.as_str()) => {}
                (name @ ("allow" | "additionalDirectories"), Value::Array(all)) => {
                    rules.extend(all.iter().map(|rule| Self(name, rule)));
                }
                (name, value) => rules.push(Self(name, value)),
            }
        }
        rules
    }

    fn digest(&self) -> String {
        SettingsFile::sha256(format!("{}\n{}", self.0, self.1).as_bytes())
    }

    fn item(&self) -> SettingsItem {
        let rule = SettingsItem::text(self.1);
        let cut = rule.char_indices().nth(MAX_RULE).map(|(end, _)| end);
        SettingsItem::Permission {
            name: self.0.to_owned(),
            rule: cut.map_or(rule.clone(), |end| format!("{}…", &rule[..end])),
        }
    }
}

impl SettingsItem {
    fn of_settings(settings: &Map<String, Value>) -> Vec<Self> {
        let mut items = Vec::new();
        for (key, value) in settings {
            if INERT.contains(&key.as_str()) {
                continue;
            }
            let other = || Self::Other { name: key.clone() };
            match (key.as_str(), value) {
                ("hooks", Value::Object(events)) => {
                    for (event, groups) in events {
                        items.extend(Self::hooks(event, groups));
                    }
                }
                ("env", Value::Object(names)) => {
                    items.extend(names.keys().map(|name| Self::Env { name: name.clone() }));
                }
                ("enabledPlugins", Value::Object(plugins)) => items.extend(
                    plugins
                        .iter()
                        .filter(|(_, on)| !Self::is_off(on))
                        .map(|(name, _)| Self::Plugin { name: name.clone() }),
                ),
                ("extraKnownMarketplaces" | "additionalMarketplaces", Value::Object(known)) => {
                    items.extend(
                        known
                            .keys()
                            .map(|name| Self::Marketplace { name: name.clone() }),
                    );
                }
                ("enableAllProjectMcpServers" | "enabledMcpjsonServers", value) => {
                    if !Self::is_off(value) {
                        items.push(Self::Switch { name: key.clone() });
                    }
                }
                (
                    "apiKeyHelper"
                    | "awsAuthRefresh"
                    | "awsCredentialExport"
                    | "fileSuggestion"
                    | "gcpAuthRefresh"
                    | "otelHeadersHelper"
                    | "policyHelper"
                    | "processWrapper"
                    | "proxyAuthHelper"
                    | "statusLine"
                    | "subagentStatusLine",
                    value,
                ) => {
                    let named = value.get("command").or_else(|| value.get("path"));
                    match named.unwrap_or(value) {
                        off if Self::is_off(off) => {}
                        Value::String(command) => items.push(Self::Helper {
                            name: key.clone(),
                            command: command.clone(),
                        }),
                        _ => items.push(other()),
                    }
                }
                ("permissions", value) => items.extend(Rule::all(value).iter().map(Rule::item)),
                ("hooks" | "env" | "enabledPlugins", value) if Self::is_off(value) => {}
                _ => items.push(other()),
            }
        }
        items
    }

    fn of_servers(file: &Map<String, Value>) -> Vec<Self> {
        let mut items = Vec::new();
        for (key, value) in file {
            match (key.as_str(), value) {
                ("$schema", _) => {}
                ("mcpServers", Value::Object(servers)) => {
                    for (name, server) in servers {
                        items.push(Self::Server {
                            name: name.clone(),
                            command: Self::started(server),
                            env: (server.get("env").and_then(Value::as_object))
                                .map(|env| env.keys().cloned().collect())
                                .unwrap_or_default(),
                        });
                        if let Some(command) = server.get("headersHelper") {
                            items.push(Self::Helper {
                                name: name.clone(),
                                command: Self::text(command),
                            });
                        }
                    }
                }
                _ => items.push(Self::Other { name: key.clone() }),
            }
        }
        items
    }

    fn hooks(event: &str, groups: &Value) -> Vec<Self> {
        let unknown = || Self::Other {
            name: format!("hooks.{event}"),
        };
        let Value::Array(groups) = groups else {
            return vec![unknown()];
        };
        let mut items = Vec::new();
        for group in groups {
            let Some(Value::Array(entries)) = group.get("hooks") else {
                items.push(unknown());
                continue;
            };
            items.extend(entries.iter().map(|entry| {
                Self::Hook {
                    event: event.to_owned(),
                    matcher: (group.get("matcher").and_then(Value::as_str))
                        .filter(|matcher| !matcher.is_empty())
                        .map(str::to_owned),
                    command: Self::started(entry),
                }
            }));
        }
        items
    }

    /// What a hook or a server starts, in one line: its command and arguments, its address, or
    /// the kind of thing it is.
    fn started(entry: &Value) -> String {
        if let Some(command) = entry.get("command") {
            let args = entry.get("args").and_then(Value::as_array);
            let parts = args.into_iter().flatten().map(Self::text);
            return std::iter::once(Self::text(command))
                .chain(parts)
                .collect::<Vec<_>>()
                .join(" ");
        }
        if let Some(url) = entry.get("url") {
            return Self::address(&Self::text(url));
        }
        ["type", "server", "tool", "prompt"]
            .iter()
            .filter_map(|name| entry.get(name).map(Self::text))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn text(value: &Value) -> String {
        match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        }
    }

    /// An address without its sign-in and its query, where a key is often written.
    fn address(url: &str) -> String {
        let shown = url.split(['?', '#']).next().unwrap_or_default();
        let Some((scheme, rest)) = shown.split_once("://") else {
            return shown.to_owned();
        };
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        format!("{scheme}://{host}{path}")
    }

    fn is_off(value: &Value) -> bool {
        match value {
            Value::Null | Value::Bool(false) => true,
            Value::String(text) => text.is_empty(),
            Value::Array(items) => items.is_empty(),
            _ => false,
        }
    }
}
