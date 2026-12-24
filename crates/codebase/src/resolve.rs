//! One job: which file of the project an import names. It holds what one project's
//! index says (its files, what they define, their packages) and what its own
//! settings map (tsconfig, composer, go.mod, Cargo, package.json, pubspec), and
//! guesses nothing: a name it cannot place is another's code, or unknown, and
//! answers none.

use std::collections::{BTreeMap, HashMap, HashSet};

use shadows_index::Language;

/// Tried in this order for a script that leaves its extension out.
const SCRIPTS: [&str; 12] = [
    "ts", "tsx", "d.ts", "js", "jsx", "mts", "mjs", "cjs", "vue", "svelte", "astro", "json",
];
/// Python's own modules whose names projects also give their files: a bare import
/// of one is never the project's.
const PYTHON_OWN: [&str; 30] = [
    "abc",
    "ast",
    "calendar",
    "cmd",
    "code",
    "collections",
    "config",
    "copy",
    "csv",
    "dataclasses",
    "datetime",
    "email",
    "enum",
    "functools",
    "http",
    "io",
    "json",
    "logging",
    "operator",
    "os",
    "platform",
    "queue",
    "random",
    "re",
    "secrets",
    "select",
    "signal",
    "string",
    "token",
    "types",
];
/// How many re-exports are followed from one name to where it is defined.
const REEXPORTS_MAX: u8 = 6;

/// A tsconfig.json or jsconfig.json: what its `paths` and `baseUrl` map.
#[derive(Debug, Default, Clone)]
pub(super) struct ScriptPaths {
    pub(super) dir: String,
    /// The folder a bare name is tried under, when `baseUrl` is set.
    pub(super) base: Option<String>,
    /// A pattern with at most one `*`, and the project paths it stands for.
    pub(super) paths: Vec<(String, Vec<String>)>,
}

/// A Cargo package: its folder, its name in code, and its root file.
#[derive(Debug, Clone)]
pub(super) struct RustCrate {
    pub(super) dir: String,
    pub(super) name: String,
    pub(super) root: String,
}

/// What a project's own files say about its import names. Paths are the project's.
#[derive(Debug, Default)]
pub(super) struct Settings {
    pub(super) scripts: Vec<ScriptPaths>,
    /// A package.json's name, and its folder.
    pub(super) node: Vec<(String, String)>,
    /// A composer PSR-4 prefix without its last `\`, and its folder.
    pub(super) php: Vec<(String, String)>,
    /// A go.mod's module, and its folder.
    pub(super) go: Vec<(String, String)>,
    pub(super) rust: Vec<RustCrate>,
    /// A pubspec's name, and its folder.
    pub(super) dart: Vec<(String, String)>,
}

/// One indexed file as its row says it.
#[derive(Debug, Default)]
pub(super) struct Known {
    pub(super) package: Option<String>,
    /// What it defines at its top: filled for the languages that are looked up by name.
    pub(super) defined: HashSet<String>,
    pub(super) imports: Vec<shadows_index::Import>,
}

/// One project's files, ready to answer.
#[derive(Default)]
pub(super) struct Resolver {
    files: BTreeMap<String, Known>,
    /// The files of each package or namespace, in path order.
    packages: HashMap<String, Vec<String>>,
    /// The first source file of each folder holding Go.
    go_folders: HashMap<String, String>,
    settings: Settings,
}

impl Resolver {
    pub(super) fn new(files: BTreeMap<String, Known>, mut settings: Settings) -> Self {
        let mut packages: HashMap<String, Vec<String>> = HashMap::new();
        let mut go_folders = HashMap::new();
        for (path, known) in &files {
            if let Some(package) = &known.package {
                packages
                    .entry(package.clone())
                    .or_default()
                    .push(path.clone());
            }
            if path.ends_with(".go") && !path.ends_with("_test.go") {
                go_folders
                    .entry(folder(path).to_string())
                    .or_insert_with(|| path.clone());
            }
        }
        // The nearest settings and the longest prefix answer first.
        settings
            .scripts
            .sort_by_key(|s| std::cmp::Reverse(s.dir.len()));
        for list in [
            &mut settings.node,
            &mut settings.php,
            &mut settings.go,
            &mut settings.dart,
        ] {
            list.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        }
        settings
            .rust
            .sort_by_key(|c| std::cmp::Reverse(c.dir.len()));
        Self {
            files,
            packages,
            go_folders,
            settings,
        }
    }

    pub(super) fn files(&self) -> &BTreeMap<String, Known> {
        &self.files
    }

