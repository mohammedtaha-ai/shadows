//! One job: which file of a project uses which, by its imports — for all of it,
//! for texts that are not on disk, and as the small survey a person or an agent
//! reads in place of the code.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use shadows_index::Language;

use super::Codebase;
use super::resolve::{Resolver, Settings, folder};
use crate::CodebaseError;
use crate::model::{FileUse, FolderUse, Imports, IndexState, Survey, SurveyFolder, TextImports};
use core_projects::ProjectId;

/// The most folders and the most pairs of them one survey names.
const FOLDERS_MAX: usize = 150;
const PAIRS_MAX: usize = 200;
/// Names a survey gives of one folder, and files of one pair.
const NAMES: usize = 3;
const PAIR_EXAMPLES: usize = 2;

impl Codebase {
    /// Every import of the project's files that names another of them, in path and
    /// line order. A test's and a generated file's are left out.
    pub async fn imports(&self, project: &ProjectId) -> Result<Imports, CodebaseError> {
        let index = self.index_state(project).await?;
        let resolver = self.resolver(project).await?;
        let (found, unresolved) = Self::off_thread(move || resolver.all()).await?;
        Ok(Imports {
            index,
            found,
            unresolved,
        })
    }

    /// What each text imports, read as the file at its path, by the index as the
    /// files are now. `changed` are read again first: the watcher may not have
    /// seen them yet.
    pub async fn imports_of(
        &self,
        project: &ProjectId,
        changed: &[String],
        texts: Vec<(String, String)>,
    ) -> Result<Vec<TextImports>, CodebaseError> {
        self.index_state(project).await?;
        if let Some(dir) = self.folder(project).await {
            for path in changed {
                if Self::keeps(std::path::Path::new(path))
                    && let Err(error) = self.index_file(project, &dir, path).await
                {
                    tracing::warn!(project = project.as_str(), %path, %error, "code.index_failed");
                }
            }
        }
        let resolver = self.resolver(project).await?;
        Self::off_thread(move || {
            texts
                .iter()
                .map(|(path, text)| {
                    let read = Language::of(path).map(|l| l.read(path, text));
                    resolver.of(path, &read.unwrap_or_default().imports)
                })
                .collect()
        })
        .await
    }

    /// The project as a tree of folders with what each defines, and which folder
    /// uses which: what an agent reads to tell a project's structure. Deep folders
    /// of a big project are counted in the one above, and `note` says so.
    pub async fn survey(&self, project: &ProjectId) -> Result<Survey, CodebaseError> {
        let index = self.index_state(project).await?;
        let resolver = self.resolver(project).await?;
        let symbols = self.inner.store.top_symbols(project).await?;
        Self::off_thread(move || survey(index, &resolver, symbols)).await
    }

    async fn resolver(&self, project: &ProjectId) -> Result<Resolver, CodebaseError> {
        let files = self.inner.store.known_files(project).await?;
        let dir = self.folder(project).await.unwrap_or_else(PathBuf::new);
        Self::off_thread(move || {
            let settings = Settings::read(&dir, files.keys().map(String::as_str));
            Resolver::new(files, settings)
        })
        .await
    }

    async fn off_thread<T: Send + 'static>(
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, CodebaseError> {
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|error| core_db::StorageError::Unavailable(error.to_string()).into())
    }
}

impl Resolver {
    /// What `path` uses of the project, each target once, and the imports that name
    /// nothing here.
    fn of(&self, path: &str, imports: &[shadows_index::Import]) -> TextImports {
        let mut seen = BTreeSet::new();
        let mut unresolved = Vec::new();
        let mut found = Vec::new();
        for import in imports {
            let targets = self.targets(path, &import.name);
            if targets.is_empty() {
                unresolved.push(import.name.clone());
            } else if seen.insert(targets.clone()) {
                found.push(FileUse {
                    path: path.to_string(),
                    line: import.line,
                    name: import.name.clone(),
                    targets,
                });
            }
        }
        TextImports { found, unresolved }
    }

    fn all(&self) -> (Vec<FileUse>, u32) {
        let (mut found, mut unresolved) = (Vec::new(), 0);
        for (path, known) in self.files() {
            if Language::test_path(path) {
                continue;
            }
            let read = self.of(path, &known.imports);
            found.extend(read.found);
            unresolved += read.unresolved.len() as u32;
        }
        (found, unresolved)
    }
}

fn survey(
    index: IndexState,
    resolver: &Resolver,
    symbols: Vec<(String, String, String, bool)>,
) -> Survey {
    let depth = |path: &str| folder(path).split('/').filter(|p| !p.is_empty()).count();
    let deepest = resolver.files().keys().map(|p| depth(p)).max().unwrap_or(0);
    let shown = |path: &str, levels: usize| {
        let parts: Vec<&str> = folder(path).split('/').take(levels).collect();
        parts.join("/")
    };
    let folders_at = |levels: usize| {
        let all: BTreeSet<String> = resolver.files().keys().map(|p| shown(p, levels)).collect();
        all.len()
    };
    let levels = (0..=deepest)
        .rev()
        .find(|levels| folders_at(*levels) <= FOLDERS_MAX)
        .unwrap_or(0);
    let mut folders: BTreeMap<String, SurveyFolder> = BTreeMap::new();
    for path in resolver.files().keys() {
        let at = shown(path, levels);
        let folder = folders.entry(at.clone()).or_insert_with(|| SurveyFolder {
            path: at,
            files: 0,
            symbols: 0,
            kinds: BTreeMap::new(),
            examples: Vec::new(),
        });
        folder.files += 1;
    }
    for (path, name, kind, public) in symbols {
        let Some(folder) = folders.get_mut(&shown(&path, levels)) else {
            continue;
        };
        folder.symbols += 1;
        *folder.kinds.entry(kind).or_default() += 1;
        if public && folder.examples.len() < NAMES && !Language::test_path(&path) {
            folder.examples.push(name);
        }
    }
    let (found, unresolved) = resolver.all();
    let mut pairs: HashMap<(String, String), FolderUse> = HashMap::new();
    for used in &found {
        for target in &used.targets {
            let (from, to) = (shown(&used.path, levels), shown(target, levels));
            if from == to {
                continue;
            }
            let pair = pairs
                .entry((from.clone(), to.clone()))
                .or_insert_with(|| FolderUse {
                    from,
                    to,
                    count: 0,
                    examples: Vec::new(),
                });
            pair.count += 1;
            if pair.examples.len() < PAIR_EXAMPLES {
                pair.examples
                    .push(format!("{}:{} uses {target}", used.path, used.line));
            }
        }
    }
    let mut uses: Vec<FolderUse> = pairs.into_values().collect();
    uses.sort_by(|a, b| (b.count, &a.from, &a.to).cmp(&(a.count, &b.from, &b.to)));
    let mut notes = Vec::new();
    if levels < deepest {
        notes.push(format!(
            "folders deeper than {levels} levels are counted in the one above"
        ));
    }
    if uses.len() > PAIRS_MAX {
        notes.push(format!(
            "the {PAIRS_MAX} most used pairs of {} are shown",
            uses.len()
        ));
        uses.truncate(PAIRS_MAX);
    }
    uses.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
    if !matches!(index, IndexState::Ready) {
        notes.push("the files are still being read, or could not be: ask again".into());
    }
    Survey {
        index,
        folders: folders.into_values().collect(),
        uses,
        unresolved,
        note: (!notes.is_empty()).then(|| notes.join("; ")),
    }
}
