//! One job: finding the programs Shadows runs, so that nobody types their paths.
//!
//! A program is taken from `PATH` or from the place its own installer puts it. The current
//! folder is never looked in, nor a `PATH` entry that means it: a project may hold a file named
//! `node`, and Shadows is often started inside a project. What the person names by hand wins,
//! and does not come through here.
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Where the pinned adapter is, below a folder that has one.
const ADAPTER: &str =
    "harness/claude/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Node,
    Claude,
    Codex,
    Adapter,
}

impl Program {
    pub fn name(self) -> &'static str {
        match self {
            Program::Node => "Node.js",
            Program::Claude => "Claude Code",
            Program::Codex => "Codex",
            Program::Adapter => "the Claude adapter",
        }
    }

    /// What a person runs to get it on this system.
    pub fn install(self) -> &'static str {
        match self {
            Program::Node if cfg!(windows) => "winget install OpenJS.NodeJS.LTS",
            Program::Node if cfg!(target_os = "macos") => "brew install node",
            Program::Node => "Install Node.js 22 or later from https://nodejs.org/en/download",
            Program::Claude if cfg!(windows) => "irm https://claude.ai/install.ps1 | iex",
            Program::Claude => "curl -fsSL https://claude.ai/install.sh | bash",
            Program::Codex => "npm install -g @openai/codex",
            Program::Adapter => "npm ci --omit=optional, in Shadows' harness/claude folder",
        }
    }
}

/// What the search reads of this machine. A test gives its own.
pub struct Machine {
    path: OsString,
    home: Option<PathBuf>,
    /// Another variable of the environment, such as `APPDATA`.
    variable: fn(&str) -> Option<PathBuf>,
    current: Option<PathBuf>,
    /// Folders that may hold Shadows' own `harness` folder, first one first.
    shadows: Vec<PathBuf>,
}

impl Machine {
    /// This machine; `data` are Shadows' own folders, where it may have installed the adapter.
    pub fn this(data: &[PathBuf]) -> Self {
        // A link in a `bin` folder is followed to the program. Not on Windows, where the answer
        // is a verbatim path that Node does not take.
        let beside = std::env::current_exe()
            .and_then(|exe| {
                if cfg!(windows) {
                    Ok(exe)
                } else {
                    exe.canonicalize()
                }
            })
            .unwrap_or_default();
        let shadows = data.iter().cloned();
        let shadows = shadows.chain(beside.ancestors().skip(1).map(Path::to_path_buf));
        let user = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let variable = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        Self {
            path: std::env::var_os("PATH").unwrap_or_default(),
            home: variable(user),
            variable,
            current: std::env::current_dir().ok(),
            shadows: shadows.collect(),
        }
    }

    pub fn find(&self, program: Program) -> Option<PathBuf> {
        match program {
            Program::Adapter => self
                .shadows
                .iter()
                .map(|folder| folder.join(ADAPTER))
                .find(|entry| entry.is_absolute() && entry.is_file()),
            Program::Node => self.named("node", &self.node_places()),
            Program::Claude => self
                .named("claude", &self.claude_places())
                .or_else(|| self.packaged(&["@anthropic-ai/claude-code/bin/claude.exe"])),
            Program::Codex => {
                let named = self.named("codex", &self.codex_places());
                // npm's `codex` is a script that starts this program: Shadows runs it itself.
                named
                    .filter(|found| Self::is_native(found))
                    .or_else(|| self.packaged(&Self::codex_packages()))
            }
        }
    }

    /// `name` on `PATH` or in one of `places`, as a program the system starts by itself. A
    /// `.cmd` that npm writes on Windows is not one.
    fn named(&self, name: &str, places: &[PathBuf]) -> Option<PathBuf> {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let listed: Vec<_> = std::env::split_paths(&self.path).collect();
        let mut folders = listed.iter().chain(places);
        folders.find_map(|folder| self.program_in(folder, &file))
    }

    fn program_in(&self, folder: &Path, file: &str) -> Option<PathBuf> {
        let here = |folder: &Path| {
            let same = |current: &Path| match (current.canonicalize(), folder.canonicalize()) {
                (Ok(current), Ok(folder)) => current == folder,
                _ => false,
            };
            (self.current.as_deref()).is_some_and(|current| current == folder || same(current))
        };
        if !folder.is_absolute() || here(folder) {
            return None;
        }
        Some(folder.join(file)).filter(|path| is_program(path))
    }

    fn below_home(&self, parts: &[&str]) -> Vec<PathBuf> {
        let Some(home) = &self.home else {
            return Vec::new();
        };
        parts.iter().map(|part| home.join(part)).collect()
    }

    fn below(&self, variable: &str, parts: &[&str]) -> Vec<PathBuf> {
        let Some(folder) = (self.variable)(variable) else {
            return Vec::new();
        };
        parts.iter().map(|part| folder.join(part)).collect()
    }

    fn node_places(&self) -> Vec<PathBuf> {
        if cfg!(windows) {
            let mut places = self.below("ProgramFiles", &["nodejs"]);
            places.extend(self.below("LOCALAPPDATA", &["Programs/nodejs"]));
            places.extend((self.variable)("NVM_SYMLINK"));
            places.extend(newest(self.below("APPDATA", &["nvm"]), ""));
            places.extend(newest(
                self.below("APPDATA", &["fnm/node-versions"]),
                "installation",
            ));
            places.extend(
                self.below_home(&["scoop/apps/nodejs-lts/current", "scoop/apps/nodejs/current"]),
            );
            return places;
        }
        let mut places = common();
        places.extend(newest(self.below_home(&[".nvm/versions/node"]), "bin"));
        places.extend(newest(
            self.below_home(&[
                ".local/share/fnm/node-versions",
                "Library/Application Support/fnm/node-versions",
            ]),
            "installation/bin",
        ));
        places.extend(newest(
            self.below_home(&[".volta/tools/image/node", ".asdf/installs/nodejs"]),
            "bin",
        ));
        places
    }

