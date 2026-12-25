//! One job: the `person_question` queries — a question asked, and its one answer.

use std::collections::HashSet;

use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError};
use core_operations::{OperationId, Operations};
use core_threads::{NewThreadEntry, ThreadEntryId, ThreadEntryKind, ThreadId, ThreadKind, Threads};

use super::changes::{planner, shadows};
use super::permission::AskedPermission;
use super::queue::{QueuedFields, SCOPE};
use crate::TurnsError;
use crate::model::{QuestionId, QuestionOption, QueuedMessage, QueuedMessageId};
use crate::weight::AskedChange;

/// The settings the answer's turn runs under: model, mode and effort.
pub(crate) type AnswerSettings = (String, String, Option<String>);

/// The answers to a question about a change of the agent's own; the first keeps it.
const KEEP: &str = "Keep it";
const PLAN: &str = "Make a plan for it";
/// How many of a thread's latest questions are looked through for those about a change.
pub(super) const LATEST: u32 = 50;

/// A question to write, and who asks it.
pub(super) struct NewQuestion {
    pub(super) author: Actor,
    pub(super) question: String,
    pub(super) options: Vec<QuestionOption>,
    /// What Shadows' own question is about: a change that is there already, or a permission.
    pub(super) change: Option<AskedChange>,
    pub(super) permission: Option<AskedPermission>,
}

/// A question's card: what the conversation draws, `chosen` null until answered.
/// `thread_id` is the thread asked: a fork copies the card unchanged, so a
/// card whose thread is not its conversation's is history, not a question.
fn card(
    id: &QuestionId,
    thread: &ThreadId,
    asked: &NewQuestion,
) -> Result<serde_json::Value, serde_json::Error> {
    let mut card = serde_json::json!({
        "question_id": id,
        "thread_id": thread,
        "question": asked.question,
        "options": asked.options,
        "chosen": null,
    });
    if let Some(change) = &asked.change {
        card["change"] = serde_json::to_value(change)?;
    }
    if let Some(permission) = &asked.permission {
        card["permission"] = serde_json::to_value(permission)?;
    }
    Ok(card)
}

/// Journals that `question` was asked or answered, under its project, so a page showing
/// what waits for the person reads it again.
async fn changed(
    conn: &mut core_db::Tx,
    thread: &ThreadId,
    question: &QuestionId,
    (state, actor): (&str, Actor),
    operation: Option<&OperationId>,
    ts: &str,
) -> Result<(), StorageError> {
    let project = Threads::project_in(conn, thread).await?;
    let mut event = JournalEntry::new("PersonQuestionChanged", actor)
        .with_project(project.as_str())
        .with_thread(thread.as_str())
        .with_payload(serde_json::json!({ "question_id": question, "state": state }));
    if let Some(operation) = operation {
        event = event.with_operation(operation.as_str());
    }
    JournalEntry::append_event(conn, event, ts).await?;
    Ok(())
}

