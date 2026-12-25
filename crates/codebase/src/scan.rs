//! One job: walking a project's folder into its code index.
//!
//! Two functions hold the rules, and every path that indexes goes through
//! them: `keeps`, the walk's filter, and `read_file`, one file checked, read
//! and parsed. The scan and the watcher's batches both call them;
//! a second copy of either would drift, and the index would then depend on
//! which path saw the change.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Instant, UNIX_EPOCH};

use tokio::io::AsyncReadExt;
use tokio::task::JoinSet;

use super::Codebase;
use super::inventory::FileStamps;
use super::store::FileRow;
use crate::CodebaseError;
use core_projects::ProjectId;

/// A file over this many bytes is not parsed: `too_large`.
const MAX_BYTES: u64 = 1_048_576;
/// A NUL byte in this many first bytes makes a file `binary`.
const BINARY_PROBE: usize = 8 * 1024;
/// Files a scan reads and parses at once.
const READERS: usize = 4;
/// One write of a scan ends at this many files or symbols, so another write never
/// waits long for the one write lock.
const BATCH_FILES: usize = 100;
const BATCH_SYMBOLS: usize = 1_500;
/// Folders of other people's code or of a tool's output, whose names would bury
/// the project's own, with or without a `.gitignore`.
const NOT_OURS: &[&str] = &[
    "vendor",
    "venv",
    "__pycache__",
    "bower_components",
    "Pods",
    "dist",
    "coverage",
];

/// How far a running scan is, and whether its worker is stopping. A scan
/// checks `stop` between files, so it ends after the file it is on.
#[derive(Default)]
pub(super) struct Progress {
    pub(super) found: AtomicU32,
    pub(super) done: AtomicU32,
    pub(super) stop: AtomicBool,
}

/// What the walk found: every kept file relative to the folder with '/', and
/// whether any entry could not be read.
struct Walked {
    paths: Vec<String>,
    incomplete: bool,
}

/// What one scan reads once for its whole walk, where a single file reads its own.
pub(super) struct Known {
    /// Every stored stamp of the project, by file key.
    stamps: HashMap<String, (String, i64, i64)>,
    canonical_dir: PathBuf,
}

/// What one scan did and saw.
#[derive(Default)]
pub(super) struct Scanned {
    /// Index rows written or deleted.
    pub(super) indexed: u32,
    /// The listing's files with their stamps; `None` when it was not listed.
    pub(super) files: Option<FileStamps>,
}

/// What reading one file found.
enum Read {
    /// Nothing to write.
    Same,
    /// Not on disk any more: the row under this key goes.
    Gone(String),
    Changed(Box<FileRow>),
}

/// Files read and not yet written.
#[derive(Default)]
struct Batch {
    rows: Vec<FileRow>,
    symbols: usize,
}

impl Batch {
    fn add(&mut self, row: FileRow) {
        self.symbols += row.outline.symbols.len();
        self.rows.push(row);
    }

    fn full(&self) -> bool {
        self.rows.len() >= BATCH_FILES || self.symbols >= BATCH_SYMBOLS
    }
}

/// The paths a walk is limited to: those files, and the folders above them.
pub(super) struct Only {
    files: HashSet<String>,
    folders: HashSet<String>,
}

impl Only {
    /// `paths` and every folder above them, by key: a walk limited to them
    /// reads the same ignore files a full walk would for them, and nothing else.
    pub(super) fn over(paths: &[String]) -> Arc<Only> {
        let files: HashSet<String> = paths.iter().map(|p| Codebase::path_key(p)).collect();
        let mut folders = HashSet::from([String::new()]);
        for f in &files {
            let mut at = f.as_str();
            while let Some((up, _)) = at.rsplit_once('/') {
                folders.insert(up.to_string());
                at = up;
            }
        }
        Arc::new(Only { files, folders })
    }

    /// Whether a walk limited to these paths enters (a folder) or yields `path`.
    pub(super) fn holds(&self, root: &Path, path: &Path, is_dir: bool) -> bool {
        let Some(key) = Codebase::relative(root, path).map(|r| Codebase::path_key(&r)) else {
            return false;
        };
        if is_dir {
            self.folders.contains(&key)
        } else {
            self.files.contains(&key)
        }
    }
}

