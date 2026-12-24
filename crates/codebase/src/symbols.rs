//! One job: answering from the symbol index — what matches some words, and
//! what stands under a path. It reads no file and asks no language server.

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use super::Codebase;
use crate::CodebaseError;
use crate::model::{CodeSymbol, IndexState, SymbolHits, SymbolMatch, SymbolQuery};
use core_projects::ProjectId;
use shadows_index::{Language, Words};

/// How long a question waits for a project's first scan before it answers with
/// what is stored so far.
const FIRST_SCAN_WAIT: Duration = Duration::from_secs(5);
/// The most hits one question answers.
const LIMIT_MAX: u16 = 200;
/// Below this many full matches, rows matching only some words are added.
const ENOUGH: usize = 5;

impl Codebase {
    /// What the index holds for a question: exact names and paths first, then
    /// the rows holding every word (in the name, then with the place, then with
    /// the text), then, when those are few, the rows holding some.
    pub async fn symbols(
        &self,
        project: &ProjectId,
        query: SymbolQuery,
    ) -> Result<SymbolHits, CodebaseError> {
        if !(1..=LIMIT_MAX).contains(&query.limit) {
            return Err(CodebaseError::InvalidCommand(
                "limit must be 1 to 200".into(),
            ));
        }
        let prefix = Codebase::path_key(&Codebase::inside(&query.prefix)?);
        let index = self.index_state(project).await?;
        let store = &self.inner.store;
        let (limit, asked) = (usize::from(query.limit), query.query.trim());
        let room = limit as i64 + 1;
        let mut found = Found::default();
        if asked.is_empty() {
            let rows = store.symbols_under(project, &prefix, false, room).await?;
            found.add(SymbolMatch::Exact, rows);
            return Ok(found.answer(index, limit));
        }
        let path = asked.trim_matches('/').trim_start_matches("./");
        if (asked.contains('/') || Language::of(asked).is_some()) && !path.is_empty() {
            let key = Codebase::path_key(path);
            let files = store.files_at(project, &key, &prefix, room).await?;
            // One file is asked about for what it holds.
            if let [only] = files.as_slice() {
                let key = Codebase::path_key(&only.path);
                let rows = store.symbols_under(project, &key, false, room).await?;
                found.add(SymbolMatch::Exact, rows);
            } else {
                found.add(SymbolMatch::Exact, files);
            }
        }
        if !asked.contains(char::is_whitespace) && !asked.contains('/') {
            let parts: Vec<&str> = asked
                .split(['.', ':', '#'])
                .filter(|p| !p.is_empty())
                .collect();
            if let Some((name, parents)) = parts.split_last() {
                let name = name.trim_end_matches("()");
                let parent = Some(parents.join(".")).filter(|p| !p.is_empty());
                let rows = store
                    .symbols_named(project, (name, parent.as_deref()), &prefix, room)
                    .await?;
                found.add(SymbolMatch::Exact, rows);
            }
        }
        let words = Words::asked(asked);
        if words.is_empty() {
            return Ok(found.answer(index, limit));
        }
        let all = Self::terms(&words, " AND ", false);
        let tiers = [
            (SymbolMatch::Name, format!("{{name}} : ({all})")),
            (
                SymbolMatch::Place,
                format!("{{name parent path}} : ({all})"),
            ),
            (SymbolMatch::Text, format!("({all})")),
        ];
        // A test is named by a sentence, so it would match before the thing it
        // tests: tests come after everything else, unless they are asked for.
        let tests_first = words.iter().any(|w| matches!(w.as_str(), "test" | "tests"));
        for tests in [tests_first, !tests_first] {
            for (how, expression) in &tiers {
                if found.hits.len() > limit {
                    break;
                }
                let rows = store
                    .symbols_matching(project, expression, &prefix, tests, room)
                    .await?;
                found.add(*how, rows);
            }
            if !tests && found.hits.is_empty() {
                // "login" where the code says `sign_in`: a word's neighbours, never
                // mixed into an answer its own words gave.
                let said = Self::terms(&words, " AND ", true);
                let expression = format!("{{name parent path}} : ({said})");
                let rows = store
                    .symbols_matching(project, &expression, &prefix, false, room)
                    .await?;
                found.add(SymbolMatch::Some, rows);
            }
            if !tests && words.len() > 1 && found.hits.len() < ENOUGH {
                let some = format!(
                    "{{name parent path doc}} : ({})",
                    Self::terms(&words, " OR ", false)
                );
                let rows = store
                    .symbols_matching(project, &some, &prefix, false, room)
                    .await?;
                found.add(SymbolMatch::Some, rows);
            }
        }
        Ok(found.answer(index, limit))
    }

