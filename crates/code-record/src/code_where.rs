//! One job: answering where a topic is. The symbol index says what the files
//! hold now; the record adds what done tasks promised of them, from CodeRecord's
//! tables and Design's elements; then the language servers confirm the record,
//! within 30 asks and 3 s: the index's answer is whole without them.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use codebase::{Asker, Definition, LspAnswer, LspOperation, LspQuestion, Worktree};
use serde_json::Value;
use tokio::time::Instant;

use core_design::{DesignElement, OwnedVia, ProjectLayout};
use core_plans::{ElementAction, WorkflowId};
use core_projects::ProjectId;

use crate::ranking::{Matches, Ranked, Ranking};
use crate::store::{Detail, SymbolRow};
use crate::{
    CodeRecord, CodeRecordError, Confirmation, ElementEntry, FileEntry, FileTask, Live, Owner,
    SymbolEntry, SymbolState, UseLine, UsesLive, WhereAnswer, WhereEntry,
};

/// The longest topic a question takes, in characters.
const TOPIC_MAX: usize = 200;

impl CodeRecord {
    /// Where `topic` is in `project`: the record's entries and elements, ranked,
    /// then what the code holds of them now.
    pub async fn code_where(
        &self,
        project: &ProjectId,
        topic: &str,
    ) -> Result<WhereAnswer, CodeRecordError> {
        self.code_where_in(project, topic, None).await
    }

    /// `code_where` with the code as `worktree` holds it.
    pub async fn code_where_in(
        &self,
        project: &ProjectId,
        topic: &str,
        worktree: Option<&Worktree>,
    ) -> Result<WhereAnswer, CodeRecordError> {
        let topic = topic.trim();
        if topic.is_empty() || topic.chars().count() > TOPIC_MAX {
            return Err(CodeRecordError::InvalidTopic(
                "a topic needs 1 to 200 characters".into(),
            ));
        }
        let layout = self.design.layout(project).await?;
        let elements = self.design.elements(project).await?;
        let path = topic.trim_end_matches('/');
        let folders: Vec<String> = Ranking::parts(topic, &layout)
            .into_iter()
            .map(|part| part.folder.clone())
            .collect();
        let pinned = self
            .store
            .element_pins(project)
            .await?
            .into_iter()
            .map(|(id, pins)| {
                let files = pins
                    .into_iter()
                    .filter(|pin| pin.action != ElementAction::Delete)
                    .map(|pin| pin.file)
                    .collect();
                (id, files)
            })
            .collect();
        let matches = Matches {
            symbol_paths: self.store.symbols_named(project, topic).await?,
            path_paths: self.store.files_by_path(project, path).await?,
            part_paths: self.store.files_under(project, &folders).await?,
            word_paths: self
                .store
                .rows_with_words(project, &Ranking::words(topic))
                .await?,
            pinned,
        };
        let (ranked, entries_more) = Ranking::entries(topic, &layout, &elements, &matches);
        let paths: Vec<String> = ranked
            .iter()
            .filter_map(|entry| match entry {
                Ranked::File { path, .. } => Some(path.clone()),
                Ranked::Element { .. } => None,
            })
            .collect();
        let detail = self.store.files_detail(project, &paths).await?;
        let matched: Vec<DesignElement> = ranked
            .iter()
            .filter_map(|entry| match entry {
                Ranked::Element { index, .. } => Some(elements[*index].clone()),
                Ranked::File { .. } => None,
            })
            .collect();
        let mut states = self
            .element_states(project, &matched, &[])
            .await?
            .into_iter();
        let mut matched = matched.into_iter();
        let folder = worktree.map(|worktree| worktree.folder.as_path());
        let mut entries = Vec::with_capacity(ranked.len());
        for entry in ranked {
            entries.push(match entry {
                Ranked::File { rank, path } => {
                    let now = self.code.file_definitions(project, folder, &path).await;
                    WhereEntry::File(file_entry(rank, path, &detail, &now, &layout)?)
                }
                Ranked::Element { rank, .. } => WhereEntry::Element(Box::new(ElementEntry {
                    rank,
                    element: matched.next().expect("one matched element per entry"),
                    state: states.next().expect("one state per matched element"),
                })),
            });
        }
        let (index, code, code_more) = self.code_hits(project, &layout, topic, worktree).await?;
        let mut answer = WhereAnswer {
            topic: topic.to_string(),
            code,
            code_more,
            index_note: crate::code_index::index_note(&index),
            index,
            one: None,
            entries,
            entries_more,
            asked: 0,
            budget: None,
        };
        let mut budget = Budget {
            asked: 0,
            deadline: Instant::now() + LIVE_FOR,
            ran_out: false,
        };
        // First, while there is time: it is what was asked.
        answer.one = self
            .one_symbol(project, &layout, worktree, &answer, &mut budget)
            .await?
            .map(Box::new);
        self.confirm(project, &layout, worktree, &mut answer, &mut budget)
            .await?;
        answer.asked = budget.asked;
        if budget.ran_out {
            answer.budget = Some(BUDGET.into());
        }
        Ok(answer)
    }
}

