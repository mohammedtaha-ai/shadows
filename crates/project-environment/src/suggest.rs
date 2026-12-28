//! One job: reading a project's own files for the commands it already has.
//!
//! It reads names and never runs anything. What it finds is a suggestion the person edits.
use crate::{
    CommandKind, CommandLine, EnvironmentContent, EnvironmentSuggestion, RunCommand, Variable,
};
use core_secrets::Secrets;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const FILE_LIMIT: u64 = 1_048_576;
const MAX_COMMANDS: usize = 40;

pub(crate) fn read(root: &Path) -> EnvironmentSuggestion {
    let mut found = Found {
        root,
        out: EnvironmentSuggestion::default(),
        ids: BTreeSet::new(),
        setup: Vec::new(),
    };
    found.launch();
    for folder in Found::folders(root) {
        found.package(&folder);
        found.cargo(&folder);
        found.go(&folder);
        found.makefile(&folder);
        found.compose(&folder);
        found.example_env(&folder);
    }
    let setup = (!found.setup.is_empty()).then(|| found.setup.join("\n"));
    found.out.content.setup.linux.clone_from(&setup);
    found.out.content.setup.macos.clone_from(&setup);
    found.out.content.setup.windows = setup;
    found.out.content.commands.truncate(MAX_COMMANDS);
    found.out
}

struct Found<'a> {
    root: &'a Path,
    out: EnvironmentSuggestion,
    ids: BTreeSet<String>,
    setup: Vec<String>,
}

