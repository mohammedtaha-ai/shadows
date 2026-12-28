//! One job: how much code a project holds, and how it divides into areas of a like size
//! that one reader each can take.

use std::collections::BTreeMap;

use core_db::StorageError;
use core_projects::ProjectId;
use sqlx::SqliteConnection;

use super::store::CodeStore;
use super::{Codebase, CodebaseError};

/// What the index holds of a project, as numbers.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct CodeSize {
    /// Indexed files, those that only style or describe data with them.
    pub files: u32,
    /// The files of a programming language.
    pub code_files: u32,
    pub bytes: u64,
    /// The most used first.
    pub languages: Vec<LanguageCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct LanguageCount {
    pub language: String,
    pub files: u32,
}

/// Some folders and loose files of a project that belong together.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CodeArea {
    pub title: String,
    /// A folder with all under it, or `folder/*` for the files right in it. `*` is the
    /// project's own folder.
    pub paths: Vec<String>,
    pub files: u32,
    pub bytes: u64,
}

/// What styles, describes or configures: a project of these alone is no program yet.
const NOT_CODE: &str = "('css', 'scss', 'sql', 'graphql', 'protobuf', 'prisma', 'json', 'yaml', \
                        'toml', 'markdown', 'html')";
/// More of one file than this is a bundle or data, which nobody reads whole.
const FILE_BYTES: u64 = 40_000;
/// What an area aims to hold; a big project's areas grow so that there are `AREAS_MAX`.
const AREA_BYTES: u64 = 90_000;
const AREA_FILES: u32 = 24;
const AREAS_MAX: usize = 12;

impl Codebase {
    /// The index's own counts, in the caller's snapshot.
    pub async fn size_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<CodeSize, StorageError> {
        let rows: Vec<(String, i64, i64, bool)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT language, COUNT(*), SUM(size), language NOT IN {NOT_CODE} FROM code_file
              WHERE project_id = ? AND skipped_reason IS NULL
              GROUP BY language ORDER BY COUNT(*) DESC, language"
        )))
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        let mut size = CodeSize::default();
        for (language, files, bytes, code) in rows {
            let files = files as u32;
            size.files += files;
            size.bytes += bytes as u64;
            size.code_files += if code { files } else { 0 };
            size.languages.push(LanguageCount { language, files });
        }
        Ok(size)
    }

    /// The project's code divided by its folders, in path order: neighbours that are small
    /// go together, a folder too big for one opens.
    pub async fn areas_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<CodeArea>, StorageError> {
        let mut files = CodeStore::file_sizes(conn, project).await?;
        for (_, bytes) in &mut files {
            *bytes = (*bytes).min(FILE_BYTES);
        }
        Ok(divide(&files))
    }

    /// The public names each file defines at its top, by path; a test's are left out.
    pub async fn definitions(
        &self,
        project: &ProjectId,
    ) -> Result<BTreeMap<String, Vec<String>>, CodebaseError> {
        let reader = self.inner.store.storage.reader();
        let mut read = reader.acquire().await.map_err(StorageError::from)?;
        let files = CodeStore::file_sizes(&mut read, project).await?;
        let mut out: BTreeMap<String, Vec<String>> =
            files.into_iter().map(|(path, _)| (path, vec![])).collect();
        for (path, name, _, public) in self.inner.store.top_symbols(project).await? {
            if public && let Some(names) = out.get_mut(&path) {
                names.push(name);
            }
        }
        Ok(out)
    }
}

impl CodeArea {
    /// Whether `path` is one of the area's files.
    pub fn holds(&self, path: &str) -> bool {
        self.paths.iter().any(
            |own| match own.strip_suffix('*').map(|p| p.trim_end_matches('/')) {
                Some(folder) => above(path) == folder,
                None => path
                    .strip_prefix(own.as_str())
                    .is_some_and(|rest| rest.starts_with('/')),
            },
        )
    }
}

