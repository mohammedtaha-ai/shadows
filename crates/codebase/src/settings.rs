//! One job: reading the project's own files that say what its import names stand
//! for (blocking). One that is missing or does not parse maps nothing.

use std::collections::BTreeSet;
use std::path::Path;

use jsonc_parser::ParseOptions;
use serde_json::Value;

use super::resolve::{RustCrate, ScriptPaths, Settings, folder, join};

/// The most settings files one project is read for.
const FILES_MAX: usize = 1_000;
/// How many tsconfig files one `extends` chain has.
const EXTENDS_MAX: usize = 5;

impl Settings {
    /// What the settings among `files`, the project's indexed paths, say.
    pub(super) fn read<'f>(root: &Path, files: impl Iterator<Item = &'f str>) -> Settings {
        let mut out = Settings::default();
        let mut go = BTreeSet::new();
        let mut read = 0;
        for path in files {
            let (dir, name) = (folder(path), path.rsplit('/').next().unwrap_or(path));
            if name.ends_with(".go") {
                let mut at = dir;
                while go.insert(at.to_string()) && !at.is_empty() {
                    at = folder(at);
                }
                continue;
            }
            let script = (name.starts_with("tsconfig") || name == "jsconfig.json")
                && name.ends_with(".json");
            let known = script
                || matches!(
                    name,
                    "package.json" | "composer.json" | "Cargo.toml" | "pubspec.yaml"
                );
            if !known || read >= FILES_MAX {
                continue;
            }
            read += 1;
            match name {
                "package.json" => {
                    if let Some(name) = json(root, path).as_ref().and_then(|v| v["name"].as_str()) {
                        out.node.push((name.to_string(), dir.to_string()));
                    }
                }
                "composer.json" => {
                    let Some(composer) = json(root, path) else {
                        continue;
                    };
                    for list in ["autoload", "autoload-dev"] {
                        out.composer(dir, &composer[list]["psr-4"]);
                    }
                }
                "Cargo.toml" => out.rust.extend(rust_crate(root, dir, path)),
                "pubspec.yaml" => {
                    let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
                    if let Some(name) = text.lines().find_map(|l| l.strip_prefix("name:")) {
                        let name = name.trim().trim_matches(['"', '\'']);
                        out.dart.push((name.to_string(), dir.to_string()));
                    }
                }
                _ => out.scripts.push(script_paths(root, path)),
            }
        }
        // go.mod is no file of a language the index knows, so it is looked for.
        for dir in go {
            let path = root.join(&dir).join("go.mod");
            let text = std::fs::read_to_string(path).unwrap_or_default();
            if let Some(module) = text.lines().find_map(|l| l.trim().strip_prefix("module ")) {
                let module = module.split("//").next().unwrap_or(module);
                out.go
                    .push((module.trim().trim_matches('"').to_string(), dir));
            }
        }
        out
    }

    fn composer(&mut self, dir: &str, prefixes: &Value) {
        for (prefix, folders) in prefixes.as_object().into_iter().flatten() {
            let folders = match folders {
                Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
                one => Vec::from_iter(one.as_str()),
            };
            for folder in folders {
                if let Some(folder) = join(dir, folder) {
                    let prefix = prefix.trim_end_matches('\\').to_string();
                    self.php.push((prefix, folder));
                }
            }
        }
    }
}

fn json(root: &Path, path: &str) -> Option<Value> {
    let text = std::fs::read_to_string(root.join(path)).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    jsonc_parser::parse_to_serde_value(text, &ParseOptions::default()).ok()
}

/// What one tsconfig maps, its own `paths` or the nearest it extends.
fn script_paths(root: &Path, path: &str) -> ScriptPaths {
    let mut out = ScriptPaths {
        dir: folder(path).to_string(),
        ..ScriptPaths::default()
    };
    let mut at = path.to_string();
    let mut found_paths = false;
    for _ in 0..EXTENDS_MAX {
        let Some(config) = json(root, &at) else {
            break;
        };
        let dir = folder(&at).to_string();
        let options = &config["compilerOptions"];
        let base = options["baseUrl"].as_str().and_then(|b| join(&dir, b));
        if let Some(paths) = options["paths"].as_object().filter(|_| !found_paths) {
            found_paths = true;
            let from = base.clone().or(out.base.clone()).unwrap_or(dir.clone());
            for (pattern, folders) in paths {
                let stands_for = folders
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| join(&from, f.as_str()?))
                    .collect();
                out.paths.push((pattern.clone(), stands_for));
            }
        }
        if out.base.is_none() {
            out.base = base;
        }
        // A list extends each; only a file of the project is read.
        let next = match &config["extends"] {
            Value::String(one) => Some(one.as_str()),
            Value::Array(all) => all.iter().filter_map(Value::as_str).next_back(),
            _ => None,
        };
        let Some(next) = next.filter(|n| n.starts_with('.')) else {
            break;
        };
        let Some(next) = join(&dir, next) else {
            break;
        };
        at = if next.ends_with(".json") {
            next
        } else {
            format!("{next}.json")
        };
    }
    out
}

fn rust_crate(root: &Path, dir: &str, path: &str) -> Option<RustCrate> {
    let text = std::fs::read_to_string(root.join(path)).ok()?;
    let manifest: toml::Table = toml::from_str(&text).ok()?;
    let library = manifest.get("lib");
    let named =
        |table: Option<&toml::Value>, key: &str| Some(table?.get(key)?.as_str()?.to_string());
    let package = named(manifest.get("package"), "name")?;
    let name = named(library, "name").unwrap_or(package).replace('-', "_");
    let written = named(library, "path").or_else(|| named_bin(&manifest));
    let file = ["src/lib.rs", "src/main.rs"]
        .into_iter()
        .find(|file| root.join(dir).join(file).is_file())
        .map(str::to_string);
    Some(RustCrate {
        dir: dir.to_string(),
        name,
        root: join(dir, &written.or(file)?)?,
    })
}

/// The first `[[bin]]` path, for a crate whose code stands elsewhere than `src`.
fn named_bin(manifest: &toml::Table) -> Option<String> {
    let path = manifest.get("bin")?.get(0)?.get("path")?.as_str()?;
    (!path.starts_with("src/")).then(|| path.to_string())
}