/// A recorded file with its tasks, the last recorded first, and each of its symbols by name: the
/// text written for the code it has `now`, else the last recorded.
fn file_entry(
    rank: crate::Rank,
    path: String,
    detail: &Detail,
    now: &[Definition],
    layout: &ProjectLayout,
) -> Result<FileEntry, CodeRecordError> {
    let tasks = detail
        .files
        .iter()
        .filter(|row| row.path == path)
        .map(FileTask::from)
        .collect();
    let mut seen = BTreeSet::new();
    let mut symbols = Vec::new();
    for row in detail.symbols.iter().filter(|row| row.path == path) {
        if !seen.insert(row.name.as_str()) {
            continue;
        }
        let found = CodeRecord::defined(now, &row.name);
        if let Some((row, written_for)) = CodeRecord::text_for(detail, &path, &row.name, found) {
            symbols.push(SymbolEntry {
                written_for,
                ..symbol_entry(row)?
            });
        }
    }
    symbols.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(FileEntry {
        rank,
        owner: CodeRecord::path_owner(layout, &path),
        path,
        tasks,
        symbols,
        live: Live::NotAsked,
        confirmed: None,
    })
}

impl From<&crate::store::FileRow> for FileTask {
    fn from(row: &crate::store::FileRow) -> Self {
        FileTask {
            workflow_id: WorkflowId::from_recorded(row.workflow_id.clone()),
            version: row.version,
            task: u32::try_from(row.task).unwrap_or_default(),
            action: row.action.clone(),
            purpose: row.purpose.clone(),
            commit: row.commit.clone(),
        }
    }
}

fn symbol_entry(row: &SymbolRow) -> Result<SymbolEntry, CodeRecordError> {
    let contract: serde_json::Value = serde_json::from_str(&row.contract_json)?;
    let behavior = CodeRecord::behavior(row)?;
    // The contract was valid when its task was marked done; absent keys are
    // the serde defaults the contract itself takes.
    let inputs = match contract.get("inputs") {
        Some(inputs) if !inputs.is_null() => serde_json::from_value(inputs.clone())?,
        _ => Vec::new(),
    };
    let returns = match contract.get("returns") {
        Some(returns) if !returns.is_null() => Some(serde_json::from_value(returns.clone())?),
        _ => None,
    };
    let at_done: SymbolState =
        serde_json::from_value(serde_json::Value::String(row.state.clone()))?;
    Ok(SymbolEntry {
        symbol_id: row.symbol_id.clone(),
        name: row.name.clone(),
        kind: row.kind.clone(),
        workflow_id: WorkflowId::from_recorded(row.workflow_id.clone()),
        version: row.version,
        task: u32::try_from(row.task).unwrap_or_default(),
        behavior,
        written_for: None,
        inputs,
        returns,
        at_done,
        live: Live::NotAsked,
        line: None,
        uses_live: UsesLive::NotAsked,
        uses: Vec::new(),
        uses_more: 0,
        uses_total: None,
    })
}

