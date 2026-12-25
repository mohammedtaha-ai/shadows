//! One job: what the Claude Code settings a repository carries would start, read and never run.
//!
//! Claude Code runs a hook, a server or a helper such settings name as soon as a session opens,
//! before the person says a word. So a key counts unless it is known to start nothing: a key a
//! later CLI adds is asked about, not let through.
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

const SETTINGS: [&str; 2] = [".claude/settings.json", ".claude/settings.local.json"];
/// Read from the session's folder and from every folder above it, as Claude Code does.
const SERVERS: &str = ".mcp.json";
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_LINKS: usize = 8;

/// Keys that start nothing, reach no other machine and delete nothing.
const INERT: [&str; 13] = [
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
    "permissions",
    "respectGitignore",
];

/// What a repository's settings would start in a Claude Code session, and whether the person
/// accepted exactly that.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct RepositorySettings {
    /// Names the content of every file listed; accepting sends it back. Absent when nothing
    /// would start, and when a file could not be judged: that file has to be mended first.
    pub digest: Option<String>,
    /// While false, sessions open without these files.
    pub accepted: bool,
    /// Only files that would start something, or could not be judged.
    pub files: Vec<SettingsFile>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, utoipa::ToSchema)]
pub struct SettingsFile {
    /// Inside the project, or the whole path of a file in a folder above it.
    pub path: String,
    /// SHA-256 of its bytes; absent when it was not read.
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
    /// A key Shadows does not know to be harmless.
    Other {
        name: String,
    },
}

impl RepositorySettings {
    /// What a session opening in `folder` would load. `accepted` holds the files the person
    /// accepted, as [`Self::accepted_files`] names them.
    pub(crate) fn read(folder: &Path, accepted: &BTreeSet<String>) -> Self {
        let folder = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        let mut files: Vec<_> = SETTINGS
            .iter()
            .filter_map(|name| {
                SettingsFile::read(&folder, name, (*name).to_owned(), SettingsItem::of_settings)
            })
            .collect();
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
            found.accepted = keys.iter().all(|key| accepted.contains(key));
            found.digest = Some(SettingsFile::sha256(keys.join("\n").as_bytes()));
        }
        found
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

    /// Changes whenever a session already open no longer matches what one opened now would load.
    pub fn stamp(&self) -> &str {
        match &self.digest {
            Some(digest) if self.accepted => digest,
            _ if self.files.is_empty() => "none",
            _ => "withheld",
        }
    }
}

impl SettingsFile {
    /// `None` when the file is absent or starts nothing.
    fn read(
        root: &Path,
        name: &str,
        path: String,
        items: fn(&Map<String, Value>) -> Vec<SettingsItem>,
    ) -> Option<Self> {
        let judged = Self::bytes(root, name).and_then(|bytes| {
            let Some(bytes) = bytes else {
                return Ok(None);
            };
            let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
            if text.trim_ascii().is_empty() {
                return Ok(None);
            }
            let object: Map<String, Value> =
                serde_json::from_slice(text).map_err(|_| SettingsProblem::NotJson)?;
            let items = items(&object);
            Ok((!items.is_empty()).then(|| (Self::sha256(&bytes), items)))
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

    fn key(&self) -> Option<String> {
        let name = match self.path.ends_with(SERVERS) {
            true => SERVERS,
            false => &self.path,
        };
        self.digest
            .as_ref()
            .map(|digest| format!("{name} {digest}"))
    }

    fn sha256(bytes: &[u8]) -> String {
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