impl super::TurnsStore {
    /// Records the question and its entry in one transaction; an executor's
    /// thread asks no one.
    pub async fn ask_question(
        &self,
        thread: &ThreadId,
        question: &str,
        options: &[QuestionOption],
    ) -> Result<QuestionId, TurnsError> {
        let thread = thread.clone();
        let asked = NewQuestion {
            author: planner(),
            question: question.to_owned(),
            options: options.to_vec(),
            change: None,
            permission: None,
        };
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let context = Threads::turn_context_in(conn, &thread).await?;
                    if context.kind == ThreadKind::Executor {
                        return Err(TurnsError::InvalidCommand(
                            "only the Planner asks the person".into(),
                        ));
                    }
                    let operation = Operations::pending_or_running_in(conn, &thread).await?;
                    Self::insert_question_in(conn, &thread, asked, operation.as_ref(), &ts).await
                })
            })
            .await
    }

    pub(super) async fn insert_question_in(
        conn: &mut core_db::Tx,
        thread: &ThreadId,
        asked: NewQuestion,
        operation: Option<&OperationId>,
        ts: &str,
    ) -> Result<QuestionId, TurnsError> {
        let id = QuestionId::generate();
        let card = card(&id, thread, &asked)?;
        let entry = Threads::append_entry_in(
            conn,
            thread,
            NewThreadEntry {
                kind: ThreadEntryKind::PersonQuestion,
                author: asked.author.clone(),
                body: &asked.question,
                refs: &[],
                card: Some(&card),
                operation_id: operation.map(|op| op.as_str()),
            },
            ts,
        )
        .await?;
        sqlx::query(
            "INSERT INTO person_question
               (id, thread_id, entry_id, question, options, chosen, asked_at, answered_at)
             VALUES (?,?,?,?,?,NULL,?,NULL)",
        )
        .bind(id.as_str())
        .bind(thread.as_str())
        .bind(entry.id.as_str())
        .bind(&asked.question)
        .bind(serde_json::to_string(&asked.options)?)
        .bind(ts)
        .execute(&mut *conn)
        .await?;
        changed(conn, thread, &id, ("asked", asked.author), operation, ts).await?;
        Ok(id)
    }

    /// Asks the person, in the caller's transaction, to keep the guarded files `operation`
    /// changed or to have them planned. A danger that an open question names already is not
    /// asked about again.
    pub(super) async fn ask_to_keep_in(
        conn: &mut core_db::Tx,
        thread: &ThreadId,
        operation: &OperationId,
        change: AskedChange,
        ts: &str,
    ) -> Result<(), TurnsError> {
        let open: Vec<String> = sqlx::query_scalar(
            "SELECT entry_id FROM person_question
              WHERE thread_id = ? AND chosen IS NULL ORDER BY asked_at DESC, id LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(LATEST)
        .fetch_all(&mut *conn)
        .await?;
        let open = Self::changes_asked_in(conn, open).await?;
        let Some(change) = change.beyond(&open) else {
            return Ok(());
        };
        let asked = NewQuestion {
            author: shadows(),
            question: change.question(),
            options: [KEEP, PLAN]
                .map(|label| QuestionOption {
                    label: label.into(),
                })
                .into(),
            change: Some(change),
            permission: None,
        };
        Self::insert_question_in(conn, thread, asked, Some(operation), ts).await?;
        Ok(())
    }

    /// The marks of the lines the person said to keep in `thread`.
    pub(crate) async fn kept(&self, thread: &ThreadId) -> Result<HashSet<String>, TurnsError> {
        let mut read = self.storage.reader().begin().await?;
        let kept: Vec<String> = sqlx::query_scalar(
            "SELECT entry_id FROM person_question
              WHERE thread_id = ? AND chosen = 0 ORDER BY asked_at DESC, id LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(LATEST)
        .fetch_all(&mut *read)
        .await?;
        let kept = Self::changes_asked_in(&mut read, kept).await?;
        Ok(kept.into_iter().flat_map(|change| change.marks).collect())
    }

    /// What those of the questions with these `entries` that Shadows asked are about.
    async fn changes_asked_in(
        conn: &mut sqlx::SqliteConnection,
        entries: Vec<String>,
    ) -> Result<Vec<AskedChange>, TurnsError> {
        let mut changes = Vec::new();
        for entry in entries {
            changes
                .extend(Self::change_asked_in(conn, &ThreadEntryId::from_recorded(entry)).await?);
        }
        Ok(changes)
    }

    /// The change a question's entry is about; none when an agent asked it.
    pub(super) async fn change_asked_in(
        conn: &mut sqlx::SqliteConnection,
        entry: &ThreadEntryId,
    ) -> Result<Option<AskedChange>, TurnsError> {
        let card: serde_json::Value = serde_json::from_str(&Threads::card_in(conn, entry).await?)?;
        Ok(card
            .get("change")
            .and_then(|change| serde_json::from_value(change.clone()).ok()))
    }

    /// In one transaction: the choice, the card that shows it, and the
    /// person's message waiting to be sent. Answers the message and whether
    /// the thread was idle; a replay answers the first message, idle, so the
    /// caller asks for its turn again.
    pub async fn answer_question(
        &self,
        ctx: &CommandContext,
        thread: &ThreadId,
        question: &QuestionId,
        option: usize,
        settings: AnswerSettings,
    ) -> Result<(QueuedMessage, bool), TurnsError> {
        let (ctx, thread, question) = (ctx.clone(), thread.clone(), question.clone());
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    if let Some(outcome) =
                        CommandContext::classify(conn, &ctx, SCOPE, thread.as_str()).await?
                    {
                        return Ok((serde_json::from_str(&outcome)?, true));
                    }
                    Threads::require_live_in(conn, &thread).await?;
                    let row: Option<(String, String, String, String, Option<i64>)> =
                        sqlx::query_as(
                            "SELECT thread_id, entry_id, question, options, chosen
                               FROM person_question WHERE id = ?",
                        )
                        .bind(question.as_str())
                        .fetch_optional(&mut *conn)
                        .await?;
                    let (asked_in, entry, text, options, chosen) =
                        row.ok_or(StorageError::NotFound("person_question"))?;
                    if asked_in != thread.as_str() {
                        return Err(TurnsError::InvalidCommand(
                            "the question was asked in another conversation".into(),
                        ));
                    }
                    if chosen.is_some() {
                        return Err(StorageError::CommandConflict.into());
                    }
                    let options: Vec<QuestionOption> = serde_json::from_str(&options)?;
                    let Some(label) = options.get(option).map(|o| o.label.clone()) else {
                        return Err(TurnsError::InvalidCommand(
                            "the question has no such option".into(),
                        ));
                    };
                    sqlx::query(
                        "UPDATE person_question SET chosen = ?, answered_at = ? WHERE id = ?",
                    )
                    .bind(option as i64)
                    .bind(&ts)
                    .bind(question.as_str())
                    .execute(&mut *conn)
                    .await?;
                    let entry = ThreadEntryId::from_recorded(entry);
                    let card = Threads::card_in(conn, &entry).await?;
                    let mut card: serde_json::Value = serde_json::from_str(&card)?;
                    card["chosen"] = option.into();
                    Threads::set_card_in(conn, &thread, &entry, &card).await?;
                    let person = Actor {
                        kind: ctx.principal_kind.clone(),
                        id: ctx.principal_id.clone(),
                    };
                    let answered = ("answered", person);
                    changed(conn, &thread, &question, answered, None, &ts).await?;
                    let idle = !Operations::has_open_in(conn, &thread).await?;
                    let (model, mode, effort) = settings;
                    let fields: QueuedFields = (
                        format!("Answer to \"{text}\": {label}"),
                        model,
                        mode,
                        effort,
                        None,
                        None,
                    );
                    let id = QueuedMessageId::generate();
                    let queued =
                        Self::insert_queued_in(conn, &ctx, &thread, &id, &fields, &[], None, &ts)
                            .await?;
                    Ok((queued, idle))
                })
            })
            .await
    }
}