impl CodeRecord {
    /// The part whose folder holds `path`, and the first layer whose place does.
    pub(crate) fn path_owner(layout: &ProjectLayout, path: &str) -> Option<Owner> {
        let owners = layout.owners(path);
        let part = owners
            .iter()
            .find(|o| o.via == OwnedVia::Folder)?
            .part
            .clone();
        let layer = owners.iter().find_map(|o| match &o.via {
            OwnedVia::Layer(id) => Some(id.clone()),
            OwnedVia::Folder => None,
        });
        let part_title = layout
            .parts
            .iter()
            .find(|p| p.id == part)
            .map(|p| p.title.clone())
            .unwrap_or_default();
        Some(Owner {
            part_id: part,
            part_title,
            layer,
        })
    }
}

/// The most language-server asks one question spends.
const MAX_ASKS: u32 = 30;
/// The longest the live half of one question takes.
const LIVE_FOR: Duration = Duration::from_secs(3);
/// The most uses listed per symbol.
const USES_MAX: usize = 10;

impl CodeRecord {
    /// The most language-server asks one `code_where` question spends, for a
    /// caller that describes the budget.
    pub const WHERE_MAX_ASKS: u32 = MAX_ASKS;
    /// The seconds the live half of one `code_where` question takes at most.
    pub const WHERE_LIVE_SECS: u64 = LIVE_FOR.as_secs();
}

const BUDGET: &str = "the question's budget ran out (30 asks, 3 s)";
const CUT: &str = "the server's answer was cut at 100 items or 32 KiB; there may be more";
const LATE: &str = "the question's 3 s ran out during the lookup";

/// Who uses one symbol, as `SymbolEntry` and `OneSymbol` give it.
pub(crate) struct Used {
    pub(crate) live: UsesLive,
    pub(crate) uses: Vec<UseLine>,
    pub(crate) more: u32,
    pub(crate) total: Option<u32>,
}

/// What one live ask came back with.
enum Asked {
    Answered {
        result: Value,
        truncated: bool,
    },
    NoServer(String),
    Failed(String),
    /// The deadline passed during the ask.
    Late,
}

/// The asks and time one question has left.
pub(crate) struct Budget {
    asked: u32,
    deadline: Instant,
    /// Something was not asked because the budget was spent.
    ran_out: bool,
}

impl Budget {
    pub(crate) fn left(&self) -> bool {
        self.asked < MAX_ASKS && Instant::now() < self.deadline
    }
}

impl CodeRecord {
    /// The code's half: each recorded file and symbol confirmed now, within the budget.
    async fn confirm(
        &self,
        project: &ProjectId,
        layout: &ProjectLayout,
        worktree: Option<&Worktree>,
        answer: &mut WhereAnswer,
        budget: &mut Budget,
    ) -> Result<(), CodeRecordError> {
        let paths: Vec<String> = answer
            .entries
            .iter()
            .filter_map(|entry| match entry {
                WhereEntry::File(file) => Some(file.path.clone()),
                WhereEntry::Element(_) => None,
            })
            .collect();
        if !paths.is_empty() {
            let missing = match worktree {
                Some(worktree) => self.code.missing_inputs_in(&worktree.folder, &paths).await,
                None => {
                    (self.code)
                        .missing_inputs(Asker::Person(project), &paths)
                        .await
                }
            };
            match missing {
                Ok(absent) => {
                    for file in files_mut(&mut answer.entries) {
                        if absent.contains(&file.path) {
                            file.live = Live::Gap {
                                why: format!("{} is absent now", file.path),
                            };
                            for symbol in &mut file.symbols {
                                symbol.live = Live::Gap {
                                    why: "its file is absent now".into(),
                                };
                            }
                        }
                    }
                }
                Err(error) => {
                    let why = format!("the folder could not be read: {error}");
                    for file in files_mut(&mut answer.entries) {
                        unchecked(file, &why);
                    }
                    return Ok(());
                }
            }
        }
        for file in files_mut(&mut answer.entries) {
            if file.live != Live::NotAsked {
                continue;
            }
            if file.symbols.is_empty() {
                file.live = Live::Confirmed;
                file.confirmed = Some(Confirmation::FileOnly);
                continue;
            }
            self.confirm_file(project, layout, worktree, file, budget)
                .await;
        }
        Ok(())
    }

