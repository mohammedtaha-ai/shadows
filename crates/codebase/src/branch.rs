//! One job: the project's code as a worktree of it holds it. The index follows the project's
//! own folder; the files a branch changed are read from its worktree and laid over it.

use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};
use shadows_index::{Language, Outline, Words};

use super::{
    CodeSymbol, Codebase, CodebaseError, IndexState, SymbolHits, SymbolMatch, SymbolQuery,
};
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

/// One definition of a file, and a hash of its own code. Its indentation, blank lines and line
/// endings do not count, so moving it or formatting around it leaves the hash as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub symbol: CodeSymbol,
    pub fingerprint: String,
}

impl Codebase {
    /// What `text`, the file at `path`, defines; nothing for a language whose symbols are not read.
    pub fn definitions_of(path: &str, text: &str) -> Vec<Definition> {
        let Some(language) = Language::of(path) else {
            return Vec::new();
        };
        let lines: Vec<&str> = text.lines().collect();
        (Self::rows(path, language.read(path, text)).into_iter())
            .filter(|row| row.kind != "file")
            .map(|symbol| {
                let first = (symbol.line as usize).saturating_sub(1).min(lines.len());
                let last = (symbol.end_line as usize).clamp(first, lines.len());
                let mut hash = Sha256::new();
                for line in lines[first..last].iter().map(|line| line.trim()) {
                    if !line.is_empty() {
                        hash.update(line.as_bytes());
                        hash.update(b"\n");
                    }
                }
                Definition {
                    symbol,
                    fingerprint: format!("{:x}", hash.finalize()),
                }
            })
            .collect()
    }

    /// The file's text as `folder` holds it, or as the project's own folder does; `None` for one
    /// that is not there, is too large or cannot be read.
    pub async fn file_text(
        &self,
        project: &ProjectId,
        folder: Option<&Path>,
        path: &str,
    ) -> Option<String> {
        let folder = match folder {
            Some(folder) => folder.to_path_buf(),
            None => self.folder(project).await?,
        };
        let full = Self::checked_path(&folder, path, true).await.ok()?;
        let size = tokio::fs::metadata(&full).await.ok()?.len();
        match size <= BYTES_MAX {
            true => tokio::fs::read_to_string(&full).await.ok(),
            false => None,
        }
    }

    /// `definitions_of` the file's text, as `file_text` reads it.
    pub async fn file_definitions(
        &self,
        project: &ProjectId,
        folder: Option<&Path>,
        path: &str,
    ) -> Vec<Definition> {
        let Some(text) = self.file_text(project, folder, path).await else {
            return Vec::new();
        };
        let path = path.to_string();
        Self::off_thread(move || Some(Self::definitions_of(&path, &text)))
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    }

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

    /// `symbols` as the worktree holds the files: a changed file answers with what it
    /// defines there, before the index's equal matches, and the index's own rows of it are
    /// left out.
    pub async fn symbols_in(
        &self,
        project: &ProjectId,
        worktree: &Worktree,
        query: SymbolQuery,
    ) -> Result<SymbolHits, CodebaseError> {
        let limit = usize::from(query.limit);
        let asked = query.query.trim().to_string();
        let inside = Self::path_key(&Self::inside(&query.prefix)?);
        let room = (query.limit).saturating_add(worktree.changed.len().min(100) as u16);
        let wider = SymbolQuery {
            limit: room.clamp(query.limit, 200.max(query.limit)),
            ..query
        };
        let mut found = self.symbols(project, wider).await?;
        (found.hits).retain(|(_, row)| !worktree.changed.contains(&row.path));
        let words = Words::of(&asked);
        let mut hits = Vec::new();
        for file in &worktree.changed {
            let key = Self::path_key(file);
            let under = inside.is_empty()
                || key == inside
                || (key.strip_prefix(&inside)).is_some_and(|rest| rest.starts_with('/'));
            if under
                && Self::keeps(Path::new(file))
                && let Some(rows) = Self::read_symbols(&worktree.folder, file).await?
            {
                hits.extend(
                    (rows.into_iter()).filter_map(|row| {
                        Self::matched(&asked, &words, &row).map(|how| (how, row))
                    }),
                );
            }
        }
        if !hits.is_empty() {
            // The index's guesses stand only where nothing answers the words themselves.
            (found.hits).retain(|(how, _)| *how != SymbolMatch::Some);
        }
        hits.append(&mut found.hits);
        // As `symbols` orders them: a test after everything but an exact name, unless asked
        // for. Stable, so the index's own order holds inside each step.
        let tests = words.iter().any(|w| matches!(w.as_str(), "test" | "tests"));
        hits.sort_by_key(|(how, row)| (*how != SymbolMatch::Exact, row.test && !tests, *how));
        let more = found.more || hits.len() > limit;
        hits.truncate(limit);
        Ok(SymbolHits {
            index: found.index,
            hits,
            more,
        })
    }

    /// How `row` answers the question, as the index's search would say it; `None` when it
    /// does not hold every word.
    fn matched(asked: &str, words: &[String], row: &CodeSymbol) -> Option<SymbolMatch> {
        let path = Self::path_key(asked.trim_matches('/').trim_start_matches("./"));
        let own = Self::path_key(&row.path);
        let whole = match &row.parent {
            Some(parent) => format!("{parent}.{}", row.name),
            None => row.name.clone(),
        };
        let name = asked.trim_end_matches("()").replace("::", ".");
        let as_path = asked.contains('/') || Language::of(asked).is_some();
        let is_path = as_path && (own == path || own.ends_with(&format!("/{path}")));
        if asked.is_empty() || row.name == name || whole == name || is_path {
            return Some(SymbolMatch::Exact);
        }
        if words.is_empty() {
            return None;
        }
        let holds = |texts: &[&str]| {
            let said: Vec<String> = texts.iter().flat_map(|text| Words::of(text)).collect();
            let joined: Vec<String> = said.windows(2).map(|pair| pair.concat()).collect();
            words.iter().all(|word| {
                (said.iter().chain(&joined)).any(|w| {
                    w == word || (word.chars().count() >= 4 && w.starts_with(word.as_str()))
                })
            })
        };
        let parent = row.parent.as_deref().unwrap_or_default();
        let doc = row.doc.as_deref().unwrap_or_default();
        if holds(&[&row.name]) {
            Some(SymbolMatch::Name)
        } else if holds(&[&row.name, parent, &row.path]) {
            Some(SymbolMatch::Place)
        } else if holds(&[&row.name, parent, &row.path, &row.signature, doc]) {
            Some(SymbolMatch::Text)
        } else {
            None
        }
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
