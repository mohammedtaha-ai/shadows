//! One job: the programs `serve` runs: the ones the person named, and the others found on this
//! machine. What was found is printed, so nobody has to guess which copy runs.
use shadows_setup::{Machine, Program};
use std::path::{Path, PathBuf};

/// Each as the person gave it.
pub(super) struct Programs {
    pub harness: Option<PathBuf>,
    pub node: Option<PathBuf>,
    pub adapter: Option<PathBuf>,
    pub codex: Option<(PathBuf, PathBuf)>,
}

pub(super) struct Complete {
    pub harness: PathBuf,
    pub node: PathBuf,
    pub adapter: PathBuf,
    pub codex: Option<(PathBuf, PathBuf)>,
}

impl Programs {
    pub(super) fn complete(self, data: &Path) -> anyhow::Result<Complete> {
        let data = std::path::absolute(data)?;
        let machine = Machine::this(std::slice::from_ref(&data));
        let mut lines = Vec::new();
        let mut take = |given: Option<PathBuf>, program: Program, flag: &str| {
            if given.is_some() {
                return given;
            }
            let found = machine.find(program);
            lines.push(match &found {
                Some(path) => format!("  {}: {}", program.name(), path.display()),
                None => format!(
                    "  {}: not found. Install it: {}\n    or name it: {flag} <path>",
                    program.name(),
                    program.install()
                ),
            });
            found
        };
        let node = take(self.node, Program::Node, "--node");
        let harness = take(self.harness, Program::Claude, "--harness");
        let adapter = take(self.adapter, Program::Adapter, "--adapter");
        let codex = self.codex.or_else(|| {
            let home = data.join("codex-home");
            let codex = machine.find(Program::Codex)?;
            if home.join("auth.json").is_file() {
                lines.push(format!("  Codex: {}", codex.display()));
                return Some((codex, home));
            }
            lines.push(format!(
                "  Codex: {} is not signed in for Shadows. Make {}, then run `codex login` with \
                 CODEX_HOME set to it.",
                codex.display(),
                home.display()
            ));
            None
        });
        if let (Some(node), Some(harness), Some(adapter)) = (node, harness, adapter) {
            if !lines.is_empty() {
                // The desktop reads the listening address from stdout's first line.
                eprintln!("Found on this machine:\n{}", lines.join("\n"));
            }
            return Ok(Complete {
                harness,
                node,
                adapter,
                codex,
            });
        }
        anyhow::bail!("Shadows needs these programs:\n{}", lines.join("\n"))
    }
}
