//! One job: finding the programs a folder's own Git settings name, without starting one.
//!
//! `.git/config`, a file it includes, `config.worktree` and a submodule's settings are content of
//! the folder: an agent, or whoever made the folder, wrote them. What the person's own settings
//! name is theirs, and is not listed.
use super::git_answer::GitPrograms;
use super::repository_settings::{SettingsFile, SettingsItem, SettingsProblem};
use shadows_process::{ProcessSpec, spawn};
use std::collections::{BTreeMap, VecDeque};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncReadExt;

const LIMIT: Duration = Duration::from_secs(20);
/// A submodule's entry in the index.
const SUBMODULE: &[u8] = b"160000 ";

/// Calls that look at no file's content and write none.
const LOOK_AT_NO_FILE: [&str; 20] = [
    "check-ignore",
    "commit-tree",
    "config",
    "diff-tree",
    "for-each-ref",
    "init",
    "log",
    "ls-files",
    "ls-tree",
    "merge-base",
    "merge-file",
    "read-tree",
    "rev-list",
    "rev-parse",
    "show",
    "show-ref",
    "symbolic-ref",
    "update-ref",
    "var",
    "write-tree",
];

/// What `git lfs install --local` writes, with `--skip-smudge` too: whole commands, so that one
/// more word makes another command.
const LFS: [(&str, &[u8]); 5] = [
    ("filter.lfs.clean", b"git-lfs clean -- %f"),
    ("filter.lfs.smudge", b"git-lfs smudge -- %f"),
    ("filter.lfs.smudge", b"git-lfs smudge --skip -- %f"),
    ("filter.lfs.process", b"git-lfs filter-process"),
    ("filter.lfs.process", b"git-lfs filter-process --skip"),
];

/// One key as Git goes by it: of several values, the last.
struct Setting {
    value: Vec<u8>,
    /// The person's own settings do not say the same.
    of_folder: bool,
}

impl GitPrograms {
    /// Whether the call `git <args>` can start what a folder's own settings name. True for every
    /// call that is not known to start none. Shadows' calls leave out the diff programs, the
    /// hooks and the file watcher themselves.
    pub fn started_by(args: &[&str]) -> bool {
        let has = |any: &[&str]| args.iter().any(|arg| any.contains(arg));
        let known = match args.first() {
            Some(&"cat-file") => !has(&["--filters"]),
            Some(&"diff") => {
                // Two commits, and no file of the folder.
                let sides = args[1..].iter().take_while(|arg| **arg != "--");
                has(&["--cached"]) || sides.filter(|arg| !arg.starts_with('-')).count() > 1
            }
            Some(&"hash-object") => has(&["--no-filters", "--stdin"]),
            Some(&"update-index") => has(&["--index-info", "--cacheinfo", "--force-remove"]),
            Some(&"worktree") => args.get(1) != Some(&"add"),
            Some(name) => LOOK_AT_NO_FILE.contains(name),
            None => false,
        };
        !known
    }
}

/// One file for each settings file that names such a program. Empty when none does.
pub(crate) async fn read(folder: &Path) -> Vec<SettingsFile> {
    let mut files = Vec::new();
    let mut open = VecDeque::from([(folder.to_path_buf(), String::new())]);
    while let Some((folder, below)) = open.pop_front() {
        let path = format!("{below}.git/config");
        let (settings, submodules) = tokio::join!(settings(&folder), submodules(&folder));
        match (settings, submodules) {
            (Ok(settings), Ok(submodules)) => {
                files.extend(file(path, &settings));
                for (top, sub) in submodules {
                    let at = top.join(&sub);
                    // Git looks into one that is checked out only.
                    if at.join(".git").exists() {
                        open.push_back((at, format!("{below}{sub}/")));
                    }
                }
            }
            // No Git here, or no folder: nothing is started.
            (Err(error), _)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
            _ => files.push(SettingsFile {
                path,
                digest: None,
                problem: Some(SettingsProblem::Unreadable),
                items: Vec::new(),
            }),
        }
    }
    files
}

fn file(path: String, settings: &BTreeMap<String, Setting>) -> Option<SettingsFile> {
    let runs_lfs = settings.iter().any(|(name, setting)| {
        let command = setting.value.trim_ascii_start();
        name.starts_with("filter.")
            && (command.starts_with(b"git-lfs") || command.starts_with(b"git lfs"))
    });
    let mut content = Vec::new();
    let mut items = Vec::new();
    for (name, setting) in settings {
        let is_lfs = LFS.contains(&(name.as_str(), setting.value.as_slice()));
        if !setting.of_folder || is_lfs || !names_a_program(name, runs_lfs) {
            continue;
        }
        // The bytes, for two commands can look alike once shown as text.
        content.extend_from_slice(name.as_bytes());
        content.push(b'=');
        content.extend_from_slice(&setting.value);
        content.push(0);
        items.push(SettingsItem::GitProgram {
            name: name.clone(),
            command: String::from_utf8_lossy(&setting.value).into_owned(),
        });
    }
    (!items.is_empty()).then(|| SettingsFile {
        path,
        digest: Some(SettingsFile::sha256(&content)),
        problem: None,
        items,
    })
}

