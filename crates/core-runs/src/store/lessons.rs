//! Lessons SQL: one record per attempt a task was stopped at on the cap, and what the person said
//! of a task's lesson.
//!
//! A task is copied into each next version of its plan. Its records are one lesson, the newest,
//! and the person's word on it holds for every copy: it is kept for each id the task had, and
//! looked for among the ids a copy came from.
use std::collections::HashMap;

use super::RunsStore;
use crate::RunsError;
use crate::model::{AttemptId, LessonWords, TaskLesson};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_plans::{Plans, TaskId, WorkflowId};
use core_projects::ProjectId;

/// How many lessons of a project are told, and may be named, at once.
const MOST: usize = 50;
/// The project stream's word that its lessons are not the ones last read. It holds no text.
const EVENT: &str = "LessonsChanged";
const SCOPE: &str = "run.lesson";

/// A task's lesson as it is kept: its newest record and the person's words over it.
pub struct KeptLesson {
    /// The ids the task had, that of the record's version first.
    pub ids: Vec<TaskId>,
    pub record: TaskLesson,
    pub corrected: Option<LessonWords>,
}

/// The records of one task.
struct Family {
    /// The attempts that left them, the newest record first.
    attempts: Vec<String>,
    /// That of the newest record's version first.
    ids: Vec<TaskId>,
    corrected: Option<LessonWords>,
}

