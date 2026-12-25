//! One job: the cards of a conversation's own work — what waits there for the person after a
//! turn, and what its agent has been told became of it.

use core_db::Storage;
use core_threads::{NewThreadEntry, ThreadEntryId, ThreadEntryKind, ThreadId, Threads};
use core_workspaces::{WorkspaceId, WorkspaceState};

use super::changes::{Card, LATEST, NAMED, planner, shadows};
use crate::TurnsError;
use crate::model::OperationId;
use crate::weight::Weight;

/// What a change's card says of the conversation's own work.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct OwnCard {
    pub(crate) work: WorkspaceId,
    /// The commit the person decides about. None on a note, and while both versions wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result: Option<String>,
    /// The files that still hold the person's version beside the agent's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unsettled: Vec<String>,
    /// Of a note: the card of a turn's end says what it said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    told: bool,
    /// What the agent was last told became of the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    heard: Option<WorkspaceState>,
    /// Why it is in a copy where the person had let the agent write in their files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    apart: Option<Apart>,
}

/// Why a change was made in a copy although the person had chosen their own files, or a setting
/// that cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Apart {
    PermissionEnded,
    /// The permission holds, and for other files.
    OtherFiles,
    UnreadableSetting,
}

impl OwnCard {
    /// Of a note: the agent is about to write in `work`, and why there.
    pub(crate) fn noted(work: WorkspaceId, apart: Option<Apart>) -> Self {
        Self {
            work,
            result: None,
            unsettled: Vec::new(),
            told: false,
            heard: None,
            apart,
        }
    }

    /// It says what a turn left, and is no note.
    fn left(&self) -> bool {
        self.result.is_some() || !self.unsettled.is_empty()
    }
}

/// What a turn left in the conversation's own work.
pub(crate) struct Left {
    pub(crate) work: WorkspaceId,
    pub(crate) paths: Vec<String>,
    pub(crate) weight: Weight,
    /// None while files hold both versions.
    pub(crate) result: Option<String>,
    pub(crate) unsettled: Vec<String>,
}

/// The newest card of what a turn left.
pub(crate) struct LastLeft {
    entry: ThreadEntryId,
    card: Card,
    own: OwnCard,
}

impl LastLeft {
    pub(crate) fn work(&self) -> &WorkspaceId {
        &self.own.work
    }

    /// The files in words, at most `most` by name.
    pub(crate) fn files(&self, most: usize) -> String {
        self.card.files(most)
    }

    /// Whether the agent has been told that the work is `state`.
    pub(crate) fn heard(&self, state: WorkspaceState) -> bool {
        self.own.heard == Some(state)
    }
}

impl super::TurnsStore {
    /// Records what `operation` left in the conversation's own work, with the reasons its notes
    /// gave. Nothing when the newest card of that work says the same, or the thread is removed.
    pub(crate) async fn record_left(
        &self,
        thread: &ThreadId,
        operation: &OperationId,
        left: Left,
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
                    let mut reasons: Vec<String> = Vec::new();
                    let mut notes = Vec::new();
                    let mut newest = true;
                    let mut apart = None;
                    for entry in Threads::latest_in(conn, &thread, kind, LATEST).await? {
                        let Some(card) = Card::of(&entry) else {
                            continue;
                        };
                        let Some(own) = card.own.clone().filter(|own| own.work == left.work) else {
                            continue;
                        };
                        if own.left() {
                            if newest
                                && own.result == left.result
                                && own.unsettled == left.unsettled
                            {
                                return Ok(());
                            }
                            newest = false;
                        } else if !own.told {
                            notes.push((entry.id, card, own));
                        }
                    }
                    for (entry, mut card, mut own) in notes.into_iter().rev() {
                        let reason = card.reason.clone();
                        reasons.extend(reason.filter(|reason| !reasons.contains(reason)));
                        apart = own.apart.or(apart);
                        own.told = true;
                        card.own = Some(own);
                        let card = serde_json::to_value(card)?;
                        Threads::set_card_in(conn, &thread, &entry, &card).await?;
                    }
                    let reason = (!reasons.is_empty()).then(|| reasons.join("\n"));
                    let mut paths = left.paths;
                    let more = paths.len().saturating_sub(NAMED);
                    paths.truncate(NAMED);
                    let card = Card {
                        paths,
                        more: Some(more).filter(|more| *more > 0),
                        reason: reason.clone(),
                        noted: reason.is_some(),
                        own: Some(OwnCard {
                            result: left.result,
                            unsettled: left.unsettled,
                            ..OwnCard::noted(left.work, apart)
                        }),
                        weight: Some(left.weight),
                        ..Card::default()
                    };
                    let author = match reason.is_some() {
                        true => planner(),
                        false => shadows(),
                    };
                    let body = reason.unwrap_or_else(|| {
                        let files = card.files(card.paths.len());
                        format!("Changed in a copy, with no reason given: {files}")
                    });
                    let card = serde_json::to_value(card)?;
                    Threads::append_entry_in(
                        conn,
                        &thread,
                        NewThreadEntry {
                            kind,
                            author,
                            body: &body,
                            refs: &[],
                            card: Some(&card),
                            operation_id: Some(operation.as_str()),
                        },
                        &ts,
                    )
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The newest card of what a turn of `thread` left in a work of its own. A fork holds
    /// copies of its source's cards, so the caller compares the work.
    pub(crate) async fn last_left(
        &self,
        thread: &ThreadId,
    ) -> Result<Option<LastLeft>, TurnsError> {
        let mut conn = self.storage.reader().acquire().await?;
        let kind = ThreadEntryKind::ProjectChange;
        let entries = Threads::latest_in(&mut conn, thread, kind, LATEST).await?;
        Ok(entries.into_iter().find_map(|entry| {
            let card = Card::of(&entry)?;
            let own = card.own.clone().filter(OwnCard::left)?;
            let entry = entry.id;
            Some(LastLeft { entry, card, own })
        }))
    }

    /// The agent heard that the work of `last` is `state`: no later turn says it again.
    pub(crate) async fn mark_heard(
        &self,
        thread: &ThreadId,
        last: LastLeft,
        state: WorkspaceState,
    ) -> Result<(), TurnsError> {
        let LastLeft {
            entry,
            mut card,
            mut own,
        } = last;
        own.heard = Some(state);
        card.own = Some(own);
        let card = serde_json::to_value(card)?;
        let thread = thread.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(
                    async move { Ok(Threads::set_card_in(conn, &thread, &entry, &card).await?) },
                )
            })
            .await
    }
}