/// Whether Git starts the value of `name` when it looks at files, writes them or combines them.
/// Shadows' own calls switch off every other kind: hooks, the file watcher, the diff programs.
/// Git LFS, where it is used, starts programs of its own and fetches what is missing.
fn names_a_program(name: &str, runs_lfs: bool) -> bool {
    let Some((section, key)) = name.split_once('.') else {
        return false;
    };
    let last = key.rsplit('.').next().unwrap_or(key);
    match section {
        "filter" => matches!(last, "clean" | "smudge" | "process"),
        "merge" => key.contains('.') && last == "driver",
        "lfs" if runs_lfs => {
            key.starts_with("extension.") && matches!(last, "clean" | "smudge")
                || key.starts_with("customtransfer.") && matches!(last, "path" | "args")
        }
        "core" if runs_lfs => matches!(key, "sshcommand" | "askpass"),
        "credential" if runs_lfs => last == "helper",
        _ => false,
    }
}

/// Every setting Git goes by in `folder`; an empty command is none.
async fn settings(folder: &Path) -> std::io::Result<BTreeMap<String, Setting>> {
    let args = ["config", "--show-scope", "--show-origin", "-z", "--list"];
    let Some(listed) = ask(folder, &args).await? else {
        return Err(std::io::Error::other("Git cannot read the settings"));
    };
    let mut fields = listed.split(|byte| *byte == 0);
    let mut own: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut found: BTreeMap<String, Setting> = BTreeMap::new();
    while let (Some(scope), Some(_), Some(told)) = (fields.next(), fields.next(), fields.next()) {
        // A key without a value stands for true, which is no command.
        let mut told = told.splitn(2, |byte| *byte == b'\n');
        let name = String::from_utf8_lossy(told.next().unwrap_or_default()).into_owned();
        let value = told.next().unwrap_or(b"true").to_vec();
        let in_folder = matches!(scope, b"local" | b"worktree");
        let of_folder = in_folder && own.get(&name) != Some(&value);
        if !in_folder {
            own.insert(name.clone(), value.clone());
        }
        found.insert(name, Setting { value, of_folder });
    }
    found.retain(|_, setting| !setting.value.trim_ascii().is_empty());
    Ok(found)
}

/// The submodules the index of `folder` names, below the top of its checkout.
async fn submodules(folder: &Path) -> std::io::Result<Vec<(PathBuf, String)>> {
    // Where Git cannot list the index, it can look at no file either.
    let args = ["ls-files", "--full-name", "-s", "-z", "--", ":/"];
    let listed = ask(folder, &args).await?.unwrap_or_default();
    let mut named = Vec::new();
    for entry in listed.split(|byte| *byte == 0) {
        let at = entry.iter().position(|byte| *byte == b'\t');
        if let (true, Some(at)) = (entry.starts_with(SUBMODULE), at) {
            named.push(String::from_utf8_lossy(&entry[at + 1..]).into_owned());
        }
    }
    if named.is_empty() {
        return Ok(Vec::new());
    }
    let top = ask(folder, &["rev-parse", "--show-toplevel"]).await?;
    let top = top.ok_or_else(|| std::io::Error::other("Git does not say where its top is"))?;
    let top = PathBuf::from(String::from_utf8_lossy(&top).trim_end_matches(['\r', '\n']));
    Ok(named.into_iter().map(|sub| (top.clone(), sub)).collect())
}

/// What Git answers; none when it refuses.
async fn ask(folder: &Path, args: &[&str]) -> std::io::Result<Option<Vec<u8>>> {
    let env = ["PATH", "HOME", "XDG_CONFIG_HOME", "GIT_CEILING_DIRECTORIES"];
    let env = env.iter().filter_map(|name| {
        let value = std::env::var(name).ok()?;
        Some((name.to_string(), value))
    });
    let asked = async {
        let mut git = spawn(ProcessSpec {
            executable: PathBuf::from("git"),
            // The settings can name a file watcher, which reading the index starts.
            args: ["-c", "core.fsmonitor=false"]
                .iter()
                .chain(args)
                .map(|arg| arg.to_string())
                .collect(),
            cwd: folder.to_path_buf(),
            env: env.collect(),
            capture_stdout: true,
            pipe_stdin: true,
        })?;
        let (stdin, mut stdout, mut stderr) = git.take_stdio().ok_or(ErrorKind::BrokenPipe)?;
        drop(stdin);
        let (mut out, mut unheard) = (Vec::new(), tokio::io::sink());
        let (read, _) = tokio::join!(
            stdout.read_to_end(&mut out),
            tokio::io::copy(&mut stderr, &mut unheard)
        );
        read?;
        Ok::<_, std::io::Error>(git.wait().await?.success().then_some(out))
    };
    tokio::time::timeout(LIMIT, asked)
        .await
        .unwrap_or_else(|_| Err(ErrorKind::TimedOut.into()))
}
