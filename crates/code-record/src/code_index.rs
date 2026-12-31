//! One job: the symbol index read through the project's map — what matches a
//! topic, what a file or a folder holds, and the map of the whole project, each
//! file with the part it belongs to now.

use std::collections::{BTreeMap, HashMap, HashSet};

use codebase::{CodeSymbol, Codebase, IndexState, SymbolHits, SymbolMatch, SymbolQuery};
use core_design::ProjectLayout;
use core_projects::ProjectId;

use crate::{
    CodeFile, CodeHit, CodeMap, CodeOutline, CodeRecord, CodeRecordError, CodeSymbols, FileTask,
    FolderCount, MapFile, MapGroup, MapSymbol, OutlineFile, OwnedSymbol,
};

/// Symbols one question takes from the index.
const HITS: u16 = 60;
/// Files one answer lists, and symbols of each when it lists several.
const FILES_MAX: usize = 12;
const PER_FILE: usize = 5;
/// Rows of the index one outline or one map reads.
const ROWS_MAX: u32 = 60_000;
/// Up to this many files an outline of a folder lists all of them; past it, the
/// files directly in the folder and a count for each folder under it.
const OUTLINE_FILES: usize = 40;
/// Symbols one outline lists.
const OUTLINE_SYMBOLS: usize = 400;
/// A group of the map holding more files than this is split by its folders.
const GROUP_FILES: usize = 30;

impl CodeRecord {
    /// What the index holds for `topic`, by file in the order of their best hits.
    pub(crate) async fn code_hits(
        &self,
        project: &ProjectId,
        layout: &ProjectLayout,
        topic: &str,
        worktree: Option<&codebase::Worktree>,
    ) -> Result<(IndexState, Vec<CodeFile>, bool), CodeRecordError> {
        let query = SymbolQuery {
            query: topic.to_string(),
            prefix: String::new(),
            limit: HITS,
        };
        let SymbolHits { index, hits, more } = match worktree {
            Some(worktree) => self.code.symbols_in(project, worktree, query).await?,
            None => self.code.symbols(project, query).await?,
        };
        let mut files: Vec<CodeFile> = Vec::new();
        for (how, row) in hits {
            let at = match files.iter().position(|f| f.path == row.path) {
                Some(at) => at,
                None => {
                    files.push(Self::code_file(layout, how, &row.path));
                    files.len() - 1
                }
            };
            if row.kind == "file" {
                files[at].doc = row.doc;
            } else {
                files[at].symbols.push(row.into());
            }
        }
        // Rows matching only some words follow whole answers; one is enough to
        // say where to look, and a list of them reads as noise.
        let more = more || files.len() > FILES_MAX;
        files.truncate(FILES_MAX);
        if files.len() > 1 {
            for file in &mut files {
                file.symbols_more = more_than(file.symbols.len(), PER_FILE);
                file.symbols.truncate(PER_FILE);
            }
        }
        let paths: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
        let recorded = self.store.files_detail(project, &paths).await?;
        for file in &mut files {
            // Newest first, so the first row of a path is its last done task.
            file.recorded = (recorded.files.iter())
                .find(|row| row.path == file.path)
                .map(FileTask::from);
        }
        Ok((index, files, more))
    }

    fn code_file(layout: &ProjectLayout, how: SymbolMatch, path: &str) -> CodeFile {
        CodeFile {
            path: path.to_string(),
            matched: how,
            owner: Self::path_owner(layout, path),
            doc: None,
            recorded: None,
            note: (!Codebase::reads_symbols(path))
                .then(|| "Shadows reads no symbols from this kind of file; open it.".into()),
            symbols: Vec::new(),
            symbols_more: 0,
        }
    }

    /// The index's symbols for a query, a prefix or both, flat, each with its part.
    pub async fn code_symbols(
        &self,
        project: &ProjectId,
        query: SymbolQuery,
    ) -> Result<CodeSymbols, CodeRecordError> {
        let layout = self.design.layout(project).await?;
        let found = self.code.symbols(project, query).await?;
        Ok(CodeSymbols {
            index: found.index,
            symbols: found
                .hits
                .into_iter()
                .map(|(matched, symbol)| OwnedSymbol {
                    matched,
                    owner: Self::path_owner(&layout, &symbol.path),
                    symbol,
                })
                .collect(),
            more: found.more,
        })
    }

