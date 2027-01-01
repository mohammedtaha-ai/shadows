//! One job: everything of the one function or type a question names, so one answer is enough: its
//! code, what it does, who uses it and the tasks that made it so.

use codebase::Worktree;
use core_design::ProjectLayout;
use core_plans::WorkflowId;
use core_projects::ProjectId;

use crate::CodeHit;
use crate::code_where::{Budget, Used};
use crate::{
    CodeRecord, CodeRecordError, OneSymbol, SymbolTask, UsesLive, WhereAnswer, WhereEntry,
};

/// The most lines and characters of its code.
const LINES_MAX: usize = 150;
const CHARS_MAX: usize = 8_000;

impl CodeRecord {
    /// The symbol `answer`'s topic names, when the code has exactly one of that name.
    pub(crate) async fn one_symbol(
        &self,
        project: &ProjectId,
        layout: &ProjectLayout,
        worktree: Option<&Worktree>,
        answer: &WhereAnswer,
        budget: &mut Budget,
    ) -> Result<Option<OneSymbol>, CodeRecordError> {
        let Some((path, hit)) = only_named(answer) else {
            return Ok(None);
        };
        let folder = worktree.map(|worktree| worktree.folder.as_path());
        let Some(text) = self.code.file_text(project, folder, path).await else {
            return Ok(None);
        };
        let first = (hit.line as usize).saturating_sub(1);
        let lines: Vec<&str> = (text.lines().skip(first))
            .take((hit.end_line as usize).saturating_sub(first))
            .collect();
        let bare = hit.name.rsplit('.').next().unwrap_or(&hit.name);
        // Where a language server is asked: the name itself, after any decorator.
        let at = (lines.iter().zip(hit.line..)).find_map(|(line, number)| {
            let before = &line[..line.find(bare)?];
            let character = u32::try_from(before.encode_utf16().count()).ok()?;
            Some((number, character + 1))
        });
        let (code, code_cut) = Self::shown(&lines);

        let now = self.code.file_definitions(project, folder, path).await;
        let found = Self::defined(&now, &hit.name);
        let detail = (self.store.files_detail(project, std::slice::from_ref(path))).await?;
        let names = [hit.name.as_str(), bare];
        let text = names
            .iter()
            .find_map(|name| Self::text_for(&detail, path, name, found));
        let (does, written_for) = match text {
            Some((row, written_for)) => (Self::behavior(row)?, written_for),
            None => (hit.doc.clone().into_iter().collect(), None),
        };
        let mut history: Vec<SymbolTask> = Vec::new();
        for row in (detail.symbols.iter()).filter(|row| names.contains(&row.name.as_str())) {
            let behavior = Self::behavior(row)?;
            let workflow_id = WorkflowId::from_recorded(row.workflow_id.clone());
            // A done task is carried to each later version of its plan, with the same words.
            if history
                .last()
                .is_some_and(|last| last.behavior == behavior && last.task == task(row))
            {
                continue;
            }
            let commit = (detail.files.iter())
                .find(|f| (&f.workflow_id, f.task) == (&row.workflow_id, row.task))
                .and_then(|file| file.commit.clone());
            history.push(SymbolTask {
                workflow_id,
                version: row.version,
                task: task(row),
                commit,
                behavior,
            });
        }

        let asked_already = (answer.entries.iter())
            .filter_map(|entry| match entry {
                WhereEntry::File(file) if file.path == *path => Some(&file.symbols),
                _ => None,
            })
            .flatten()
            .find(|symbol| names.contains(&symbol.name.as_str()))
            .filter(|s| matches!(s.uses_live, UsesLive::Answered | UsesLive::Truncated { .. }));
        let used = match (asked_already, at) {
            (Some(symbol), _) => Used {
                live: symbol.uses_live.clone(),
                uses: symbol.uses.clone(),
                more: symbol.uses_more,
                total: symbol.uses_total,
            },
            (None, Some((line, character))) => {
                let at = (path.as_str(), line, character);
                self.uses_of(project, layout, worktree, at, budget).await
            }
            (None, None) => Used {
                live: UsesLive::NotAsked,
                uses: Vec::new(),
                more: 0,
                total: None,
            },
        };
        Ok(Some(OneSymbol {
            name: hit.name.clone(),
            path: path.clone(),
            line: hit.line,
            end_line: hit.end_line,
            code,
            code_cut,
            does,
            written_for,
            uses_live: used.live,
            uses: used.uses,
            uses_more: used.more,
            uses_total: used.total,
            history,
        }))
    }

    /// As many whole lines as fit, and whether some were left.
    fn shown(lines: &[&str]) -> (String, bool) {
        let mut code = String::new();
        for (at, line) in lines.iter().enumerate() {
            if at == LINES_MAX || code.len() + line.len() > CHARS_MAX {
                return (code, true);
            }
            code.push_str(line);
            code.push('\n');
        }
        (code, false)
    }
}

/// The one symbol the topic names, and its file's path.
fn only_named(answer: &WhereAnswer) -> Option<(&String, &CodeHit)> {
    let asked = answer.topic.trim_end_matches("()").replace("::", ".");
    let mut named = (answer.code.iter())
        .flat_map(|file| file.symbols.iter().map(move |hit| (&file.path, hit)))
        .filter(|(_, hit)| {
            let inside = hit.name.strip_suffix(&asked);
            inside.is_some_and(|inside| inside.is_empty() || inside.ends_with('.'))
        });
    named.next().filter(|_| named.next().is_none())
}

fn task(row: &crate::store::SymbolRow) -> u32 {
    u32::try_from(row.task).unwrap_or_default()
}