    /// The files `name` stands for in `from`: one, or for a whole package or
    /// namespace one of each folder that holds it, never `from` itself; and the file
    /// the name was read from when that one only hands it on.
    pub(super) fn targets(&self, from: &str, name: &str) -> (Vec<String>, Option<String>) {
        let mut through = None;
        let one = |path: Option<String>| path.into_iter().collect::<Vec<_>>();
        let mut found = match Language::of(from).map(Language::name).unwrap_or_default() {
            "javascript" | "typescript" | "tsx" | "vue" | "svelte" | "astro" | "html" => {
                one(self.script(from, name))
            }
            "python" => one(self.python(from, name)),
            "go" => one(self.go(name)),
            "rust" => one(self.rust(from, name).map(|(file, named)| {
                through = (named != file && named != from).then_some(named);
                file
            })),
            "php" => match name.strip_prefix("./") {
                Some(path) => one(self.at(folder(from), path)),
                None => one(self.php(name)),
            },
            "java" | "kotlin" => self.packaged(name),
            "csharp" => match self.folders_of(name) {
                none if none.is_empty() => self.packaged(name),
                found => found,
            },
            "ruby" => one(self.ruby(from, name)),
            "dart" => one(match name.strip_prefix("package:") {
                Some(name) => self.settings.dart.iter().find_map(|(package, dir)| {
                    let rest = name.strip_prefix(package.as_str())?.strip_prefix('/')?;
                    self.at(dir, &format!("lib/{rest}"))
                }),
                None if name.starts_with("dart:") => None,
                None => self.at(folder(from), name),
            }),
            "c" | "cpp" => one([folder(from), "include", "src", ""]
                .into_iter()
                .find_map(|dir| self.at(dir, name))),
            _ => Vec::new(),
        };
        found.retain(|path| path != from);
        (found, through)
    }

    /// The indexed file at `path` under `dir`, or `None`.
    fn at(&self, dir: &str, path: &str) -> Option<String> {
        self.held(join(dir, path)?)
    }

    fn held(&self, path: String) -> Option<String> {
        self.files.contains_key(&path).then_some(path)
    }

    // ---- scripts

    fn script(&self, from: &str, name: &str) -> Option<String> {
        let name = name
            .split(['?', '#'])
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or(name);
        if name.starts_with("./") || name.starts_with("../") || name == "." || name == ".." {
            return self.script_at(&join(folder(from), name)?);
        }
        if let Some(rooted) = name.strip_prefix('/') {
            // A web page's root: the served folder, which is one of those above.
            return above(from).find_map(|dir| self.script_at(&join(dir, rooted)?));
        }
        for config in &self.settings.scripts {
            if !within(&config.dir, from) {
                continue;
            }
            let mut exact_first: Vec<_> = config.paths.iter().collect();
            exact_first.sort_by_key(|(pattern, _)| {
                std::cmp::Reverse(pattern.split('*').next().map_or(0, str::len))
            });
            for (pattern, stands_for) in exact_first {
                let Some(star) = starred(pattern, name) else {
                    continue;
                };
                let found = stands_for
                    .iter()
                    .find_map(|path| self.script_at(&path.replacen('*', star, 1)));
                if found.is_some() {
                    return found;
                }
            }
            if let Some(base) = &config.base
                && let Some(found) = join(base, name).and_then(|path| self.script_at(&path))
            {
                return Some(found);
            }
        }
        for (package, dir) in &self.settings.node {
            let Some(rest) = name.strip_prefix(package.as_str()) else {
                continue;
            };
            let rest = match rest.strip_prefix('/') {
                Some(rest) => rest,
                None if rest.is_empty() => "index",
                None => continue,
            };
            return [format!("src/{rest}"), rest.to_string()]
                .iter()
                .find_map(|path| self.script_at(&join(dir, path)?));
        }
        // What the common bundlers map with no tsconfig to say it.
        let (rest, roots): (&str, &[&str]) = match name {
            n if n.starts_with("@/") => (&n[2..], &["src", "resources/js", "app", ""]),
            n if n.starts_with("~/") => (&n[2..], &["", "src", "app"]),
            n if n.starts_with("$lib/") => (&n[5..], &["src/lib"]),
            _ => return None,
        };
        above(from).find_map(|dir| {
            roots
                .iter()
                .find_map(|root| self.script_at(&join(&join(dir, root)?, rest)?))
        })
    }