impl Found<'_> {
    /// The project's own folder, then the folders one level down, and two under the names
    /// monorepos keep their packages in.
    fn folders(root: &Path) -> Vec<String> {
        let below = |folder: &str| -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(root.join(folder))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| {
                    !name.starts_with('.')
                        && !["node_modules", "target", "dist", "build", "vendor", "docs"]
                            .contains(&name.as_str())
                })
                .collect();
            names.sort();
            names
        };
        let mut folders = vec![String::new()];
        for name in below("").into_iter().take(40) {
            if ["apps", "packages", "services"].contains(&name.as_str()) {
                let inner = below(&name);
                folders.extend(inner.into_iter().take(20).map(|n| format!("{name}/{n}")));
            } else {
                folders.push(name);
            }
        }
        folders
    }

    fn text(&self, folder: &str, name: &str) -> Option<String> {
        let path = self.root.join(folder).join(name);
        let meta = std::fs::symlink_metadata(&path).ok()?;
        (meta.is_file() && meta.len() <= FILE_LIMIT).then(|| std::fs::read_to_string(path).ok())?
    }

    fn has(&self, folder: &str, name: &str) -> bool {
        self.root.join(folder).join(name).is_file()
    }

    fn from(&mut self, folder: &str, name: &str) {
        let path = if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        };
        self.out.from.push(path);
    }

    fn add(&mut self, folder: &str, name: &str, kind: CommandKind, run: &[&str]) {
        let shown = match folder.rsplit('/').next() {
            Some(last) if !last.is_empty() => format!("{last}: {name}"),
            _ => name.to_owned(),
        };
        self.push(RunCommand {
            id: String::new(),
            name: shown,
            kind,
            run: CommandLine::Program {
                program: run[0].into(),
                args: run[1..].iter().map(|arg| (*arg).to_owned()).collect(),
            },
            folder: (!folder.is_empty()).then(|| folder.to_owned()),
            port: None,
            url: None,
            auto_start: false,
        });
    }

    fn push(&mut self, mut command: RunCommand) {
        let mut id: String = command
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        while id.contains("--") {
            id = id.replace("--", "-");
        }
        let id: String = id.trim_matches('-').chars().take(50).collect();
        let base = if id.is_empty() || id == crate::run::SETUP {
            "command".into()
        } else {
            id
        };
        let mut unique = base.clone();
        let mut number = 2;
        while !self.ids.insert(unique.clone()) {
            unique = format!("{base}-{number}");
            number += 1;
        }
        command.id = unique;
        self.out.content.commands.push(command);
    }

    fn prepare(&mut self, folder: &str, line: &str) {
        self.setup.push(if folder.is_empty() {
            line.to_owned()
        } else {
            format!("cd {folder} && {line} && cd -")
        });
    }

    /// Claude Code desktop's own list of servers.
    fn launch(&mut self) {
        let Some(launch) = self
            .text(".claude", "launch.json")
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return;
        };
        let configurations = launch["configurations"].as_array().cloned();
        for entry in configurations.unwrap_or_default() {
            let Some(program) = entry["runtimeExecutable"].as_str() else {
                continue;
            };
            let args = entry["runtimeArgs"].as_array().into_iter().flatten();
            self.push(RunCommand {
                id: String::new(),
                name: entry["name"].as_str().unwrap_or(program).to_owned(),
                kind: CommandKind::Dev,
                run: CommandLine::Program {
                    program: program.into(),
                    args: args.filter_map(Value::as_str).map(str::to_owned).collect(),
                },
                folder: entry["cwd"]
                    .as_str()
                    .map(|cwd| cwd.trim_start_matches("${workspaceFolder}"))
                    .map(|cwd| cwd.trim_matches('/').to_owned())
                    .filter(|cwd| !cwd.is_empty() && !cwd.contains("..")),
                port: entry["port"].as_u64().and_then(|port| port.try_into().ok()),
                url: None,
                auto_start: false,
            });
        }
        self.from(".claude", "launch.json");
    }

    fn package(&mut self, folder: &str) {
        let Some(package) = self
            .text(folder, "package.json")
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return;
        };
        let locked = |name: &str| self.has(folder, name) || self.has("", name);
        let manager = if locked("pnpm-lock.yaml") {
            "pnpm"
        } else if locked("yarn.lock") {
            "yarn"
        } else if locked("bun.lock") || locked("bun.lockb") {
            "bun"
        } else {
            "npm"
        };
        let own_lock = folder.is_empty()
            || [
                "package-lock.json",
                "pnpm-lock.yaml",
                "yarn.lock",
                "bun.lock",
                "bun.lockb",
            ]
            .iter()
            .any(|name| self.has(folder, name));
        if own_lock {
            let line = if manager == "npm" && self.has(folder, "package-lock.json") {
                "npm ci".to_owned()
            } else {
                format!("{manager} install")
            };
            self.prepare(folder, &line);
        }
        let mut any = false;
        for name in package["scripts"]
            .as_object()
            .into_iter()
            .flat_map(|s| s.keys())
        {
            let kind = match name.as_str() {
                "dev" | "start" | "serve" | "develop" | "preview" => CommandKind::Dev,
                "test" | "test:unit" | "test:e2e" | "e2e" => CommandKind::Test,
                "build" => CommandKind::Build,
                "lint" | "typecheck" | "check" | "format" | "storybook" => CommandKind::Other,
                _ => continue,
            };
            self.add(folder, name, kind, &[manager, "run", name]);
            any = true;
        }
        if any || own_lock {
            self.from(folder, "package.json");
        }
    }

    fn cargo(&mut self, folder: &str) {
        let Some(manifest) = self.text(folder, "Cargo.toml") else {
            return;
        };
        // A member of a workspace above it runs through that workspace.
        if !folder.is_empty() && self.has("", "Cargo.toml") && !manifest.contains("[workspace]") {
            return;
        }
        if self.has(folder, "src/main.rs") {
            self.add(folder, "cargo run", CommandKind::Dev, &["cargo", "run"]);
        }
        self.add(folder, "cargo test", CommandKind::Test, &["cargo", "test"]);
        self.add(
            folder,
            "cargo build",
            CommandKind::Build,
            &["cargo", "build"],
        );
        self.prepare(folder, "cargo fetch");
        self.from(folder, "Cargo.toml");
    }

    fn go(&mut self, folder: &str) {
        if !self.has(folder, "go.mod") {
            return;
        }
        let mut mains: Vec<String> = std::fs::read_dir(self.root.join(folder).join("cmd"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().join("main.go").is_file())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .map(|name| format!("./cmd/{name}"))
            .collect();
        mains.sort();
        if self.has(folder, "main.go") {
            mains.insert(0, ".".into());
        }
        for main in mains {
            let name = main.rsplit('/').next().filter(|name| *name != ".");
            let name = name.map_or("go run".into(), |name| format!("go run {name}"));
            self.add(folder, &name, CommandKind::Dev, &["go", "run", &main]);
        }
        self.add(
            folder,
            "go test",
            CommandKind::Test,
            &["go", "test", "./..."],
        );
        self.add(
            folder,
            "go build",
            CommandKind::Build,
            &["go", "build", "./..."],
        );
        self.prepare(folder, "go mod download");
        self.from(folder, "go.mod");
    }

    fn makefile(&mut self, folder: &str) {
        let Some(text) = self.text(folder, "Makefile") else {
            return;
        };
        let mut any = false;
        for line in text
            .lines()
            .filter(|line| !line.starts_with(['\t', ' ', '#', '.']))
        {
            let Some((target, rest)) = line.split_once(':') else {
                continue;
            };
            if rest.starts_with('=') {
                continue;
            }
            let kind = match target.trim() {
                "dev" | "run" | "start" | "serve" | "up" => CommandKind::Dev,
                "test" | "check" => CommandKind::Test,
                "build" | "all" => CommandKind::Build,
                "lint" | "fmt" | "migrate" | "seed" => CommandKind::Other,
                _ => continue,
            };
            let target = target.trim();
            self.add(folder, &format!("make {target}"), kind, &["make", target]);
            any = true;
        }
        if any {
            self.from(folder, "Makefile");
        }
    }

    fn compose(&mut self, folder: &str) {
        for name in [
            "compose.yaml",
            "compose.yml",
            "docker-compose.yml",
            "docker-compose.yaml",
        ] {
            if self.has(folder, name) {
                let up = ["docker", "compose", "-f", name, "up"];
                self.add(folder, "docker compose", CommandKind::Dev, &up);
                self.from(folder, name);
                return;
            }
        }
    }

    /// The names a repository's example file lists. A name that says it is a secret is asked
    /// for; another is taken with the value beside it.
    fn example_env(&mut self, folder: &str) {
        for name in [".env.example", ".env.sample", ".env.template"] {
            let Some(text) = self.text(folder, name) else {
                continue;
            };
            for line in text.lines() {
                let line = line.trim().trim_start_matches("export ");
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let (key, value) = (key.trim(), value.trim());
                let content: &EnvironmentContent = &self.out.content;
                let known = content.secret_names.iter().any(|known| known == key)
                    || content.variables.iter().any(|known| known.name == key);
                if known || line.starts_with('#') || Secrets::validate_project_name(key).is_err() {
                    continue;
                }
                let upper = key.to_ascii_uppercase();
                let secret = [
                    "KEY",
                    "TOKEN",
                    "SECRET",
                    "PASSWORD",
                    "PASS",
                    "DSN",
                    "CREDENTIAL",
                ]
                .iter()
                .any(|part| upper.contains(part))
                    || value.contains('@') && value.contains("://");
                if secret {
                    self.out.content.secret_names.push(key.into());
                } else {
                    let value = value.trim_matches(['"', '\'']);
                    self.out.content.variables.push(Variable {
                        name: key.into(),
                        value: value.into(),
                    });
                }
            }
            self.from(folder, name);
            return;
        }
    }
}
