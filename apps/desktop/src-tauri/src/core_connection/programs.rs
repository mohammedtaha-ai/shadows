//! One job: starting without typed paths: what is on this machine, what is missing, and the
//! configuration made of it.
use super::config::{write_json, Failure, LaunchConfig};
use serde::Serialize;
use shadows_setup::{Machine, Program};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const DEFAULT_PORT: u16 = 4318;
/// The adapter's own manifest and lock, so that the desktop installs the very version Core
/// was built for.
const MANIFEST: &str = include_str!("../../../../../harness/claude/package.json");
const LOCK: &str = include_str!("../../../../../harness/claude/package-lock.json");

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundProgram {
    pub id: &'static str,
    pub name: &'static str,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub required: bool,
    /// The command that installs it.
    pub install: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub programs: Vec<FoundProgram>,
    /// The Codex home of Shadows, and whether a sign-in is there.
    pub codex_home: PathBuf,
    pub codex_signed_in: bool,
}

impl Found {
    pub fn look(root: &Path) -> Self {
        let machine = Machine::this(&[root.to_path_buf()]);
        let program = |id, program: Program, required| {
            let path = machine.find(program);
            FoundProgram {
                id,
                name: program.name(),
                version: path
                    .as_deref()
                    .filter(|_| program != Program::Adapter)
                    .and_then(version),
                path,
                required,
                install: program.install(),
            }
        };
        let codex_home = root.join("codex-home");
        Self {
            programs: vec![
                FoundProgram {
                    id: "shadows",
                    name: "Shadows Core",
                    path: core_program(),
                    version: None,
                    required: true,
                    install: "Reinstall Shadows: its own program is missing",
                },
                program("node", Program::Node, true),
                program("claude", Program::Claude, true),
                program("adapter", Program::Adapter, true),
                program("codex", Program::Codex, false),
            ],
            codex_signed_in: codex_home.join("auth.json").is_file(),
            codex_home,
        }
    }

    fn path(&self, id: &str) -> Option<PathBuf> {
        let found = self.programs.iter().find(|program| program.id == id);
        found.and_then(|program| program.path.clone())
    }

    /// The configuration of these programs, with a database and settings of its own in `root`.
    /// `origin` is the address used so far: a Core that still runs there has this database, and
    /// a second one beside it, on another port, would write to it too.
    pub fn configuration(
        &self,
        root: &Path,
        origin: Option<String>,
    ) -> Result<LaunchConfig, Failure> {
        let needed = |id| self.path(id).ok_or("core_programs_missing");
        fs::create_dir_all(root).map_err(|_| "core_config_unavailable")?;
        let db = root.join("shadows.sqlite3");
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&db)
            .map_err(|_| "core_config_unavailable")?;
        let aylul_config = root.join("aylul.json");
        if !aylul_config.is_file() {
            write_json(
                &aylul_config,
                &serde_json::json!({ "home_root": root.join("aylul") }),
            )?;
        }
        Ok(LaunchConfig {
            configuration_id: String::new(),
            executable: needed("shadows")?,
            db,
            node: needed("node")?,
            adapter: needed("adapter")?,
            harness: needed("claude")?,
            aylul_config,
            origin: origin.unwrap_or_else(|| format!("http://127.0.0.1:{}", port())),
            codex: self.path("codex").filter(|_| self.codex_signed_in),
            codex_home: self.codex_signed_in.then(|| self.codex_home.clone()),
        })
    }
}

/// Core beside the desktop's own program, or in the `target/debug` of the source it was built
/// from.
fn core_program() -> Option<PathBuf> {
    let file = format!("shadows{}", std::env::consts::EXE_SUFFIX);
    let own = std::env::current_exe().ok()?;
    let beside = own.parent()?.join(&file);
    std::iter::once(beside)
        .chain(
            own.ancestors()
                .map(|folder| folder.join("target/debug").join(&file)),
        )
        .find(|path| path.is_file())
}

/// Core's usual port, or a free one when another program has it.
fn port() -> u16 {
    let free = |port| std::net::TcpListener::bind(("127.0.0.1", port)).ok();
    free(DEFAULT_PORT)
        .or_else(|| free(0))
        .and_then(|listener| listener.local_addr().ok())
        .map_or(DEFAULT_PORT, |address| address.port())
}

/// What `--version` answers, in one line; `None` when it takes too long.
fn version(path: &Path) -> Option<String> {
    let mut command = quiet(path);
    let mut child = command
        .arg("--version")
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let until = Instant::now() + Duration::from_secs(6);
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > until {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().next()?.trim().chars().take(60).collect();
    output.status.success().then_some(line)
}

/// Installs the adapter in Shadows' own folder, with the npm that came with the Node found.
pub fn install_adapter(root: &Path) -> Result<(), Failure> {
    let node = Machine::this(&[])
        .find(Program::Node)
        .ok_or("core_programs_missing")?;
    let real = if cfg!(windows) {
        node.clone()
    } else {
        fs::canonicalize(&node).map_err(|_| "adapter_npm_missing")?
    };
    let folder = real.parent().ok_or("adapter_npm_missing")?;
    let npm = [
        folder.join("node_modules/npm/bin/npm-cli.js"),
        folder.join("../lib/node_modules/npm/bin/npm-cli.js"),
        PathBuf::from("/usr/share/nodejs/npm/bin/npm-cli.js"),
    ]
    .into_iter()
    .find(|path| path.is_file())
    .ok_or("adapter_npm_missing")?;
    let home = root.join("harness").join("claude");
    fs::create_dir_all(&home).map_err(|_| "core_config_unavailable")?;
    fs::write(home.join("package.json"), MANIFEST).map_err(|_| "core_config_unavailable")?;
    fs::write(home.join("package-lock.json"), LOCK).map_err(|_| "core_config_unavailable")?;
    // The optional packages are copies of Claude Code; the person's own is used.
    let done = quiet(&node)
        .arg(npm)
        .args([
            "ci",
            "--omit=optional",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
        ])
        .current_dir(&home)
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if done {
        Ok(())
    } else {
        Err("adapter_install_failed")
    }
}

fn quiet(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_programs_make_a_configuration_without_typed_paths() {
        let root = tempfile::tempdir().unwrap();
        let program = std::env::current_exe().unwrap();
        let found = |id, path| FoundProgram {
            id,
            name: id,
            path,
            version: None,
            required: true,
            install: "",
        };
        let mut all = Found {
            programs: ["shadows", "node", "claude", "adapter"]
                .map(|id| found(id, Some(program.clone())))
                .into(),
            codex_home: root.path().join("codex-home"),
            codex_signed_in: false,
        };
        let made = all.configuration(root.path(), None).unwrap();
        assert!(made.normalized().is_ok());
        all.programs[2].path = None;
        assert_eq!(
            all.configuration(root.path(), None).err(),
            Some("core_programs_missing")
        );
    }
}