    /// Everything the index holds at or under a path, files first within each, in
    /// path order; with `shared`, only the files and what other files may use of
    /// them, tests left out.
    pub async fn symbols_under(
        &self,
        project: &ProjectId,
        path: &str,
        shared: bool,
        limit: u32,
    ) -> Result<(IndexState, Vec<CodeSymbol>), CodebaseError> {
        let prefix = Codebase::path_key(&Codebase::inside(path)?);
        let index = self.index_state(project).await?;
        let rows = self
            .inner
            .store
            .symbols_under(project, &prefix, shared, i64::from(limit))
            .await?;
        Ok((index, rows))
    }

    /// Whether files of this path's language give symbols, or only their own row.
    pub fn reads_symbols(path: &str) -> bool {
        Language::of(path).is_some_and(Language::has_symbols)
    }

    /// Whether a path names a test, by the folders and names projects use.
    pub fn is_test(path: &str) -> bool {
        Language::test_path(path)
    }

    /// The words as an FTS5 expression: each by its stem, a word of four letters
    /// or more also as the start of a longer one (`auth` finds `authenticate`).
    /// With `neighbours`, a word also stands for the others that mean the same.
    fn terms(words: &[String], joined: &str, neighbours: bool) -> String {
        let terms: Vec<String> = words
            .iter()
            .map(|word| {
                let mut said = vec![word.as_str()];
                if neighbours {
                    said.extend(Words::same_as(word).iter().filter(|w| *w != word));
                }
                let said: Vec<String> = said
                    .into_iter()
                    .map(|w| match w.chars().count() {
                        ..4 => format!("\"{w}\""),
                        _ => format!("\"{w}\" OR \"{w}\" *"),
                    })
                    .collect();
                format!("({})", said.join(" OR "))
            })
            .collect();
        terms.join(joined)
    }

    /// How complete the index is for a question, which is a use of the project.
    /// Only the worker's first scan is waited for: a later one finds the stored
    /// rows already true but for the last moments.
    pub(super) async fn index_state(
        &self,
        project: &ProjectId,
    ) -> Result<IndexState, CodebaseError> {
        let directory = self.inner.projects.get(project).await?.directory;
        self.touch(project).await;
        let Some(directory) = directory else {
            return Ok(IndexState::NoDirectory);
        };
        if !Codebase::folder_exists(Path::new(&directory)).await {
            return Ok(IndexState::DirectoryMissing);
        }
        let until = tokio::time::Instant::now() + FIRST_SCAN_WAIT;
        loop {
            let state = match self.inner.active.lock().await.worker(project) {
                Some(worker) => worker.first_scan(),
                None => IndexState::Inactive,
            };
            if !matches!(state, IndexState::Indexing { .. }) || tokio::time::Instant::now() >= until
            {
                return Ok(state);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

/// The hits of one question, each symbol once at its best match.
#[derive(Default)]
struct Found {
    hits: Vec<(SymbolMatch, CodeSymbol)>,
    seen: HashSet<(String, u32, String)>,
}

impl Found {
    fn add(&mut self, how: SymbolMatch, rows: Vec<CodeSymbol>) {
        for row in rows {
            if self
                .seen
                .insert((row.path.clone(), row.line, row.name.clone()))
            {
                self.hits.push((how, row));
            }
        }
    }

    fn answer(mut self, index: IndexState, limit: usize) -> SymbolHits {
        let more = self.hits.len() > limit;
        self.hits.truncate(limit);
        SymbolHits {
            index,
            hits: self.hits,
            more,
        }
    }
}