    /// A script's path with or without its extension, or the index of its folder.
    fn script_at(&self, path: &str) -> Option<String> {
        if let Some(found) = self.held(path.to_string()) {
            return Some(found);
        }
        // TypeScript names the file its compiler will write.
        for (written, sources) in [
            (".js", [".ts", ".tsx"]),
            (".jsx", [".tsx", ".jsx"]),
            (".mjs", [".mts", ".mjs"]),
        ] {
            if let Some(stem) = path.strip_suffix(written)
                && let Some(found) = sources
                    .iter()
                    .find_map(|source| self.held(format!("{stem}{source}")))
            {
                return Some(found);
            }
        }
        let index = if path.is_empty() {
            "index".to_string()
        } else {
            format!("{path}/index")
        };
        [path, &index].into_iter().find_map(|stem| {
            SCRIPTS
                .iter()
                .find_map(|e| self.held(format!("{stem}.{e}")))
        })
    }

    // ---- Python

    fn python(&self, from: &str, name: &str) -> Option<String> {
        let module = name.trim_start_matches('.');
        let dots = name.len() - module.len();
        let parts: Vec<&str> = module.split('.').filter(|p| !p.is_empty()).collect();
        if dots > 0 {
            let mut dir = folder(from);
            for _ in 1..dots {
                dir = folder(dir);
            }
            return self.python_in(dir, &parts, true);
        }
        if PYTHON_OWN.contains(parts.first()?) {
            return None;
        }
        // A program is run from a folder above its packages, or from their `src`.
        above(from).find_map(|dir| {
            self.python_in(dir, &parts, false)
                .or_else(|| self.python_in(&join(dir, "src")?, &parts, false))
        })
    }

    /// The module `parts` name under `dir`, or the one that holds the last of them.
    fn python_in(&self, dir: &str, parts: &[&str], relative: bool) -> Option<String> {
        let least = usize::from(!relative);
        for held in [parts.len(), parts.len().saturating_sub(1)] {
            if held < least {
                break;
            }
            let path = join(dir, &parts[..held].join("/"))?;
            let package = join(&path, "__init__.py")?;
            let module = format!("{path}.py");
            if let Some(found) = self.held(module).or_else(|| self.held(package)) {
                return Some(found);
            }
        }
        None
    }

    // ---- Go

    fn go(&self, name: &str) -> Option<String> {
        self.settings.go.iter().find_map(|(module, dir)| {
            let rest = name.strip_prefix(module.as_str())?;
            if !(rest.is_empty() || rest.starts_with('/')) {
                return None;
            }
            self.go_folders
                .get(&join(dir, rest.trim_start_matches('/'))?)
                .cloned()
        })
    }

    // ---- PHP

    fn php(&self, name: &str) -> Option<String> {
        for (prefix, dir) in &self.settings.php {
            let rest = if prefix.is_empty() {
                Some(name)
            } else {
                name.strip_prefix(prefix.as_str())
                    .and_then(|r| r.strip_prefix('\\'))
            };
            if let Some(rest) = rest
                && let Some(found) = self.at(dir, &format!("{}.php", rest.replace('\\', "/")))
            {
                return Some(found);
            }
        }
        let (package, name) = name.rsplit_once('\\')?;
        self.defining(package, name)
    }

    // ---- Java, Kotlin, C#

    /// `a.b.C`, a member of it, or everything of `a.b` with a `*`.
    fn packaged(&self, name: &str) -> Vec<String> {
        if let Some(package) = name.strip_suffix(".*") {
            let found = self.folders_of(package);
            if !found.is_empty() {
                return found;
            }
        }
        let name = name.trim_end_matches(".*");
        let mut end = name.len();
        while let Some(dot) = name[..end].rfind('.') {
            let class = name[dot + 1..].split('.').next().unwrap_or_default();
            if let Some(found) = self.defining(&name[..dot], class) {
                return vec![found];
            }
            end = dot;
        }
        Vec::new()
    }

    fn defining(&self, package: &str, name: &str) -> Option<String> {
        self.packages
            .get(package)?
            .iter()
            .find(|path| self.files[*path].defined.contains(name))
            .cloned()
    }

    /// One file of each folder that holds the package.
    fn folders_of(&self, package: &str) -> Vec<String> {
        let mut seen = HashSet::new();
        self.packages
            .get(package)
            .into_iter()
            .flatten()
            .filter(|path| !Language::test_path(path) && seen.insert(folder(path)))
            .cloned()
            .collect()
    }

    // ---- Ruby

    fn ruby(&self, from: &str, name: &str) -> Option<String> {
        let file = if name.ends_with(".rb") {
            name.to_string()
        } else {
            format!("{name}.rb")
        };
        if name.starts_with("./") {
            return self.at(folder(from), &file);
        }
        above(from).find_map(|dir| {
            ["lib", ""]
                .into_iter()
                .find_map(|root| self.at(&join(dir, root)?, &file))
        })
    }

