//! One job: agents' project changes as stored — a noted change's entry or
//! event, and the entry of those nobody explained, which says whether the agent
//! has been asked about them. Each says how much could go wrong with it.

use core_db::{Actor, JournalEntry, Storage};
use core_grants::{Grant, Grants};
use core_operations::Operations;
use core_plans::PlansError;
use core_threads::{
    NewThreadEntry, ThreadEntry, ThreadEntryId, ThreadEntryKind, ThreadId, ThreadKind, Threads,
    TurnContext,
};

use super::own::OwnCard;
use crate::TurnsError;
use crate::model::OperationId;
use crate::weight::{Weighed, Weight};

/// The most files one entry names.
pub(super) const NAMED: usize = 100;
/// How many of a thread's latest changes are looked through for owed ones.
pub(super) const LATEST: u32 = 50;

/// Who wrote a change, as far as Shadows can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Writer {
    /// The thread's agent: its own tool calls name the file.
    Agent,
    /// Nobody knows: a command of the agent's, the person or another agent.
    Unknown,
}

/// A change's card: what the conversation draws.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Card {
    pub(super) paths: Vec<String>,
    /// How many more files there are than `paths` names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) more: Option<usize>,
    pub(super) reason: Option<String>,
    pub(super) noted: bool,
    /// Of a note: whether one of its files is known to have changed. An agent notes before
    /// it writes, and may then write nothing. None where nothing can tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) written: Option<bool>,
    /// Of a note written by a permission of the person: it had ended when the turn did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) permission_over: bool,
    /// Set on a change nobody explained; an earlier version's has neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) by: Option<Writer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) asked: Option<bool>,
    /// Set where the change is in the conversation's own work and not in the project's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) own: Option<OwnCard>,
    /// None on an earlier version's card.
    #[serde(flatten)]
    pub(super) weight: Option<Weight>,
}

impl Card {
    pub(super) fn of(entry: &ThreadEntry) -> Option<Self> {
        serde_json::from_value(entry.card.clone()?).ok()
    }

    /// The files in words, at most `most` by name.
    pub(super) fn files(&self, most: usize) -> String {
        Unexplained::named(&self.paths, self.more.unwrap_or_default(), most)
    }
}

/// Files that changed during a turn with no reason given, by one writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unexplained {
    pub(crate) by: Writer,
    paths: Vec<String>,
    more: usize,
    weight: Option<Weight>,
}

impl Unexplained {
    /// `None` when there are none; `unread` counts files known of and not named.
    pub(crate) fn new(
        by: Writer,
        mut paths: Vec<String>,
        unread: usize,
        weighed: &Weighed,
    ) -> Option<Self> {
        if paths.is_empty() {
            return None;
        }
        let mut weight = weighed.of(&paths);
        weight.by_name += unread;
        let more = unread + paths.len().saturating_sub(NAMED);
        paths.truncate(NAMED);
        let weight = Some(weight);
        Some(Self {
            by,
            paths,
            more,
            weight,
        })
    }

    /// The files in words, at most `most` by name.
    pub(crate) fn files(&self, most: usize) -> String {
        Self::named(&self.paths, self.more, most)
    }

    /// `paths` in words, at most `most` by name, with `more` that nobody names.
    pub(crate) fn named(paths: &[String], more: usize, most: usize) -> String {
        let named = paths.len().min(most);
        let more = more + paths.len() - named;
        let files = paths[..named].join(", ");
        match more {
            0 => files,
            more => format!("{files} and {more} more"),
        }
    }

    fn card(&self, asked: bool) -> Card {
        Card {
            paths: self.paths.clone(),
            more: Some(self.more).filter(|more| *more > 0),
            by: Some(self.by),
            asked: Some(asked),
            weight: self.weight.clone(),
            ..Card::default()
        }
    }
}

impl From<Card> for Unexplained {
    fn from(card: Card) -> Self {
        Self {
            by: card.by.unwrap_or(Writer::Unknown),
            more: card.more.unwrap_or_default(),
            paths: card.paths,
            weight: card.weight,
        }
    }
}

/// A change the thread's agent has still to be asked about.
pub(crate) struct Owed {
    entry: ThreadEntryId,
    pub(crate) what: Unexplained,
}

pub(super) fn planner() -> Actor {
    Actor {
        kind: "Agent".into(),
        id: "Planner".into(),
    }
}

pub(super) fn shadows() -> Actor {
    Actor {
        kind: "Shadows".into(),
        id: "shadows".into(),
    }
}

impl super::TurnsStore {
    /// What `thread` is and runs on.
    pub(crate) async fn context(&self, thread: &ThreadId) -> Result<TurnContext, TurnsError> {
        let mut conn = self.storage.reader().begin().await?;
        Ok(Threads::turn_context_in(&mut conn, thread).await?)
    }