/// Step 1, blocking: the folder's own ignore files, no parent's and no
/// global one, no link followed, nothing hidden (`WalkBuilder`'s default).
/// With `only`, it enters only the folders above those files, so it reads
/// the same ignore files a full walk would for them, and nothing else.
fn walk(dir: &Path, only: Option<Arc<Only>>) -> Walked {
    let mut out = Walked {
        paths: Vec::new(),
        incomplete: false,
    };
    let root = dir.to_path_buf();
    let walker = Codebase::walker(dir, true)
        .filter_entry(move |e| {
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            if is_dir && e.file_name().to_str().is_some_and(Codebase::never_indexed) {
                return false;
            }
            only.as_ref()
                .is_none_or(|only| only.holds(&root, e.path(), is_dir))
        })
        .build();
    for entry in walker {
        let Ok(entry) = entry else {
            out.incomplete = true;
            continue;
        };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(dir) else {
            continue;
        };
        if !Codebase::keeps(rel) {
            continue;
        }
        if let Some(path) = Codebase::relative(dir, entry.path()) {
            out.paths.push(path);
        }
    }
    out
}

/// Whether the file `real` (canonical) is `path` inside `canonical_dir`,
/// component for component: a link or a junction on the way, or a name
/// Windows normalises (`a.rs.`), names another file, which is not opened.
fn names_itself(real: &Path, canonical_dir: &Path, path: &str) -> bool {
    Codebase::relative(canonical_dir, real)
        .is_some_and(|r| Codebase::path_key(&r) == Codebase::path_key(path))
}

impl Codebase {
    /// Whether `real` is `path` inside `canonical_dir`: the check every read of a
    /// project file makes before it opens one.
    pub(crate) fn real_path_is(real: &Path, canonical_dir: &Path, path: &str) -> bool {
        names_itself(real, canonical_dir, path)
    }

    /// Indexes one file, `path` relative to `dir` with '/', in one write.
    /// `true` when it wrote.
    pub(super) async fn index_file(
        &self,
        project: &ProjectId,
        dir: &Path,
        path: &str,
    ) -> anyhow::Result<bool> {
        let store = &self.inner.store;
        match self.read_file(project, dir, path, None).await? {
            Read::Same => Ok(false),
            Read::Gone(key) => {
                store.delete_code_file(project, &key).await?;
                Ok(true)
            }
            Read::Changed(row) => {
                store.write_code_files(project, vec![*row]).await?;
                Ok(true)
            }
        }
    }

