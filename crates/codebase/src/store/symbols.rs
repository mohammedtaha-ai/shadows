//! One job: the symbol index's SQL — what each file defines, and the words it
//! is found by.

use sqlx::SqliteConnection;

use super::{CodeStore, FileRow};
use crate::model::CodeSymbol;
use core_db::StorageError;
use core_projects::ProjectId;
use shadows_index::Words;

/// One stored row, and how well it matched (`bm25`, smaller is better).
type SymbolRow = (
    String,
    String,
    String,
    Option<String>,
    i64,
    i64,
    String,
    Option<String>,
    bool,
    bool,
);

/// File names that say nothing: such a file is found by its folder's name.
const NAMELESS: &[&str] = &[
    "mod", "index", "lib", "main", "__init__", "page", "route", "+page",
];

impl CodeStore {
    /// Replaces what `file` defines, its own row first, in the caller's write.
    /// Two statements a file, whatever it holds, keep the write lock short.
    pub(super) async fn write_symbols_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        file: &FileRow,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM code_symbol WHERE project_id = ? AND path_key = ?")
            .bind(project.as_str())
            .bind(&file.path_key)
            .execute(&mut *conn)
            .await?;
        let rows = Self::symbol_rows(file);
        sqlx::query(
            "INSERT INTO code_symbol (project_id, path_key, ordinal, path, name, kind, parent,
                                      line, end_line, signature, doc, public, test)
             SELECT ?1, ?2, value ->> 0, ?3, value ->> 1, value ->> 2, value ->> 3, value ->> 4,
                    value ->> 5, value ->> 6, value ->> 7, value ->> 8, value ->> 9
               FROM json_each(?4)",
        )
        .bind(project.as_str())
        .bind(&file.path_key)
        .bind(&file.path)
        .bind(&rows)
        .execute(&mut *conn)
        .await?;
        sqlx::query(
            "INSERT INTO code_symbol_search (rowid, name, parent, path, signature, doc)
             SELECT s.id, r.value ->> 10, r.value ->> 11, r.value ->> 12, r.value ->> 13, s.doc
               FROM json_each(?3) AS r
              CROSS JOIN code_symbol AS s
                 ON s.project_id = ?1 AND s.path_key = ?2 AND s.ordinal = r.value ->> 0",
        )
        .bind(project.as_str())
        .bind(&file.path_key)
        .bind(&rows)
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// The file's rows as JSON arrays: the ten stored values, then the searched words.
    fn symbol_rows(file: &FileRow) -> String {
        let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let stem = name.split('.').next().unwrap_or(name);
        let place = |path: &str| {
            path.split('/')
                .map(Words::searchable)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut named = Words::searchable(stem);
        if NAMELESS.contains(&stem) {
            named.push(' ');
            named.push_str(&Words::searchable(
                folder.rsplit('/').next().unwrap_or_default(),
            ));
        }
        let path = file
            .path
            .rsplit_once('.')
            .map_or(file.path.as_str(), |(p, _)| p);
        let path_words = place(path);
        let test = shadows_index::Language::test_path(&file.path);
        let mut rows = vec![serde_json::json!([
            0,
            name,
            "file",
            serde_json::Value::Null,
            1,
            file.outline.lines.max(1),
            "",
            file.outline.doc,
            1,
            i64::from(test),
            named,
            "",
            place(folder),
            ""
        ])];
        for (i, s) in file.outline.symbols.iter().enumerate() {
            rows.push(serde_json::json!([
                i + 1,
                s.name,
                s.kind,
                s.parent,
                s.line,
                s.end_line.max(s.line),
                s.signature,
                s.doc,
                i64::from(s.public),
                i64::from(s.test),
                Words::searchable(&s.name),
                s.parent.as_deref().map(Words::searchable),
                path_words,
                Words::of(&s.signature).join(" ")
            ]));
        }
        serde_json::Value::Array(rows).to_string()
    }

    /// Rows named exactly `name` (ASCII case ignored), inside `parent` when given.
    pub(crate) async fn symbols_named(
        &self,
        project: &ProjectId,
        (name, parent): (&str, Option<&str>),
        prefix: &str,
        limit: i64,
    ) -> Result<Vec<CodeSymbol>, StorageError> {
        let rows: Vec<SymbolRow> = sqlx::query_as(
            "SELECT path, name, kind, parent, line, end_line, signature, doc, public, test
               FROM code_symbol
              WHERE project_id = ?1 AND name = ?2 COLLATE NOCASE
                AND (?3 IS NULL OR parent = ?3 COLLATE NOCASE
                     OR lower(parent) LIKE '%.' || lower(?3))
                AND (?4 = '' OR path_key = ?4 OR (path_key >= ?4 || '/' AND path_key < ?4 || '0'))
              ORDER BY test, name <> ?2, public DESC, parent IS NOT NULL, path_key, ordinal
              LIMIT ?5",
        )
        .bind(project.as_str())
        .bind(name)
        .bind(parent)
        .bind(prefix)
        .bind(limit)
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows.into_iter().map(CodeSymbol::from).collect())
    }

    /// The files at, under or ending with `path`, each as its own row, in path order.
    pub(crate) async fn files_at(
        &self,
        project: &ProjectId,
        path: &str,
        prefix: &str,
        limit: i64,
    ) -> Result<Vec<CodeSymbol>, StorageError> {
        let rows: Vec<SymbolRow> = sqlx::query_as(
            "SELECT path, name, kind, parent, line, end_line, signature, doc, public, test
               FROM code_symbol
              WHERE project_id = ?1 AND ordinal = 0
                AND (path_key = ?2 OR (path_key >= ?2 || '/' AND path_key < ?2 || '0')
                     OR substr(path_key, -length(?2) - 1) = '/' || ?2)
                AND (?3 = '' OR path_key = ?3 OR (path_key >= ?3 || '/' AND path_key < ?3 || '0'))
              ORDER BY path_key LIMIT ?4",
        )
        .bind(project.as_str())
        .bind(path)
        .bind(prefix)
        .bind(limit)
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows.into_iter().map(CodeSymbol::from).collect())
    }

    /// Rows the words match, best first. `words` is an FTS5 expression.
    pub(crate) async fn symbols_matching(
        &self,
        project: &ProjectId,
        words: &str,
        prefix: &str,
        tests: bool,
        limit: i64,
    ) -> Result<Vec<CodeSymbol>, StorageError> {
        // A thing other files use, declared at the top, is what a person means
        // by "where is"; a constant or a handler inside another function rarely is.
        // `CROSS JOIN` keeps the words first: SQLite may otherwise walk the whole
        // project and ask the word index once per symbol.
        let rows: Vec<SymbolRow> = sqlx::query_as(
            "SELECT s.path, s.name, s.kind, s.parent, s.line, s.end_line, s.signature, s.doc,
                    s.public, s.test
               FROM code_symbol_search
              CROSS JOIN code_symbol AS s ON s.id = code_symbol_search.rowid
              WHERE code_symbol_search MATCH ?1 AND s.project_id = ?2 AND s.test = ?4
                AND (?3 = '' OR s.path_key = ?3
                     OR (s.path_key >= ?3 || '/' AND s.path_key < ?3 || '0'))
              ORDER BY bm25(code_symbol_search, 10.0, 4.0, 4.0, 1.0, 3.0)
                       - 1.5 * s.public
                       + CASE WHEN s.kind IN ('constant', 'variable', 'property', 'column')
                              THEN 2.0 ELSE 0.0 END,
                       s.path_key, s.ordinal
              LIMIT ?5",
        )
        .bind(words)
        .bind(project.as_str())
        .bind(prefix)
        .bind(tests)
        .bind(limit)
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows.into_iter().map(CodeSymbol::from).collect())
    }

    /// Every row at or under `prefix`, files first within each, in path order;
    /// with `shared`, only the files and what other files may use of them, no test.
    pub(crate) async fn symbols_under(
        &self,
        project: &ProjectId,
        prefix: &str,
        shared: bool,
        limit: i64,
    ) -> Result<Vec<CodeSymbol>, StorageError> {
        let rows: Vec<SymbolRow> = sqlx::query_as(
            "SELECT path, name, kind, parent, line, end_line, signature, doc, public, test
               FROM code_symbol
              WHERE project_id = ?1
                AND (?2 = '' OR path_key = ?2 OR (path_key >= ?2 || '/' AND path_key < ?2 || '0'))
                AND (?3 = 0 OR (test = 0 AND (ordinal = 0 OR public = 1)))
              ORDER BY path_key, ordinal LIMIT ?4",
        )
        .bind(project.as_str())
        .bind(prefix)
        .bind(shared)
        .bind(limit)
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows.into_iter().map(CodeSymbol::from).collect())
    }
}

impl From<SymbolRow> for CodeSymbol {
    fn from(row: SymbolRow) -> Self {
        let (path, name, kind, parent, line, end_line, signature, doc, public, test) = row;
        let at = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
        CodeSymbol {
            path,
            name,
            kind,
            parent,
            line: at(line),
            end_line: at(end_line),
            signature,
            doc,
            public,
            test,
        }
    }
}