    // ---- Rust

    /// The file that defines `name`, and the one it is asked of.
    fn rust(&self, from: &str, name: &str) -> Option<(String, String)> {
        let parts: Vec<&str> = name.split("::").filter(|p| !p.is_empty()).collect();
        self.rust_path(from, &parts, 0)
    }

    /// Where the thing `parts` name in `from` is defined, through what other
    /// modules hand on (`pub use`).
    fn rust_path(&self, from: &str, parts: &[&str], depth: u8) -> Option<(String, String)> {
        if depth > REEXPORTS_MAX {
            return None;
        }
        let home = self
            .settings
            .rust
            .iter()
            .find(|c| within(&c.dir, from))
            .cloned()?;
        let src = folder(&home.root).to_string();
        // Where the children of `from`'s module stand.
        let stem = from.strip_suffix(".rs")?;
        let nameless = matches!(stem.rsplit('/').next(), Some("mod" | "lib" | "main"));
        let own = if nameless || from == home.root {
            folder(from).to_string()
        } else {
            stem.to_string()
        };
        let first = *parts.first()?;
        let (mut dir, file, mut rest) = match first {
            "crate" => (src.clone(), home.root.clone(), &parts[1..]),
            "self" => (own, from.to_string(), &parts[1..]),
            "super" => {
                let mut dir = own;
                let mut rest = parts;
                while let Some(("super", after)) = rest.split_first().map(|(f, a)| (*f, a)) {
                    dir = folder(&dir).to_string();
                    rest = after;
                }
                let file = if within(&dir, &src) {
                    home.root.clone()
                } else {
                    self.rust_module(&dir)?
                };
                (dir, file, rest)
            }
            _ => {
                if let Some(child) = self.rust_module(&join(&own, first)?) {
                    (join(&own, first)?, child, &parts[1..])
                } else {
                    let other = (self.settings.rust.iter()).find(|c| c.name == first)?;
                    let dir = folder(&other.root).to_string();
                    (dir, other.root.clone(), &parts[1..])
                }
            }
        };
        let mut file = file;
        let mut entered = false;
        while let Some((name, after)) = rest.split_first() {
            let below = join(&dir, name)?;
            let Some(module) = self.rust_module(&below) else {
                break;
            };
            (dir, file, rest, entered) = (below, module, after, true);
        }
        let name = match rest.first() {
            None | Some(&"*") => return Some((file.clone(), file)),
            Some(name) => *name,
        };
        let known = self.files.get(&file)?;
        if known.defined.contains(name) {
            return Some((file.clone(), file));
        }
        // Not here: the module hands it on from another, by name or all of it.
        let handed = |import: &&shadows_index::Import| {
            import.name.rsplit("::").next() == Some(name) && import.name != name
        };
        for import in known.imports.iter().filter(handed) {
            let parts: Vec<&str> = import.name.split("::").collect();
            if let Some((found, _)) = self.rust_path(&file, &parts, depth + 1) {
                return Some((found, file));
            }
        }
        for import in &known.imports {
            let Some(module) = import.name.strip_suffix("::*") else {
                continue;
            };
            let mut parts: Vec<&str> = module.split("::").collect();
            parts.push(name);
            if let Some((found, _)) = self.rust_path(&file, &parts, depth + 1)
                && self.files[&found].defined.contains(name)
            {
                return Some((found, file));
            }
        }
        // A macro may write it. In a module of its own the module is the answer;
        // a crate's root only says that the name is somewhere.
        entered.then(|| (file.clone(), file))
    }

    fn rust_module(&self, path: &str) -> Option<String> {
        self.held(format!("{path}.rs"))
            .or_else(|| self.held(format!("{path}/mod.rs")))
    }
}

/// The folder a path stands in, "" for the project's own.
pub(super) fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Every folder above a file, the nearest first, the project's own last.
fn above(path: &str) -> impl Iterator<Item = &str> {
    let mut next = Some(folder(path));
    std::iter::from_fn(move || {
        let now = next?;
        next = (!now.is_empty()).then(|| folder(now));
        Some(now)
    })
}

/// Whether `path` is `dir` or under it.
fn within(dir: &str, path: &str) -> bool {
    dir.is_empty()
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// `path` under `dir` with its `.` and `..` read, or `None` out of the project.
pub(super) fn join(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// What `name` puts in the pattern's `*`; "" for an exact pattern it equals.
fn starred<'n>(pattern: &str, name: &'n str) -> Option<&'n str> {
    match pattern.split_once('*') {
        None => (pattern == name).then_some(""),
        Some((before, after)) => name.strip_prefix(before)?.strip_suffix(after),
    }
}