    /// Reads one file, writing nothing: `Same` when its path, size and modified
    /// time equal its row, else read, and parsed on a blocking thread. A file that
    /// is gone, or is not a regular file (a link is never followed), is `Gone`, but
    /// only while the folder itself exists: a folder that vanished keeps its
    /// index. Before it opens the file, its canonical path must be `path` inside
    /// the folder's canonical path, or it is skipped and logged. On failure the
    /// file keeps its old row, so the next scan does it again. A scan gives the
    /// stored stamps and the folder's canonical path in `known`.
    async fn read_file(
        &self,
        project: &ProjectId,
        dir: &Path,
        path: &str,
        known: Option<&Known>,
    ) -> anyhow::Result<Read> {
        let store = &self.inner.store;
        let key = Codebase::path_key(path);
        let full = dir.join(path);
        let meta = match tokio::fs::symlink_metadata(&full).await {
            Ok(m) if m.is_file() => Some(m),
            Ok(_) => None,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        let Some(meta) = meta else {
            return Ok(if Codebase::folder_exists(dir).await {
                Read::Gone(key)
            } else {
                Read::Same
            });
        };
        let Some(language) = shadows_index::Language::of(path) else {
            return Ok(Read::Same);
        };
        let (size, modified_ms) = Codebase::stamp(&meta);
        let stamp = (path.to_string(), size, modified_ms);
        let unchanged = match known {
            Some(known) => known.stamps.get(&key) == Some(&stamp),
            None => store.code_file_stamp(project, &key).await? == Some(stamp),
        };
        if unchanged {
            return Ok(Read::Same);
        }
        let canonical_dir = match known {
            Some(known) => known.canonical_dir.clone(),
            None => tokio::fs::canonicalize(dir).await?,
        };
        let real = tokio::fs::canonicalize(&full).await?;
        if !names_itself(&real, &canonical_dir, path) {
            tracing::warn!(
                project = project.as_str(),
                path = %path,
                real = %real.display(),
                "code.outside_folder"
            );
            return Ok(Read::Same);
        }
        // At most one byte past the cap is read: a file that grew past it
        // since its size was taken is too_large, and the next scan sees its
        // new stamp.
        let bytes = if size as u64 > MAX_BYTES {
            None
        } else {
            let mut bytes = Vec::new();
            let file = tokio::fs::File::open(&real).await?;
            file.take(MAX_BYTES + 1).read_to_end(&mut bytes).await?;
            Some(bytes).filter(|b| b.len() as u64 <= MAX_BYTES)
        };
        let at = path.to_string();
        let (skipped, outline) = tokio::task::spawn_blocking(move || {
            let text = match bytes {
                None => Err("too_large"),
                Some(b) if b[..b.len().min(BINARY_PROBE)].contains(&0) => Err("binary"),
                Some(b) => String::from_utf8(b).map_err(|_| "not_utf8"),
            };
            match text {
                Ok(text) => (None, language.read(&at, &text)),
                Err(reason) => (Some(reason), Default::default()),
            }
        })
        .await?;
        Ok(Read::Changed(Box::new(FileRow {
            path_key: key,
            path: path.to_string(),
            size,
            modified_ms,
            language: language.name(),
            skipped,
            outline,
        })))
    }

    /// Writes what the batch gathered and empties it; answers how many files.
    async fn write_batch(&self, project: &ProjectId, batch: &mut Batch) -> anyhow::Result<u32> {
        let rows = std::mem::take(batch).rows;
        let count = rows.len() as u32;
        if count > 0 {
            self.inner.store.write_code_files(project, rows).await?;
        }
        Ok(count)
    }

    /// Indexes the project's folder, `READERS` files at a time and one batch of
    /// changes per write, reporting
    /// into `progress` and ending early when it says stop. A project with no
    /// folder, or whose folder is missing, keeps its index untouched. Logs
    /// `code.scan`; answers how many files it wrote or deleted, and the
    /// listing's file stamps, from which the worker finds what changed.
    pub(super) async fn scan_project(
        &self,
        project: &ProjectId,
        progress: &Progress,
    ) -> Result<Scanned, CodebaseError> {
        let started = Instant::now();
        let store = &self.inner.store;
        let Some(directory) = self.inner.projects.get(project).await?.directory else {
            return Ok(Scanned::default());
        };
        let dir = PathBuf::from(directory);
        if !Codebase::folder_exists(&dir).await {
            return Ok(Scanned::default());
        }
        let walked = {
            let dir = dir.clone();
            match tokio::task::spawn_blocking(move || walk(&dir, None)).await {
                Ok(walked) => walked,
                Err(error) => {
                    tracing::warn!(project = project.as_str(), error = %error, "code.walk_failed");
                    return Ok(Scanned::default());
                }
            }
        };
        // Read once: a file the watcher writes during the walk only differs
        // from its stamp here, so it is indexed again.
        let known = match (
            store.code_file_stamps(project).await,
            tokio::fs::canonicalize(&dir).await,
        ) {
            (Ok(stamps), Ok(canonical_dir)) => Some(Known {
                stamps,
                canonical_dir,
            }),
            _ => None,
        };
        progress
            .found
            .store(walked.paths.len() as u32, Ordering::Relaxed);
        progress.done.store(0, Ordering::Relaxed);
        let seen: HashSet<String> = walked.paths.iter().map(|p| Codebase::path_key(p)).collect();
        let known = Arc::new(known);
        let mut indexed = 0;
        let mut batch = Batch::default();
        let mut paths = walked.paths.iter();
        let mut reading = JoinSet::new();
        loop {
            if progress.stop.load(Ordering::Relaxed) {
                return Ok(Scanned {
                    indexed,
                    files: None,
                });
            }
            while reading.len() < READERS
                && let Some(path) = paths.next()
            {
                let (code, project, dir) = (self.clone(), project.clone(), dir.clone());
                let (path, known) = (path.clone(), known.clone());
                reading.spawn(async move {
                    let read = code
                        .read_file(&project, &dir, &path, known.as_ref().as_ref())
                        .await;
                    (path, read)
                });
            }
            let Some(done) = reading.join_next().await else {
                break;
            };
            progress.done.fetch_add(1, Ordering::Relaxed);
            let Ok((path, read)) = done else {
                tracing::warn!(project = project.as_str(), "code.index_failed");
                continue;
            };
            let written = match read {
                Ok(Read::Same) => Ok(0),
                Ok(Read::Gone(key)) => store
                    .delete_code_file(project, &key)
                    .await
                    .map(|()| 1)
                    .map_err(anyhow::Error::from),
                Ok(Read::Changed(row)) => {
                    batch.add(*row);
                    if batch.full() {
                        self.write_batch(project, &mut batch).await
                    } else {
                        Ok(0)
                    }
                }
                Err(error) => Err(error),
            };
            match written {
                Ok(written) => indexed += written,
                Err(error) => tracing::warn!(
                    project = project.as_str(),
                    path = %path,
                    error = %error,
                    "code.index_failed"
                ),
            }
        }
        match self.write_batch(project, &mut batch).await {
            Ok(written) => indexed += written,
            Err(error) => {
                tracing::warn!(project = project.as_str(), error = %error, "code.index_failed")
            }
        }
        let files = self.record_inventory(project, &dir).await;
        // A walk that could not read an entry may have missed files
        // that are still there, so it deletes nothing; the next scan does.
        // Nor does a folder that vanished during the scan: its index is kept.
        if walked.incomplete || !Codebase::folder_exists(&dir).await {
            tracing::warn!(project = project.as_str(), "code.walk_incomplete");
            return Ok(Scanned { indexed, files });
        }
        for key in store.code_file_keys(project).await? {
            if seen.contains(&key) {
                continue;
            }
            match store.delete_code_file(project, &key).await {
                Ok(()) => indexed += 1,
                Err(error) => {
                    tracing::warn!(
                        project = project.as_str(),
                        path = %key,
                        error = %error,
                        "code.index_failed"
                    )
                }
            }
        }
        tracing::info!(
            project = project.as_str(),
            seen = walked.paths.len(),
            indexed,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "code.scan"
        );
        Ok(Scanned { indexed, files })
    }
}

impl Codebase {
    /// The language a path's extension names, or None. The scan writes it on
    /// a file's row and the inventory answers it.
    pub(super) fn language_for(path: &Path) -> Option<&'static str> {
        Some(shadows_index::Language::of(path.to_str()?)?.name())
    }
}