    /// One file's symbols by `documentSymbol`, then each confirmed symbol's uses.
    async fn confirm_file(
        &self,
        project: &ProjectId,
        layout: &ProjectLayout,
        worktree: Option<&Worktree>,
        file: &mut FileEntry,
        budget: &mut Budget,
    ) {
        if !budget.left() {
            budget.ran_out = true;
            unchecked(file, BUDGET);
            return;
        }
        let question = LspQuestion {
            operation: LspOperation::DocumentSymbol,
            file: Some(file.path.clone()),
            line: None,
            character: None,
            query: None,
            project: None,
        };
        let mut columns = BTreeMap::new();
        match (self.ask_now(project, worktree, question, &file.path, budget)).await {
            Asked::Answered { result, truncated } => {
                let found = CodeRecord::document_symbols(&result);
                for symbol in &mut file.symbols {
                    match found.iter().find(|f| CodeRecord::matches(&symbol.name, f)) {
                        Some(f) => {
                            symbol.live = Live::Confirmed;
                            symbol.line = f.line;
                            columns.insert(symbol.symbol_id.clone(), f.character.unwrap_or(1));
                        }
                        None if truncated => {
                            symbol.live = Live::Unchecked {
                                why: "the server's answer was cut short".into(),
                            }
                        }
                        None => {
                            symbol.live = Live::Gap {
                                why: format!("{} is not in {} now", symbol.name, file.path),
                            }
                        }
                    }
                }
                file.live = Live::Confirmed;
                file.confirmed = Some(Confirmation::FileAndSymbol);
            }
            Asked::NoServer(why) | Asked::Failed(why) => unchecked(file, &why),
            Asked::Late => {
                budget.ran_out = true;
                unchecked(file, BUDGET);
            }
        }
        for symbol in &mut file.symbols {
            let (Live::Confirmed, Some(line)) = (&symbol.live, symbol.line) else {
                continue;
            };
            let character = columns.get(&symbol.symbol_id).copied().unwrap_or(1);
            let at = (file.path.as_str(), line, character);
            let used = self.uses_of(project, layout, worktree, at, budget).await;
            symbol.uses_live = used.live;
            symbol.uses = used.uses;
            symbol.uses_more = used.more;
            symbol.uses_total = used.total;
        }
    }

