//! One job: the catalog of language servers Shadows knows, read from `catalog.json`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::Codebase;

/// One catalog entry, as `catalog.json` writes it.
#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct CatalogEntry {
    pub(crate) id: String,
    pub(crate) command: String,
    pub(crate) args: Vec<String>,
    /// The first major version of `command` that is a language server with these `args`.
    #[serde(default)]
    pub(crate) at_least: Option<u64>,
    /// What runs instead where `command` is missing or older.
    #[serde(default)]
    pub(crate) otherwise: Option<Program>,
    /// Extension, as written (`.go`, `.C`), to the language id the server is told.
    pub(crate) extensions: BTreeMap<String, String>,
    pub(crate) install: Install,
}

/// A program and what it is started with.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Program {
    pub(crate) command: String,
    pub(crate) args: Vec<String>,
    /// Its `initializationOptions`.
    #[serde(default)]
    pub(crate) options: serde_json::Value,
}

/// The command that installs a server, per system; `None` when none is known.
#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct Install {
    windows: Option<String>,
    macos: Option<String>,
    linux: Option<String>,
}

impl Install {
    /// This system's line.
    pub(crate) fn here(&self) -> Option<String> {
        if cfg!(windows) {
            self.windows.clone()
        } else if cfg!(target_os = "macos") {
            self.macos.clone()
        } else {
            self.linux.clone()
        }
    }
}

impl Codebase {
    /// The catalog, parsed once. The file is part of the crate, so a parse failure is a
    /// build defect the catalog test catches.
    pub(crate) fn catalog() -> &'static [CatalogEntry] {
        static CATALOG: OnceLock<Vec<CatalogEntry>> = OnceLock::new();
        CATALOG.get_or_init(|| {
            serde_json::from_str(include_str!("catalog.json")).expect("catalog.json parses")
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Codebase;

    /// A line that installs through a cross-platform toolchain (npm, go, rustup, gem,
    /// dotnet) is the same on every system, so one written for Windows is written for
    /// macOS and Linux too.
    #[test]
    fn a_toolchain_install_line_is_given_for_every_system() {
        let toolchains = ["npm ", "go ", "rustup ", "gem ", "dotnet "];
        for entry in Codebase::catalog() {
            let Some(windows) = &entry.install.windows else {
                continue;
            };
            if toolchains.iter().any(|t| windows.starts_with(t)) {
                assert_eq!(entry.install.macos.as_ref(), Some(windows), "{}", entry.id);
                assert_eq!(entry.install.linux.as_ref(), Some(windows), "{}", entry.id);
            }
        }
    }
}