    /// Records the Planner's note in its thread, on its running turn, with how much could go
    /// wrong as far as is known now, and the conversation's own work when it is to be written
    /// there; an executor's thread notes nothing.
    pub async fn note_change(
        &self,
        thread: &ThreadId,
        paths: &[String],
        reason: &str,
        weight: &Weight,
        own: Option<OwnCard>,
    ) -> Result<(), TurnsError> {
        let (thread, paths, reason) = (thread.clone(), paths.to_vec(), reason.to_owned());
        let weight = Some(weight.clone());
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let context = Threads::turn_context_in(conn, &thread).await?;
                    if context.kind == ThreadKind::Executor {
                        return Err(TurnsError::InvalidCommand(
                            "only the Planner notes its changes".into(),
                        ));
                    }
                    let operation = Operations::pending_or_running_in(conn, &thread).await?;
                    // A note may explain what an earlier turn left with no reason.
                    let kind = ThreadEntryKind::ProjectChange;
                    let before = Threads::latest_in(conn, &thread, kind, LATEST).await?;
                    let owed = before
                        .iter()
                        .filter_map(Card::of)
                        .filter(|card| !card.noted && card.own.is_none());
                    let changed: Vec<String> = owed.flat_map(|card| card.paths).collect();
                    let known = own.is_none() && paths.iter().any(|path| changed.contains(path));
                    let card = serde_json::to_value(Card {
                        paths,
                        reason: Some(reason.clone()),
                        noted: true,
                        written: Some(known).filter(|_| !context.apart),
                        own,
                        weight,
                        ..Card::default()
                    })?;
                    Threads::append_entry_in(
                        conn,
                        &thread,
                        NewThreadEntry {
                            kind: ThreadEntryKind::ProjectChange,
                            author: planner(),
                            body: &reason,
                            refs: &[],
                            card: Some(&card),
                            operation_id: operation.as_ref().map(|op| op.as_str()),
                        },
                        &ts,
                    )
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// Records an external agent's note as `ProjectChangeNoted` on its grant's
    /// project, with the grant as actor, once the grant is still live in this write.
    pub async fn note_external_change(
        &self,
        grant: &Grant,
        paths: &[String],
        reason: &str,
    ) -> Result<(), TurnsError> {
        let actor = Actor {
            kind: "Grant".into(),
            id: grant.id.to_string(),
        };
        let event = JournalEntry::new("ProjectChangeNoted", actor)
            .with_project(grant.project_id.as_str())
            .with_payload(serde_json::json!({
                "project_id": grant.project_id,
                "paths": paths,
                "reason": reason,
            }));
        let grant = grant.clone();
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    Grants::check_live_in(conn, &grant)
                        .await
                        .map_err(PlansError::from)?;
                    JournalEntry::append_event(conn, event, &ts).await?;
                    Ok::<_, TurnsError>(())
                })
            })
            .await
    }

    /// What `operation` changed, once it is over: each group nobody explained as one entry,
    /// which the thread's next turn asks about, the final weight of each change it noted, and
    /// one question to the person about its guarded files. A Designer has no tool to answer
    /// with, so its own are for the person to read only. Nothing in a removed thread.
    pub(crate) async fn record_changes(
        &self,
        thread: &ThreadId,
        operation: &OperationId,
        found: Vec<Unexplained>,
        weighed: Weighed,
    ) -> Result<(), TurnsError> {
        let (thread, operation) = (thread.clone(), operation.clone());
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if !Threads::is_live_in(conn, &thread).await? {
                        return Ok(());
                    }
                    let kind = ThreadEntryKind::ProjectChange;
                    for entry in Threads::latest_in(conn, &thread, kind, LATEST).await? {
                        let note = |card: &Card| card.noted && card.own.is_none();
                        let Some(mut card) = Card::of(&entry).filter(note) else {
                            continue;
                        };
                        if entry.operation_id.as_deref() == Some(operation.as_str()) {
                            card.weight = Some(weighed.of(&card.paths));
                            if weighed.changed(&card.paths) {
                                card.written = Some(true);
                            }
                            let card = serde_json::to_value(card)?;
                            Threads::set_card_in(conn, &thread, &entry.id, &card).await?;
                        }
                    }
                    let asked = Threads::is_designer_in(conn, &thread).await?;
                    for what in found {
                        let files = what.files(what.paths.len());
                        let body = match what.by {
                            Writer::Agent => format!("Changed with no reason given: {files}"),
                            Writer::Unknown => {
                                format!("Changed during this turn, by nobody known: {files}")
                            }
                        };
                        let card = serde_json::to_value(what.card(asked))?;
                        Threads::append_entry_in(
                            conn,
                            &thread,
                            NewThreadEntry {
                                kind: ThreadEntryKind::ProjectChange,
                                author: shadows(),
                                body: &body,
                                refs: &[],
                                card: Some(&card),
                                operation_id: Some(operation.as_str()),
                            },
                            &ts,
                        )
                        .await?;
                    }
                    if let Some(change) = weighed.guarded() {
                        Self::ask_to_keep_in(conn, &thread, &operation, change, &ts).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    /// The notes of `operation` that were written say that the person's permission for them had
    /// ended when the turn did.
    pub(crate) async fn permission_over(
        &self,
        thread: &ThreadId,
        operation: &OperationId,
    ) -> Result<(), TurnsError> {
        let (thread, operation) = (thread.clone(), operation.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let kind = ThreadEntryKind::ProjectChange;
                    for entry in Threads::latest_in(conn, &thread, kind, LATEST).await? {
                        let written = |card: &Card| card.written == Some(true);
                        let this = entry.operation_id.as_deref() == Some(operation.as_str());
                        if let Some(mut card) = Card::of(&entry).filter(written)
                            && this
                        {
                            card.permission_over = true;
                            let card = serde_json::to_value(card)?;
                            Threads::set_card_in(conn, &thread, &entry.id, &card).await?;
                        }
                    }
                    Ok(())
                })
            })
            .await
    }

    /// The changes `thread`'s agent has still to be asked about, oldest first.
    pub(crate) async fn owed(&self, thread: &ThreadId) -> Result<Vec<Owed>, TurnsError> {
        let mut conn = self.storage.reader().begin().await?;
        let kind = ThreadEntryKind::ProjectChange;
        let entries = Threads::latest_in(&mut conn, thread, kind, LATEST).await?;
        let owed: Vec<(ThreadEntry, Card)> = entries
            .into_iter()
            .rev()
            .filter_map(|entry| Card::of(&entry).map(|card| (entry, card)))
            .filter(|(_, card)| card.asked == Some(false))
            .collect();
        if owed.is_empty() {
            return Ok(Vec::new());
        }
        // A fork holds copies of its source's entries; the source's agent is asked.
        let own = Operations::started_for_thread_in(&mut conn, thread).await?;
        Ok(owed
            .into_iter()
            .filter(|(entry, _)| {
                let turn = entry.operation_id.as_ref();
                turn.is_some_and(|turn| own.contains(turn))
            })
            .map(|(entry, card)| Owed {
                entry: entry.id,
                what: card.into(),
            })
            .collect())
    }

    /// `owed` was told to the agent: no later turn tells it again.
    pub(crate) async fn mark_asked(
        &self,
        thread: &ThreadId,
        owed: &[Owed],
    ) -> Result<(), TurnsError> {
        let thread = thread.clone();
        let cards: Vec<(ThreadEntryId, serde_json::Value)> = owed
            .iter()
            .map(|owed| {
                let card = serde_json::to_value(owed.what.card(true))?;
                Ok((owed.entry.clone(), card))
            })
            .collect::<Result<_, serde_json::Error>>()?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for (entry, card) in cards {
                        Threads::set_card_in(conn, &thread, &entry, &card).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    /// Takes the questions an earlier version left waiting out of every queue,
    /// and leaves each to its thread's next turn. Nothing says who wrote those
    /// files. Answers how many.
    pub(crate) async fn end_old_questions(&self) -> Result<usize, TurnsError> {
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let mut ended = 0;
                    for (thread, id, notice) in Self::queued_notices_in(conn).await? {
                        if notice.card["kind"] != "project_change" {
                            continue;
                        }
                        Self::take_queued_in(conn, &thread, &id).await?;
                        let payload = serde_json::json!({ "queued_id": id.as_str() });
                        let kind = "QueuedMessageRemoved";
                        Self::event(conn, kind, &thread, Actor::system(), payload, &ts).await?;
                        ended += 1;
                        let kind = ThreadEntryKind::ProjectChange;
                        let entries = Threads::latest_in(conn, &thread, kind, LATEST).await?;
                        let about = entries.iter().find_map(|entry| {
                            let card = Card::of(entry)?;
                            let same = notice.card["paths"] == serde_json::json!(card.paths);
                            (same && !card.noted && card.by.is_none()).then_some((entry, card))
                        });
                        let designer = Threads::is_designer_in(conn, &thread).await?;
                        if let Some((entry, card)) = about {
                            let what = Unexplained::from(card);
                            let card = serde_json::to_value(what.card(designer))?;
                            Threads::set_card_in(conn, &thread, &entry.id, &card).await?;
                        }
                    }
                    Ok(ended)
                })
            })
            .await
    }
}
