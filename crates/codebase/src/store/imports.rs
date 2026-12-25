//! One job: the SQL of what each file imports, and of the rows the survey and the
//! resolver read at once for a whole project.

use std::collections::BTreeMap;

use sqlx::SqliteConnection;

use super::{CodeStore, FileRow};
use crate::resolve::Known;
use core_db::StorageError;
use core_projects::ProjectId;
use shadows_index::Import;

/// The languages whose imports are found by what a file defines.
const BY_NAME: &str = "('rust', 'php', 'java', 'kotlin', 'csharp')";

/// A top definition of a file: its path, name, kind, whether others may use it.
pub(crate) type TopSymbol = (String, String, String, bool);

impl CodeStore {
    /// Replaces what `file` imports, in the caller's write.
    pub(super) async fn write_imports_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        file: &FileRow,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM code_import WHERE project_id = ? AND path_key = ?")
            .bind(project.as_str())
            .bind(&file.path_key)
            .execute(&mut *conn)
            .await?;
        if file.outline.imports.is_empty() {
            return Ok(());
        }
        let rows: Vec<_> = (file.outline.imports.iter().enumerate())
            .map(|(at, import)| serde_json::json!([at, import.line, import.name]))
            .collect();
        sqlx::query(
            "INSERT INTO code_import (project_id, path_key, ordinal, line, name)
             SELECT ?1, ?2, value ->> 0, value ->> 1, value ->> 2 FROM json_each(?3)",
        )
        .bind(project.as_str())
        .bind(&file.path_key)
        .bind(serde_json::Value::Array(rows).to_string())
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Every indexed file with its package, what it defines at its top where that
    /// is asked by name, and its imports.
    pub(crate) async fn known_files(
        &self,
        project: &ProjectId,
    ) -> Result<BTreeMap<String, Known>, StorageError> {
        let mut snapshot = self.storage.reader().begin().await?;
        let files: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT path, package FROM code_file WHERE project_id = ? ORDER BY path_key",
        )
        .bind(project.as_str())
        .fetch_all(&mut *snapshot)
        .await?;
        let mut out: BTreeMap<String, Known> = files
            .into_iter()
            .map(|(path, package)| {
                let known = Known {
                    package,
                    ..Known::default()
                };
                (path, known)
            })
            .collect();
        let defined: Vec<(String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT f.path, s.name FROM code_file f
               JOIN code_symbol s ON s.project_id = f.project_id AND s.path_key = f.path_key
              WHERE f.project_id = ? AND f.language IN {BY_NAME}
                AND s.ordinal > 0 AND s.parent IS NULL",
        )))
        .bind(project.as_str())
        .fetch_all(&mut *snapshot)
        .await?;
        for (path, name) in defined {
            if let Some(known) = out.get_mut(&path) {
                known.defined.insert(name);
            }
        }
        let imports: Vec<(String, i64, String)> = sqlx::query_as(
            "SELECT f.path, i.line, i.name FROM code_import i
               JOIN code_file f ON f.project_id = i.project_id AND f.path_key = i.path_key
              WHERE i.project_id = ? ORDER BY i.path_key, i.ordinal",
        )
        .bind(project.as_str())
        .fetch_all(&mut *snapshot)
        .await?;
        for (path, line, name) in imports {
            if let Some(known) = out.get_mut(&path) {
                let line = u32::try_from(line).unwrap_or(u32::MAX);
                known.imports.push(Import { name, line });
            }
        }
        snapshot.commit().await?;
        Ok(out)
    }

    /// Every file read into the index with its size, in path order.
    pub(crate) async fn file_sizes(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<(String, u64)>, StorageError> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT path, size FROM code_file
              WHERE project_id = ? AND skipped_reason IS NULL ORDER BY path_key",
        )
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        Ok((rows.into_iter())
            .map(|(path, size)| (path, size as u64))
            .collect())
    }

    /// What every file defines at its top, in path and file order.
    pub(crate) async fn top_symbols(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<TopSymbol>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT path, name, kind, public FROM code_symbol
              WHERE project_id = ? AND ordinal > 0 AND parent IS NULL
              ORDER BY path_key, ordinal",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?)
    }
}
