//! One job: taking secrets out of the reports and lessons that are stored already.
//!
//! A text is hidden before it is written; a row written before that rule, or before a value was
//! saved as a secret, still holds it.
use super::RunsStore;
use crate::RunsError;
use crate::model::TaskLesson;
use core_secrets::Redactor;

/// How many rows are read at a time.
const PAGE: usize = 200;

/// How a column keeps its text.
#[derive(Clone, Copy)]
enum Form {
    Text,
    /// A JSON list of lines.
    Lines,
    /// A `TaskLesson` as JSON.
    Lesson,
}

/// One column: how its next page is read after a key, and how one row is written back while it
/// still holds what was read.
struct Column {
    form: Form,
    page: &'static str,
    write: &'static str,
}

const COLUMNS: [Column; 6] = [
    Column {
        form: Form::Text,
        page: "SELECT id, report FROM run_attempts WHERE id > ? AND report IS NOT NULL
               ORDER BY id LIMIT ?",
        write: "UPDATE run_attempts SET report = ? WHERE id = ? AND report = ?",
    },
    Column {
        form: Form::Lines,
        page: "SELECT id, not_verified_json FROM run_attempts
               WHERE id > ? AND not_verified_json IS NOT NULL ORDER BY id LIMIT ?",
        write: "UPDATE run_attempts SET not_verified_json = ?
                WHERE id = ? AND not_verified_json = ?",
    },
    Column {
        form: Form::Text,
        page: "SELECT attempt_id || ' ' || for_task || ' ' || check_id AS place, reported_note
               FROM run_checks WHERE place > ? AND reported_note IS NOT NULL
               ORDER BY place LIMIT ?",
        write: "UPDATE run_checks SET reported_note = ?
                WHERE attempt_id || ' ' || for_task || ' ' || check_id = ? AND reported_note = ?",
    },
    Column {
        form: Form::Text,
        page: "SELECT report_id, body FROM run_author_report WHERE report_id > ?
               ORDER BY report_id LIMIT ?",
        write: "UPDATE run_author_report SET body = ? WHERE report_id = ? AND body = ?",
    },
    Column {
        form: Form::Lesson,
        page: "SELECT attempt_id, record_json FROM run_lessons WHERE attempt_id > ?
               ORDER BY attempt_id LIMIT ?",
        write: "UPDATE run_lessons SET record_json = ? WHERE attempt_id = ? AND record_json = ?",
    },
    Column {
        form: Form::Text,
        page: "SELECT task_id, words FROM run_lesson_words WHERE task_id > ?
               AND words IS NOT NULL ORDER BY task_id LIMIT ?",
        write: "UPDATE run_lesson_words SET words = ? WHERE task_id = ? AND words = ?",
    },
];

impl Form {
    /// `text` without its secrets, or `None` when it holds none. A row that does not read as
    /// its form is left to whoever reads it.
    fn hidden(self, hide: &Redactor, text: &str) -> Option<String> {
        match self {
            Self::Text => Some(hide.text(text)).filter(|hidden| hidden != text),
            Self::Lines => {
                let lines: Vec<String> = serde_json::from_str(text).ok()?;
                let hidden: Vec<String> = lines.iter().map(|line| hide.text(line)).collect();
                let changed = hidden != lines;
                changed.then(|| serde_json::to_string(&hidden).ok())?
            }
            Self::Lesson => {
                let lesson: TaskLesson = serde_json::from_str(text).ok()?;
                let hidden = lesson.clone().without_secrets(hide);
                let changed = hidden != lesson;
                changed.then(|| serde_json::to_string(&hidden).ok())?
            }
        }
    }
}

impl RunsStore {
    /// Writes each kept text again without what `hide` finds in it, and answers how many it
    /// changed. A row somebody wrote meanwhile stays: their write hid it.
    pub async fn hide_kept(&self, hide: &Redactor) -> Result<u64, RunsError> {
        let mut changed = 0;
        for column in &COLUMNS {
            let mut after = String::new();
            loop {
                let rows: Vec<(String, String)> = sqlx::query_as(column.page)
                    .bind(&after)
                    .bind(PAGE as i64)
                    .fetch_all(self.storage.reader())
                    .await?;
                let Some((last, _)) = rows.last() else { break };
                after.clone_from(last);
                let whole = rows.len() == PAGE;
                let found: Vec<(String, String, String)> = (rows.into_iter())
                    .filter_map(|(key, text)| {
                        let hidden = column.form.hidden(hide, &text)?;
                        Some((hidden, key, text))
                    })
                    .collect();
                if !found.is_empty() {
                    changed += self.write_hidden(column.write, found).await?;
                }
                if !whole {
                    break;
                }
            }
        }
        Ok(changed)
    }

    async fn write_hidden(
        &self,
        write: &'static str,
        rows: Vec<(String, String, String)>,
    ) -> Result<u64, RunsError> {
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let mut changed = 0;
                    for (hidden, key, text) in rows {
                        let done = sqlx::query(write)
                            .bind(hidden)
                            .bind(key)
                            .bind(text)
                            .execute(&mut *conn)
                            .await?;
                        changed += done.rows_affected();
                    }
                    Ok(changed)
                })
            })
            .await
    }
}