    /// What one file or folder holds, without a body: every symbol of a file; of
    /// a folder, what other files may use of each file, or, when it is big, of the
    /// files directly in it, with a count for each folder under it. With a `worktree`, as
    /// it holds them.
    pub async fn code_outline(
        &self,
        project: &ProjectId,
        path: &str,
        worktree: Option<&codebase::Worktree>,
    ) -> Result<CodeOutline, CodeRecordError> {
        let layout = self.design.layout(project).await?;
        let path = path.trim().trim_matches('/').trim_start_matches("./");
        let path = if path == "." { "" } else { path };
        let (index, rows) = match worktree {
            Some(worktree) => {
                (self.code)
                    .symbols_under_in(project, worktree, path, ROWS_MAX)
                    .await?
            }
            None => {
                (self.code)
                    .symbols_under(project, path, false, ROWS_MAX)
                    .await?
            }
        };
        let mut files: Vec<OutlineFile> = Vec::new();
        for row in rows {
            if files.last().is_none_or(|f| f.path != row.path) {
                files.push(OutlineFile {
                    owner: Self::path_owner(&layout, &row.path),
                    path: row.path.clone(),
                    lines: 0,
                    doc: None,
                    symbols: Vec::new(),
                    symbols_more: 0,
                });
            }
            let Some(file) = files.last_mut() else {
                continue;
            };
            if row.kind == "file" {
                (file.lines, file.doc) = (row.end_line, row.doc);
            } else {
                file.symbols.push(row);
            }
        }
        let mut outline = CodeOutline {
            note: index_note(&index),
            index,
            path: path.to_string(),
            files: Vec::new(),
            folders: Vec::new(),
        };
        if files.is_empty() {
            outline.note = Some(outline.note.unwrap_or_else(|| {
                format!(
                    "The index holds no file at \"{path}\". Ask project_files for what the \
                     folder holds, or code_where for the thing by name."
                )
            }));
            return Ok(outline);
        }
        let one = files.len() == 1 && files[0].path == path;
        if files.len() > OUTLINE_FILES {
            let mut folders: BTreeMap<String, FolderCount> = BTreeMap::new();
            files.retain(|file| {
                let rest = file.path.get(path.len()..).unwrap_or_default();
                let Some((folder, _)) = rest.trim_start_matches('/').split_once('/') else {
                    return true;
                };
                let folder = if path.is_empty() {
                    folder.to_string()
                } else {
                    format!("{path}/{folder}")
                };
                let count = folders.entry(folder.clone()).or_insert(FolderCount {
                    path: folder,
                    files: 0,
                    symbols: 0,
                });
                count.files += 1;
                count.symbols += file.symbols.len() as u32;
                false
            });
            outline.folders = folders.into_values().collect();
        }
        let mut room = OUTLINE_SYMBOLS;
        for file in &mut files {
            let all = file.symbols.len();
            if !one {
                // A script exports nothing: then every top-level name is its answer.
                let shared = file.symbols.iter().any(|s| s.public && s.parent.is_none());
                file.symbols
                    .retain(|s| !s.test && (s.public || (!shared && s.parent.is_none())));
            }
            file.symbols.truncate(room);
            room -= file.symbols.len();
            file.symbols_more = more_than(all, file.symbols.len());
        }
        outline.files = files;
        Ok(outline)
    }

    /// The whole project in short: by part of the approved map, then by folder for
    /// what no part owns, each file with what other files may use of it, the file
    /// that says most first. Files `left_out` are the caller's to show. It holds no
    /// line number and no body, so it changes only when a declaration does.
    pub async fn code_map(
        &self,
        project: &ProjectId,
        left_out: &HashSet<&str>,
    ) -> Result<CodeMap, CodeRecordError> {
        let layout = self.design.layout(project).await?;
        let (index, rows) = (self.code)
            .symbols_under(project, "", true, ROWS_MAX)
            .await?;
        let mut files: Vec<(MapFile, bool)> = Vec::new();
        for row in rows {
            if files.last().is_none_or(|(f, _)| f.path != row.path) {
                files.push((
                    MapFile {
                        path: row.path.clone(),
                        doc: None,
                        symbols: Vec::new(),
                    },
                    row.test,
                ));
            }
            let Some((file, _)) = files.last_mut() else {
                continue;
            };
            match (row.kind.as_str(), &row.parent) {
                ("file", _) => file.doc = row.doc,
                // Style names and stored values are found by asking, not by reading a map.
                ("variable" | "property" | "constant" | "column" | "keyframes" | "module", _) => {}
                ("class", None) if row.path.ends_with("css") => {}
                ("route", _) | (_, None) => file.symbols.push(MapSymbol {
                    name: row.name,
                    kind: row.kind,
                    signature: row.signature,
                    members: Vec::new(),
                }),
                (_, Some(parent)) => file.member(parent.clone(), row.name),
            }
        }
        let mut groups: Vec<MapGroup> = (layout.parts.iter())
            .map(|part| MapGroup {
                part_id: Some(part.id.clone()),
                title: part.title.clone(),
                folder: part.folder.clone(),
                files: Vec::new(),
            })
            .collect();
        let mut at: HashMap<&str, usize> = HashMap::new();
        for (i, part) in layout.parts.iter().enumerate() {
            at.insert(part.id.as_str(), i);
        }
        let mut unowned = Vec::new();
        for (file, _) in files
            .into_iter()
            .filter(|(f, _)| !f.symbols.is_empty() && !left_out.contains(f.path.as_str()))
        {
            let part = Self::path_owner(&layout, &file.path);
            match part.and_then(|o| at.get(o.part_id.as_str()).copied()) {
                Some(i) => groups[i].files.push(file),
                None => unowned.push(file),
            }
        }
        groups.retain(|g| !g.files.is_empty());
        Self::by_folder(String::new(), unowned, &mut groups);
        for group in &mut groups {
            (group.files).sort_by(|a, b| (b.weight(), &a.path).cmp(&(a.weight(), &b.path)));
        }
        Ok(CodeMap { index, groups })
    }