impl RunsStore {
    /// Inserts the record of `attempt`, or replaces the one it has. False, and nothing is kept,
    /// when the person removed the task's lesson.
    pub async fn put_lesson(
        &self,
        attempt: &AttemptId,
        project: &ProjectId,
        lesson: &TaskLesson,
        by: Actor,
    ) -> Result<bool, RunsError> {
        let json = serde_json::to_string(lesson)?;
        let (attempt, project, ts) = (attempt.clone(), project.clone(), Storage::now());
        let (workflow, version, task) = (lesson.workflow_id.clone(), lesson.version, lesson.task);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let ids = Plans::task_lineage_in(conn, &workflow, task)
                        .await
                        .map_err(RunsError::from_plans)?;
                    let said = Self::said_in(conn, &project).await?;
                    if ids
                        .iter()
                        .any(|id| matches!(said.get(id.as_str()), Some(None)))
                    {
                        return Ok(false);
                    }
                    sqlx::query(
                        "INSERT INTO run_lessons
                           (attempt_id, project_id, workflow_id, version, task, record_json,
                            created_at, updated_at)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                         ON CONFLICT(attempt_id) DO UPDATE SET
                           record_json = excluded.record_json,
                           updated_at = excluded.updated_at",
                    )
                    .bind(attempt.as_str())
                    .bind(project.as_str())
                    .bind(workflow.as_str())
                    .bind(version)
                    .bind(i64::from(task))
                    .bind(&json)
                    .bind(&ts)
                    .bind(&ts)
                    .execute(&mut *conn)
                    .await?;
                    Self::told_in(conn, &project, by, &ts).await?;
                    Ok(true)
                })
            })
            .await
    }

    /// The task's latest record, by `created_at`, then `attempt_id`.
    pub async fn latest_lesson(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Option<(AttemptId, ProjectId, TaskLesson)>, RunsError> {
        let row: Option<(String, String, String)> = sqlx::query_as(
            "SELECT attempt_id, project_id, record_json FROM run_lessons
             WHERE workflow_id = ? AND version = ? AND task = ?
             ORDER BY created_at DESC, attempt_id DESC LIMIT 1",
        )
        .bind(workflow.as_str())
        .bind(version)
        .bind(i64::from(task))
        .fetch_optional(self.storage.reader())
        .await?;
        row.map(|(attempt, project, json)| {
            Ok((
                AttemptId::from_recorded(attempt),
                ProjectId::from_recorded(project),
                serde_json::from_str(&json)?,
            ))
        })
        .transpose()
    }

    /// The project's lessons, one for a task in all its versions, the newest first and no more
    /// than `MOST`.
    pub async fn lessons(&self, project: &ProjectId) -> Result<Vec<KeptLesson>, RunsError> {
        let mut read = self.snapshot().await?;
        let mut lessons = Vec::new();
        for family in Self::families_in(&mut read, project).await? {
            let json: String =
                sqlx::query_scalar("SELECT record_json FROM run_lessons WHERE attempt_id = ?")
                    .bind(&family.attempts[0])
                    .fetch_one(&mut *read)
                    .await?;
            lessons.push(KeptLesson {
                ids: family.ids,
                record: serde_json::from_str(&json)?,
                corrected: family.corrected,
            });
        }
        Ok(lessons)
    }

    /// Lays `words` over the lesson of `task`, or with none takes the lesson away for good: its
    /// records go, and `put_lesson` keeps no other for any copy of the task.
    pub async fn say_of_lesson(
        &self,
        command: CommandContext,
        project: &ProjectId,
        task: &TaskId,
        words: Option<String>,
    ) -> Result<(), RunsError> {
        let (project, task, ts) = (project.clone(), task.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let seen = CommandContext::classify(conn, &command, SCOPE, "").await;
                    let seen = seen.map_err(|error| match error {
                        StorageError::CommandConflict => RunsError::CommandConflict,
                        other => other.into(),
                    })?;
                    if seen.is_some() {
                        return Ok(());
                    }
                    let mut families = Self::families_in(conn, &project).await?.into_iter();
                    let family = families
                        .find(|family| family.ids.contains(&task))
                        .ok_or(RunsError::NotFound)?;
                    for id in &family.ids {
                        sqlx::query(
                            "INSERT INTO run_lesson_words (task_id, project_id, words, said_at)
                             VALUES (?, ?, ?, ?) ON CONFLICT (task_id) DO UPDATE SET
                             words = excluded.words, said_at = excluded.said_at",
                        )
                        .bind(id.as_str())
                        .bind(project.as_str())
                        .bind(&words)
                        .bind(&ts)
                        .execute(&mut *conn)
                        .await?;
                    }
                    if words.is_none() {
                        for attempt in &family.attempts {
                            sqlx::query("DELETE FROM run_lessons WHERE attempt_id = ?")
                                .bind(attempt)
                                .execute(&mut *conn)
                                .await?;
                        }
                    }
                    Self::told_in(conn, &project, Actor::user("local"), &ts).await?;
                    let at = task.as_str();
                    CommandContext::record_command(conn, &command, SCOPE, "", "Lesson", at, &ts)
                        .await?;
                    Ok(())
                })
            })
            .await
    }

    /// The project's records by task, the task with the newest record first.
    async fn families_in(conn: &mut Tx, project: &ProjectId) -> Result<Vec<Family>, RunsError> {
        let rows: Vec<(String, String, u32)> = sqlx::query_as(
            "SELECT attempt_id, workflow_id, task FROM run_lessons WHERE project_id = ?
             ORDER BY created_at DESC, attempt_id DESC",
        )
        .bind(project.as_str())
        .fetch_all(&mut *conn)
        .await?;
        let said = Self::said_in(conn, project).await?;
        let mut versions: HashMap<String, HashMap<u32, Vec<TaskId>>> = HashMap::new();
        let mut families: Vec<Family> = Vec::new();
        for (attempt, workflow, task) in rows {
            if !versions.contains_key(&workflow) {
                let id = WorkflowId::from_recorded(workflow.clone());
                let ids = Plans::task_lineages_in(conn, &id).await;
                versions.insert(workflow.clone(), ids.map_err(RunsError::from_plans)?);
            }
            // A plan that is gone takes its tasks' lessons with it.
            let Some(ids) = versions[&workflow].get(&task) else {
                continue;
            };
            let same = |family: &&mut Family| family.ids.iter().any(|id| ids.contains(id));
            if let Some(family) = families.iter_mut().find(same) {
                family.attempts.push(attempt);
                for id in ids {
                    if !family.ids.contains(id) {
                        family.ids.push(id.clone());
                    }
                }
                continue;
            }
            let word = ids.iter().find_map(|id| said.get(id.as_str()));
            if !matches!(word, Some(None)) {
                families.push(Family {
                    attempts: vec![attempt],
                    ids: ids.clone(),
                    corrected: word.cloned().flatten(),
                });
            }
        }
        families.truncate(MOST);
        Ok(families)
    }

    /// What the person said of the project's lessons, by task id: their words, or `None` for a
    /// lesson they removed.
    async fn said_in(
        conn: &mut Tx,
        project: &ProjectId,
    ) -> Result<HashMap<String, Option<LessonWords>>, RunsError> {
        let rows: Vec<(String, Option<String>, String)> = sqlx::query_as(
            "SELECT task_id, words, said_at FROM run_lesson_words WHERE project_id = ?
             ORDER BY task_id",
        )
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, words, said_at)| (id, words.map(|words| LessonWords { words, said_at })))
            .collect())
    }

    async fn told_in(
        conn: &mut Tx,
        project: &ProjectId,
        by: Actor,
        at: &str,
    ) -> Result<(), RunsError> {
        let event = JournalEntry::new(EVENT, by)
            .with_project(project.as_str())
            .with_payload(serde_json::json!({ "project_id": project }));
        JournalEntry::append_event(conn, event, at).await?;
        Ok(())
    }
}