    /// Who uses what is written at a path, line and character, within the budget.
    pub(crate) async fn uses_of(
        &self,
        project: &ProjectId,
        layout: &ProjectLayout,
        worktree: Option<&Worktree>,
        (path, line, character): (&str, u32, u32),
        budget: &mut Budget,
    ) -> Used {
        let none = |live| Used {
            live,
            uses: Vec::new(),
            more: 0,
            total: None,
        };
        if !budget.left() {
            budget.ran_out = true;
            return none(UsesLive::Skipped { why: BUDGET.into() });
        }
        let question = LspQuestion {
            operation: LspOperation::FindReferences,
            file: Some(path.to_string()),
            line: Some(line),
            character: Some(character),
            query: None,
            project: None,
        };
        let key = format!("{path}#references@{line}");
        let (result, truncated) =
            match (self.ask_now(project, worktree, question, &key, budget)).await {
                Asked::Answered { result, truncated } => (result, truncated),
                Asked::NoServer(why) | Asked::Failed(why) => return none(UsesLive::Failed { why }),
                Asked::Late => {
                    budget.ran_out = true;
                    return none(UsesLive::Failed { why: LATE.into() });
                }
            };
        let mut uses: Vec<(String, u32)> = (result.as_array().into_iter().flatten())
            .filter_map(|item| {
                let path = item.get("path")?.as_str()?.to_string();
                let at = u32::try_from(item.get("line")?.as_u64()?).ok()?;
                Some((path, at))
            })
            .filter(|(used, at)| !(used == path && *at == line))
            .collect();
        uses.sort();
        let total = u32::try_from(uses.len()).unwrap_or(u32::MAX);
        Used {
            live: match truncated {
                true => UsesLive::Truncated { why: CUT.into() },
                false => UsesLive::Answered,
            },
            more: total.saturating_sub(USES_MAX as u32),
            total: (!truncated).then_some(total),
            uses: uses
                .into_iter()
                .take(USES_MAX)
                .map(|(path, line)| UseLine {
                    owner: CodeRecord::path_owner(layout, &path),
                    path,
                    line,
                })
                .collect(),
        }
    }

    /// One language-server ask with no wait for a starting server, counted
    /// against the budget and bounded by its deadline. A test's recorded
    /// answer under `key` stands in for the server.
    async fn ask_now(
        &self,
        project: &ProjectId,
        worktree: Option<&Worktree>,
        question: LspQuestion,
        key: &str,
        budget: &mut Budget,
    ) -> Asked {
        budget.asked += 1;
        #[cfg(feature = "test-support")]
        if let Some(recorded) = self.recorded(key) {
            use crate::RecordedAnswer;
            return match recorded {
                RecordedAnswer::Symbols(result) => Asked::Answered {
                    result,
                    truncated: false,
                },
                RecordedAnswer::References { result, truncated } => {
                    Asked::Answered { result, truncated }
                }
                RecordedAnswer::NoServer => {
                    let path = question.file.as_deref().unwrap_or_default();
                    let extension = path
                        .rsplit('/')
                        .next()
                        .and_then(|name| name.rfind('.').filter(|&i| i > 0).map(|i| &name[i..]))
                        .unwrap_or_default();
                    Asked::NoServer(format!("no language server reads {extension}"))
                }
                RecordedAnswer::Absent => Asked::Failed(crate::model::ABSENT.into()),
                RecordedAnswer::Failed(why) => Asked::Failed(why),
                RecordedAnswer::Starting => {
                    Asked::NoServer("its language server is starting".into())
                }
            };
        }
        #[cfg(not(feature = "test-support"))]
        let _ = key;
        let ask = (self.code).lsp_in(Asker::Person(project), question, worktree);
        match tokio::time::timeout_at(budget.deadline, ask).await {
            Err(_) => Asked::Late,
            Ok(Err(error)) => Asked::Failed(error.to_string()),
            Ok(Ok(LspAnswer::Answered {
                result, truncated, ..
            })) => Asked::Answered { result, truncated },
            Ok(Ok(LspAnswer::NoServer {
                extension, install, ..
            })) => {
                let mut why = format!("no language server reads {extension}");
                if install.is_some() {
                    why.push_str(" (not installed)");
                }
                Asked::NoServer(why)
            }
        }
    }
}

/// Every file entry, in rank order.
fn files_mut(entries: &mut [WhereEntry]) -> impl Iterator<Item = &mut FileEntry> {
    entries.iter_mut().filter_map(|entry| match entry {
        WhereEntry::File(file) => Some(file),
        WhereEntry::Element(_) => None,
    })
}

/// The file and every symbol of it not checked now, for `why`.
fn unchecked(file: &mut FileEntry, why: &str) {
    file.live = Live::Unchecked { why: why.into() };
    for symbol in &mut file.symbols {
        symbol.live = Live::Unchecked { why: why.into() };
    }
}