    /// Files as groups by folder: a folder holding many files gives its own
    /// folders, as deep as it takes.
    fn by_folder(folder: String, files: Vec<MapFile>, groups: &mut Vec<MapGroup>) {
        if files.is_empty() {
            return;
        }
        let from = if folder.is_empty() {
            0
        } else {
            folder.len() + 1
        };
        let mut inside: BTreeMap<String, Vec<MapFile>> = BTreeMap::new();
        let mut here = Vec::new();
        let split = files.len() > GROUP_FILES || folder.is_empty();
        for file in files {
            match file.path.get(from..).and_then(|rest| rest.split_once('/')) {
                Some((next, _)) if split => {
                    let next = if folder.is_empty() {
                        next.to_string()
                    } else {
                        format!("{folder}/{next}")
                    };
                    inside.entry(next).or_default().push(file);
                }
                _ => here.push(file),
            }
        }
        if !here.is_empty() {
            groups.push(MapGroup {
                part_id: None,
                title: folder.clone(),
                folder,
                files: here,
            });
        }
        for (next, files) in inside {
            Self::by_folder(next, files, groups);
        }
    }
}

/// What an answer must say of an index that is not whole, or `None`.
pub(crate) fn index_note(index: &IndexState) -> Option<String> {
    match index {
        IndexState::Ready => None,
        IndexState::Indexing { done, found } => Some(format!(
            "Shadows is still reading the project's files ({done} of {found}): what is missing \
             here may exist. Ask again in a moment."
        )),
        IndexState::Inactive => Some(
            "The project's files are not being watched now: this is what they last held.".into(),
        ),
        IndexState::NoDirectory => {
            Some("This project has no folder yet, so it has no code.".into())
        }
        IndexState::DirectoryMissing => {
            Some("The project's folder is not on disk: this is what it last held.".into())
        }
    }
}

fn more_than(count: usize, max: usize) -> u32 {
    u32::try_from(count.saturating_sub(max)).unwrap_or(u32::MAX)
}

impl MapFile {
    /// Adds a method under its type. A type written in another file, as a Rust
    /// `impl` may be, stands here by its name alone.
    fn member(&mut self, parent: String, name: String) {
        // Only the type itself, not what is nested in a type or a function.
        if parent.contains('.') {
            return;
        }
        match self.symbols.iter_mut().find(|s| s.name == parent) {
            Some(owner) if owner.kind != "function" => owner.members.push(name),
            Some(_) => {}
            None => self.symbols.push(MapSymbol {
                signature: parent.clone(),
                name: parent,
                kind: "scope".into(),
                members: vec![name],
            }),
        }
    }

    /// How much a reader learns from it: what it shares, and less the deeper it
    /// stands. Tables, routes and types say more than a function each.
    fn weight(&self) -> i64 {
        let shares: i64 = (self.symbols.iter())
            .map(|s| {
                let own = match s.kind.as_str() {
                    "table" | "route" => 4,
                    "class" | "struct" | "interface" | "trait" | "scope" => 3,
                    _ => 2,
                };
                own + (s.members.len() as i64).min(6)
            })
            .sum();
        shares.min(40) * 2 - 3 * self.path.matches('/').count() as i64
    }
}

impl From<CodeSymbol> for CodeHit {
    fn from(row: CodeSymbol) -> Self {
        CodeHit {
            name: match row.parent {
                Some(parent) => format!("{parent}.{}", row.name),
                None => row.name,
            },
            kind: row.kind,
            line: row.line,
            end_line: row.end_line,
            signature: row.signature,
            doc: row.doc,
        }
    }
}