    fn claude_places(&self) -> Vec<PathBuf> {
        let mut places = self.below_home(&[".local/bin", ".claude/local"]);
        if !cfg!(windows) {
            places.extend(common());
        }
        places
    }

    fn codex_places(&self) -> Vec<PathBuf> {
        let mut places = self.below_home(&[".local/bin"]);
        if cfg!(windows) {
            places.extend(self.below("LOCALAPPDATA", &["Programs/OpenAI/Codex/bin"]));
        } else {
            places.extend(common());
        }
        places
    }

    /// A program inside a package npm installed for everything on this machine.
    fn packaged(&self, inside: &[&str]) -> Option<PathBuf> {
        let mut roots = self.below("APPDATA", &["npm/node_modules"]);
        if let Some(node) = self.find(Program::Node)
            && let Some(folder) = node.parent()
        {
            roots.push(folder.join("node_modules"));
            roots.extend(folder.parent().map(|up| up.join("lib/node_modules")));
        }
        roots.extend(self.below_home(&[".npm-global/lib/node_modules"]));
        roots
            .iter()
            .flat_map(|root| inside.iter().map(move |part| root.join(part)))
            .find(|path| is_program(path))
    }

    fn codex_packages() -> [&'static str; 2] {
        if cfg!(all(windows, target_arch = "aarch64")) {
            [
                concat!(
                    "@openai/codex/node_modules/",
                    "@openai/codex-win32-arm64/vendor/aarch64-pc-windows-msvc/bin/codex.exe"
                ),
                "@openai/codex-win32-arm64/vendor/aarch64-pc-windows-msvc/bin/codex.exe",
            ]
        } else if cfg!(windows) {
            [
                concat!(
                    "@openai/codex/node_modules/",
                    "@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"
                ),
                "@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe",
            ]
        } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            [
                concat!(
                    "@openai/codex/node_modules/",
                    "@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex"
                ),
                "@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex",
            ]
        } else if cfg!(target_os = "macos") {
            [
                concat!(
                    "@openai/codex/node_modules/",
                    "@openai/codex-darwin-x64/vendor/x86_64-apple-darwin/bin/codex"
                ),
                "@openai/codex-darwin-x64/vendor/x86_64-apple-darwin/bin/codex",
            ]
        } else if cfg!(target_arch = "aarch64") {
            [
                concat!(
                    "@openai/codex/node_modules/",
                    "@openai/codex-linux-arm64/vendor/aarch64-unknown-linux-musl/bin/codex"
                ),
                "@openai/codex-linux-arm64/vendor/aarch64-unknown-linux-musl/bin/codex",
            ]
        } else {
            [
                concat!(
                    "@openai/codex/node_modules/",
                    "@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex"
                ),
                "@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex",
            ]
        }
    }

    /// A link to npm's `codex.js` is on `PATH` under the program's own name.
    fn is_native(path: &Path) -> bool {
        path.canonicalize()
            .is_ok_and(|real| real.extension() != Some(OsStr::new("js")))
    }
}

/// Where Homebrew, an installer or a Linux package puts a program. An app that is started from
/// the desktop does not have the shell's `PATH`.
fn common() -> Vec<PathBuf> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .map(PathBuf::from)
        .into()
}

/// `inside` of each version folder of `roots`, the newest version first.
fn newest(roots: Vec<PathBuf>, inside: &str) -> Vec<PathBuf> {
    let version = |path: &Path| -> Vec<u64> {
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        name.trim_start_matches('v')
            .split('.')
            .map_while(|part| part.parse().ok())
            .collect()
    };
    let mut found: Vec<_> = roots
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| !version(path).is_empty())
        .collect();
    found.sort_by_key(|path| std::cmp::Reverse(version(path)));
    found.iter().map(|path| path.join(inside)).collect()
}

fn is_program(path: &Path) -> bool {
    let Ok(about) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        about.is_file() && about.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    about.is_file()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn program(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn machine(root: &Path, path: &str) -> Machine {
        Machine {
            path: path.into(),
            home: Some(root.join("home")),
            variable: |_| None,
            current: Some(root.join("project")),
            shadows: vec![root.join("shadows")],
        }
    }

    #[test]
    fn a_program_of_the_current_folder_is_never_taken() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("project");
        program(&project.join("claude"));
        let here = project.to_str().unwrap();
        for path in [here, ".", "", &format!("{here}/../project")] {
            let found = machine(root.path(), path).find(Program::Claude);
            assert!(
                found.is_none_or(|found| !found.starts_with(&project)),
                "{path}"
            );
        }
    }

    #[test]
    fn programs_are_found_where_their_installers_put_them() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let claude = home.join(".local/bin/claude");
        program(&claude);
        let adapter = root.path().join("shadows").join(ADAPTER);
        program(&adapter);
        let machine = machine(root.path(), "");
        assert_eq!(machine.find(Program::Claude), Some(claude));
        assert_eq!(machine.find(Program::Adapter), Some(adapter));
        for version in ["v9.1.0", "v22.3.0", "v22.10.0"] {
            program(
                &home
                    .join(".nvm/versions/node")
                    .join(version)
                    .join("bin/node"),
            );
        }
        let first = newest(vec![home.join(".nvm/versions/node")], "bin/node");
        assert!(first[0].ends_with("v22.10.0/bin/node"));
    }
}