fn above(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

#[derive(Default)]
struct Folder {
    /// The files right in it.
    own: (u32, u64),
    /// With all under it.
    all: (u32, u64),
    inside: BTreeMap<String, Folder>,
}

/// A piece no smaller division was needed for: its path as an area names it.
type Piece = (String, (u32, u64));

fn divide(files: &[(String, u64)]) -> Vec<CodeArea> {
    let mut root = Folder::default();
    for (path, bytes) in files {
        let mut at = &mut root;
        at.all = (at.all.0 + 1, at.all.1 + bytes);
        for name in above(path).split('/').filter(|name| !name.is_empty()) {
            at = at.inside.entry(name.to_string()).or_default();
            at.all = (at.all.0 + 1, at.all.1 + bytes);
        }
        at.own = (at.own.0 + 1, at.own.1 + bytes);
    }
    let (mut count, mut bytes) = (AREA_FILES, AREA_BYTES);
    loop {
        let mut pieces = Vec::new();
        cut(&root, "", (count, bytes), &mut pieces);
        let areas = pack(pieces, (count, bytes));
        if areas.len() <= AREAS_MAX {
            return areas;
        }
        (count, bytes) = (count + count / 4, bytes + bytes / 4);
    }
}

fn fits((files, bytes): (u32, u64), limit: (u32, u64)) -> bool {
    files <= limit.0 && bytes <= limit.1
}

fn cut(folder: &Folder, path: &str, limit: (u32, u64), out: &mut Vec<Piece>) {
    if !path.is_empty() && (fits(folder.all, limit) || folder.inside.is_empty()) {
        out.push((path.to_string(), folder.all));
        return;
    }
    if folder.own.0 > 0 {
        let own = if path.is_empty() {
            "*".into()
        } else {
            format!("{path}/*")
        };
        out.push((own, folder.own));
    }
    for (name, inside) in &folder.inside {
        let path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        cut(inside, &path, limit, out);
    }
}

fn pack(pieces: Vec<Piece>, limit: (u32, u64)) -> Vec<CodeArea> {
    let mut areas: Vec<CodeArea> = Vec::new();
    for (path, (files, bytes)) in pieces {
        match areas.last_mut() {
            Some(area) if fits((area.files + files, area.bytes + bytes), limit) => {
                area.paths.push(path);
                area.files += files;
                area.bytes += bytes;
            }
            _ => areas.push(CodeArea {
                title: String::new(),
                paths: vec![path],
                files,
                bytes,
            }),
        }
    }
    for area in &mut areas {
        area.title = title(&area.paths);
    }
    areas
}

/// The first few paths as a person reads them.
fn title(paths: &[String]) -> String {
    let named = |path: &String| match path.as_str() {
        "*" => "project folder".to_string(),
        path => path.trim_end_matches("/*").to_string(),
    };
    let mut names: Vec<String> = paths.iter().map(named).collect();
    names.dedup();
    let more = names.len().saturating_sub(3);
    names.truncate(3);
    let shown = names.join(", ");
    if more > 0 {
        format!("{shown} and {more} more")
    } else {
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(areas: &[CodeArea], path: &str) -> usize {
        areas.iter().filter(|area| area.holds(path)).count()
    }

    #[test]
    fn every_file_is_in_one_area_and_no_project_has_more_than_twelve() {
        let mut files = vec![("main.py".to_string(), 900), ("a/top.py".to_string(), 10)];
        for part in 0..40 {
            for file in 0..30 {
                files.push((format!("a/part{part}/deep/file{file}.py"), 4_000));
            }
        }
        // A folder whose name begins another's is not its parent.
        files.push(("a/part1/deep2/x.py".into(), 10));
        let areas = divide(&files);
        assert!(
            areas.len() <= AREAS_MAX && areas.len() > 4,
            "{}",
            areas.len()
        );
        for (path, _) in &files {
            assert_eq!(held(&areas, path), 1, "{path}");
        }
        assert_eq!(
            areas.iter().map(|a| a.files as usize).sum::<usize>(),
            files.len()
        );
    }

    #[test]
    fn a_small_project_is_a_few_areas_by_folder() {
        let files: Vec<_> = (0..20)
            .map(|n| (format!("src/api/f{n}.ts"), 3_000))
            .chain((0..20).map(|n| (format!("src/pages/p{n}.tsx"), 3_000)))
            .chain([("vite.config.ts".to_string(), 300)])
            .collect();
        let areas = divide(&files);
        let titles: Vec<_> = areas.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(titles, ["project folder, src/api", "src/pages"]);
    }
}