impl Codebase {
    /// The settings the index's walk and the file listing share: the folder's
    /// own ignore files, no parent's and no global one, no link followed; with
    /// `hidden`, nothing hidden.
    pub(super) fn walker(dir: &Path, hidden: bool) -> ignore::WalkBuilder {
        let mut builder = ignore::WalkBuilder::new(dir);
        builder
            .parents(false)
            .git_global(false)
            .require_git(false)
            .follow_links(false)
            .hidden(hidden);
        builder
    }

    /// Folders never walked, with or without a `.gitignore`.
    pub(super) fn never_walked(name: &str) -> bool {
        name == "target" || name == "node_modules"
    }

    /// Folders whose files are listed but never read for what they define.
    fn never_indexed(name: &str) -> bool {
        Self::never_walked(name) || NOT_OURS.contains(&name)
    }

    /// The walk's filter for a path relative to the project's folder: nothing
    /// under `target/` or `node_modules/`, nothing hidden, and only a language
    /// the table knows. The ignore files are the walk's own.
    pub(super) fn keeps(path: &Path) -> bool {
        let visible = path.components().all(|c| match c {
            Component::Normal(n) => n
                .to_str()
                .is_some_and(|n| !Codebase::never_indexed(n) && !n.starts_with('.')),
            _ => false,
        });
        visible && Codebase::language_for(path).is_some()
    }

    /// The key a path is stored and compared under: on Windows `Foo.rs` and `foo.rs`
    /// are one file.
    pub fn path_key(path: &str) -> String {
        if cfg!(windows) {
            path.to_lowercase()
        } else {
            path.to_string()
        }
    }

    /// Whether the project's folder is there: rows are deleted only while it is.
    pub(super) async fn folder_exists(dir: &Path) -> bool {
        tokio::fs::metadata(dir).await.is_ok_and(|m| m.is_dir())
    }

    /// A file's size and modified time in milliseconds, as `code_file` stores them.
    pub(super) fn stamp(meta: &std::fs::Metadata) -> (i64, i64) {
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        (meta.len() as i64, modified_ms)
    }

    /// A path relative to `dir`, with '/'; `None` outside it or not UTF-8.
    pub(super) fn relative(dir: &Path, path: &Path) -> Option<String> {
        let parts: Option<Vec<&str>> = path
            .strip_prefix(dir)
            .ok()?
            .components()
            .map(|c| c.as_os_str().to_str())
            .collect();
        Some(parts?.join("/"))
    }

    /// Of `paths`, the keys of those the walk would keep now: on disk, passing
    /// `keeps`, and named by no ignore file on their way (blocking).
    pub(super) fn kept_now(dir: &Path, paths: &[String]) -> HashSet<String> {
        let walked = walk(dir, Some(Only::over(paths)));
        walked.paths.iter().map(|p| Codebase::path_key(p)).collect()
    }
}
