//! One job: the question whether an agent may write in the person's own files this once, and the
//! permission their click gave.

use core_db::Storage;
use core_operations::Operations;
use core_threads::{ThreadEntryId, ThreadId, Threads};
use core_workspaces::{DirectRequest, GrantId, Mode};

use super::changes::{Unexplained, shadows};
use super::questions::{LATEST, NewQuestion};
use crate::TurnsError;
use crate::model::{QuestionId, QuestionOption};

/// The answer that gives it: the first.
const ONCE: &str = "Write in my files this once";
const COMMITTED: &str = "I committed them";
const NO: &str = "No";
/// How many files the words of the question name.
const SAID: usize = 3;

/// Why a change cannot be made in a copy of the project and taken in from there.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum NoCopy {
    /// The person has changed these and not committed it, so the copy would not have it.
    Unsaved {
        files: Vec<String>,
    },
    /// Git ignores these, so what became of them in the copy would never come out of it.
    Ignored {
        files: Vec<String>,
    },
    NotGit,
    NoCommit,
}

impl NoCopy {
    /// Why, in one sentence for the agent and the person.
    pub(crate) fn said(&self) -> String {
        let named = |files: &[String]| Unexplained::named(files, 0, SAID);
        match self {
            Self::Unsaved { files } => format!(
                "The person has changes in {} that are not committed, and a copy of the project \
                 does not have them.",
                named(files)
            ),
            Self::Ignored { files } => format!(
                "Git ignores {}, so a change made in a copy of the project would never reach the \
                 person.",
                named(files)
            ),
            Self::NotGit => "The project is not a Git repository, so there is no copy of it to \
                             write in."
                .into(),
            Self::NoCommit => "The project's repository has no commit yet, so there is no copy \
                               of it to write in."
                .into(),
        }
    }
}

/// What the question asks for, as its card carries it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct AskedPermission {
    pub(crate) paths: Vec<String>,
    pub(crate) why: NoCopy,
    /// Set once the person's click gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    given: Option<Given>,
}

/// A permission for this once: it ends with the turn that began after it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Given {
    pub(crate) grant: GrantId,
    /// The person's own permission it took the place of, which comes back after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) before: Option<DirectRequest>,
    /// Where this conversation's agent worked before it, when that was set for it alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<Mode>,
}

impl AskedPermission {
    fn of(card: &serde_json::Value) -> Option<Self> {
        serde_json::from_value(card.get("permission")?.clone()).ok()
    }

    fn question(&self) -> String {
        let files = Unexplained::named(&self.paths, 0, SAID);
        format!(
            "May the agent write in your own files this once? {} It wants to change {files}.",
            self.why.said()
        )
    }

    fn options(&self) -> Vec<QuestionOption> {
        let other = match self.why {
            NoCopy::Unsaved { .. } => COMMITTED,
            _ => NO,
        };
        let labels = [ONCE, other].into_iter();
        labels
            .map(|label| QuestionOption {
                label: label.into(),
            })
            .collect()
    }
}

impl super::TurnsStore {
    /// Asks the person to let the thread's agent write `paths` in their own files. A question
    /// that asks for as much already waits: it is not asked twice.
    pub(crate) async fn ask_permission(
        &self,
        thread: &ThreadId,
        paths: Vec<String>,
        why: NoCopy,
    ) -> Result<(), TurnsError> {
        let thread = thread.clone();
        let asked = AskedPermission {
            paths,
            why,
            given: None,
        };
        let ts = Storage::now();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for (_, open) in Self::permissions_in(conn, &thread, None).await? {
                        if asked.paths.iter().all(|path| open.paths.contains(path)) {
                            return Ok(());
                        }
                    }
                    let question = NewQuestion {
                        author: shadows(),
                        question: asked.question(),
                        options: asked.options(),
                        change: None,
                        permission: Some(asked),
                    };
                    let operation = Operations::pending_or_running_in(conn, &thread).await?;
                    Self::insert_question_in(conn, &thread, question, operation.as_ref(), &ts)
                        .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The thread's latest questions about a permission, with their entries: those answered
    /// with the option `chosen`, or those that wait.
    async fn permissions_in(
        conn: &mut sqlx::SqliteConnection,
        thread: &ThreadId,
        chosen: Option<i64>,
    ) -> Result<Vec<(ThreadEntryId, AskedPermission)>, TurnsError> {
        let entries: Vec<String> = sqlx::query_scalar(
            "SELECT entry_id FROM person_question
              WHERE thread_id = ? AND chosen IS ? ORDER BY asked_at DESC, id LIMIT ?",
        )
        .bind(thread.as_str())
        .bind(chosen)
        .bind(LATEST)
        .fetch_all(&mut *conn)
        .await?;
        let mut found = Vec::new();
        for entry in entries {
            let entry = ThreadEntryId::from_recorded(entry);
            let card = serde_json::from_str(&Threads::card_in(conn, &entry).await?)?;
            found.extend(AskedPermission::of(&card).map(|asked| (entry, asked)));
        }
        Ok(found)
    }

    /// What the person allowed with their answer to `question` and has not been given yet.
    pub(crate) async fn allowed(
        &self,
        question: &QuestionId,
    ) -> Result<Option<AskedPermission>, TurnsError> {
        let mut conn = self.storage.reader().begin().await?;
        let entry: Option<String> =
            sqlx::query_scalar("SELECT entry_id FROM person_question WHERE id = ? AND chosen = 0")
                .bind(question.as_str())
                .fetch_optional(&mut *conn)
                .await?;
        let Some(entry) = entry.map(ThreadEntryId::from_recorded) else {
            return Ok(None);
        };
        let card = serde_json::from_str(&Threads::card_in(&mut conn, &entry).await?)?;
        Ok(AskedPermission::of(&card).filter(|asked| asked.given.is_none()))
    }

    /// The person's click on `question` gave this permission.
    pub(crate) async fn record_given(
        &self,
        thread: &ThreadId,
        question: &QuestionId,
        given: Given,
    ) -> Result<(), TurnsError> {
        let (thread, question) = (thread.clone(), question.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let entry: String =
                        sqlx::query_scalar("SELECT entry_id FROM person_question WHERE id = ?")
                            .bind(question.as_str())
                            .fetch_one(&mut *conn)
                            .await?;
                    let entry = ThreadEntryId::from_recorded(entry);
                    let card = Threads::card_in(conn, &entry).await?;
                    let mut card: serde_json::Value = serde_json::from_str(&card)?;
                    card["permission"]["given"] = serde_json::to_value(given)?;
                    Ok(Threads::set_card_in(conn, &thread, &entry, &card).await?)
                })
            })
            .await
    }

    /// The permissions for one time that the person gave in `thread`, ended ones among them.
    pub(crate) async fn given_once(&self, thread: &ThreadId) -> Result<Vec<Given>, TurnsError> {
        let mut conn = self.storage.reader().begin().await?;
        let answered = Self::permissions_in(&mut conn, thread, Some(0)).await?;
        Ok(answered
            .into_iter()
            .filter_map(|(_, asked)| asked.given)
            .collect())
    }
}
