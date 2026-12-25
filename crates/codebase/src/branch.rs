//! One job: the project's code as a worktree of it holds it. The index follows the project's
//! own folder; the files a branch changed are read from its worktree and laid over it.

use std::path::{Path, PathBuf};

use shadows_index::{Language, Outline};

use super::{CodeSymbol, Codebase, CodebaseError, IndexState};
use crate::resolve::{Known, Resolver, Settings};
use core_projects::ProjectId;

/// The largest file of a branch that is read.
const BYTES_MAX: u64 = 2 * 1024 * 1024;

/// A worktree of a project, and the files in it that differ from the project's own folder,
/// a removed one too.
#[derive(Debug, Clone)]
pub struct Worktree {
    pub folder: PathBuf,
    pub changed: Vec<String>,
}

impl Codebase {
    /// What the file at `path` under `folder` defines, its own row first; `None` when it is
    /// not there, and only its own row for a language whose symbols are not read.
    pub async fn read_symbols(
        folder: &Path,
        path: &str,
    ) -> Result<Option<Vec<CodeSymbol>>, CodebaseError> {
        let read = Self::read_outline(folder, path).await?;
        Ok(read.map(|outline| Self::rows(path, outline)))
    }

    async fn read_outline(folder: &Path, path: &str) -> Result<Option<Outline>, CodebaseError> {
        let full = Self::checked_path(folder, path, true).await?;
        match tokio::fs::metadata(&full).await {
            Ok(meta) if meta.len() > BYTES_MAX => return Ok(Some(Outline::default())),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(CodebaseError::InvalidCommand(format!(
                    "{path} could not be read: {error}"
                )));
            }
        }
        let path = path.to_string();
        Self::off_thread(move || {
            let text = std::fs::read(&full)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok());
            let outline = Language::of(&path)
                .zip(text)
                .map(|(l, t)| l.read(&path, &t));
            Some(outline.unwrap_or_default())
        })
        .await
    }

    fn rows(path: &str, outline: Outline) -> Vec<CodeSymbol> {
        let test = Language::test_path(path);
        let file = CodeSymbol {
            path: path.to_string(),
            name: path.rsplit('/').next().unwrap_or(path).to_string(),
            kind: "file".into(),
            parent: None,
            line: 1,
            end_line: outline.lines.max(1),
            signature: String::new(),
            doc: outline.doc,
            public: true,
            test,
        };
        std::iter::once(file)
            .chain(outline.symbols.into_iter().map(|symbol| CodeSymbol {
                path: path.to_string(),
                name: symbol.name,
                kind: symbol.kind.into(),
                parent: symbol.parent,
                line: symbol.line,
                end_line: symbol.end_line,
                signature: symbol.signature,
                doc: symbol.doc,
                public: symbol.public,
                test: symbol.test || test,
            }))
            .collect()
    }

    /// `symbols_under` as the worktree holds the files.
    pub async fn symbols_under_in(
        &self,
        project: &ProjectId,
        worktree: &Worktree,
        path: &str,
        limit: u32,
    ) -> Result<(IndexState, Vec<CodeSymbol>), CodebaseError> {
        let inside = Self::inside(path)?;
        let (index, mut rows) = self.symbols_under(project, path, false, limit).await?;
        rows.retain(|row| !worktree.changed.contains(&row.path));
        for file in &worktree.changed {
            let under = inside.is_empty()
                || *file == inside
                || file
                    .strip_prefix(&inside)
                    .is_some_and(|rest| rest.starts_with('/'));
            if under
                && Self::keeps(Path::new(file))
                && let Some(read) = Self::read_symbols(&worktree.folder, file).await?
            {
                rows.extend(read);
            }
        }
        // Stable, so each file's own rows keep their order.
        rows.sort_by_key(|row| Self::path_key(&row.path));
        Ok((index, rows))
    }

    /// The project's resolver with the worktree's changed files as they are there.
    pub(super) async fn resolver_in(
        &self,
        project: &ProjectId,
        worktree: &Worktree,
    ) -> Result<Resolver, CodebaseError> {
        let mut files = self.inner.store.known_files(project).await?;
        for path in &worktree.changed {
            files.remove(path);
            if Self::keeps(Path::new(path))
                && let Some(read) = Self::read_outline(&worktree.folder, path).await?
            {
                let known = Known {
                    package: read.package,
                    defined: (read.symbols.into_iter())
                        .filter(|symbol| symbol.parent.is_none())
                        .map(|symbol| symbol.name)
                        .collect(),
                    imports: read.imports,
                };
                files.insert(path.clone(), known);
            }
        }
        let folder = worktree.folder.clone();
        Self::off_thread(move || {
            let settings = Settings::read(&folder, files.keys().map(String::as_str));
            Resolver::new(files, settings)
        })
        .await
    }
}
