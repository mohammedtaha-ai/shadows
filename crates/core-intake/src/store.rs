//! One job: the intake's rows. Every change names the reader's own thread or the state it
//! leaves, so a reader that was stopped, or runs twice, changes nothing.

use codebase::{CodeArea, Codebase};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{ProjectId, Projects};
use core_threads::{ThreadId, Threads};
use sqlx::SqliteConnection;

use crate::standing::{Standing, estimate};
use crate::{
    AreaReport, IntakeArea, IntakeChoice, IntakeError, IntakeRecord, IntakeReport, IntakeState,
    IntakeView, ReaderChoice, ReadingState,
};

/// `project_intake` as stored.
#[derive(sqlx::FromRow)]
pub(crate) struct Row {
    pub(crate) state: String,
    pub(crate) why: Option<String>,
    harness: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    thread_id: Option<String>,
    pub(crate) report_json: Option<String>,
    pub(crate) choice: Option<String>,
}

#[derive(sqlx::FromRow)]
struct AreaRow {
    number: i64,
    area_json: String,
    state: String,
    thread_id: Option<String>,
    reason: Option<String>,
    report_json: Option<String>,
}

/// A reading to begin, or to go on with.
#[derive(Debug, Clone)]
pub struct Begin {
    pub reader: ReaderChoice,
    /// The Planner's conversation to tell; the one it had stays when none is given.
    pub thread: Option<ThreadId>,
}

/// An area given to a reader's new thread.
#[derive(Debug, Clone)]
pub struct Claimed {
    pub number: u32,
    pub area: CodeArea,
    pub thread: ThreadId,
    pub reader: ReaderChoice,
}

/// How a reader's work ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settled {
    /// Nothing is left to read: the Planner hears it as message `told`.
    Last {
        told: u32,
        thread: Option<ThreadId>,
    },
    More,
    /// The area was no longer this reader's.
    Gone,
}

const SCOPE: &str = "Project";

impl Row {
    fn choice(&self) -> Result<Option<IntakeChoice>, StorageError> {
        self.choice.as_deref().map(word).transpose()
    }

    fn reader(&self) -> Option<ReaderChoice> {
        Some(ReaderChoice {
            harness: self.harness.clone()?,
            model: self.model.clone()?,
            effort: self.effort.clone(),
        })
    }
}

/// A snake_case word as the enum it names.
fn word<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, StorageError> {
    Ok(serde_json::from_value(serde_json::Value::String(
        text.to_string(),
    ))?)
}

impl IntakeRecord {
    pub(crate) async fn row_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Option<Row>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT state, why, harness, model, effort, thread_id, report_json, choice
               FROM project_intake WHERE project_id = ?",
        )
        .bind(project.as_str())
        .fetch_optional(conn)
        .await?)
    }

    pub(crate) async fn areas_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<Vec<IntakeArea>, StorageError> {
        let rows: Vec<AreaRow> = sqlx::query_as(
            "SELECT number, area_json, state, thread_id, reason, report_json
               FROM intake_area WHERE project_id = ? ORDER BY number",
        )
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        rows.into_iter()
            .map(|row| {
                let area: CodeArea = serde_json::from_str(&row.area_json)?;
                let report = row.report_json.as_deref().map(serde_json::from_str);
                Ok(IntakeArea {
                    number: row.number as u32,
                    title: area.title,
                    paths: area.paths,
                    files: area.files,
                    state: word(&row.state)?,
                    reason: row.reason,
                    thread_id: row.thread_id.map(ThreadId::from_recorded),
                    report: report.transpose()?,
                })
            })
            .collect()
    }

    /// The whole intake; `planned` as `standing_in` asks it.
    pub async fn view(
        &self,
        project: &ProjectId,
        planned: bool,
    ) -> Result<IntakeView, IntakeError> {
        let mut tx = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut tx, project).await?;
        let Standing { state, size } = Self::standing_in(&mut tx, project, planned).await?;
        let row = Self::row_in(&mut tx, project).await?;
        let areas = Self::areas_in(&mut tx, project).await?;
        let cut = Codebase::areas_in(&mut tx, project).await?;
        Ok(IntakeView {
            state,
            size,
            area_count: if areas.is_empty() {
                cut.len()
            } else {
                areas.len()
            } as u32,
            estimated_tokens: estimate(&cut),
            why: row.as_ref().and_then(|row| row.why.clone()),
            reader: row.as_ref().and_then(Row::reader),
            areas,
            thread_id: (row.as_ref().and_then(|row| row.thread_id.clone()))
                .map(ThreadId::from_recorded),
            report: (row.as_ref().and_then(|row| row.report_json.as_deref()))
                .map(serde_json::from_str)
                .transpose()?,
            choice: row.as_ref().map(Row::choice).transpose()?.flatten(),
            left: None,
        })
    }

    /// Begins the reading, or goes on with it: the areas that wait and those that failed are
    /// read, and what was read stays. A project that is known already is refused.
    pub async fn begin(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        begin: Begin,
        planned: bool,
    ) -> Result<(), IntakeError> {
        self.command(ctx, project, move |conn, project, ts| {
            Box::pin(async move {
                let state = Self::standing_in(conn, &project, planned).await?.state;
                let cut = !Self::areas_in(conn, &project).await?.is_empty();
                match state {
                    IntakeState::Offered | IntakeState::Skipped if !cut => {
                        let areas = Codebase::areas_in(conn, &project).await?;
                        if areas.is_empty() {
                            return Err(IntakeError::Invalid(
                                "the project has no code to read yet".into(),
                            ));
                        }
                        sqlx::query("DELETE FROM project_intake WHERE project_id = ?")
                            .bind(project.as_str())
                            .execute(&mut *conn)
                            .await?;
                        sqlx::query(
                            "INSERT INTO project_intake
                               (project_id, state, harness, model, effort, thread_id,
                                started_at, updated_at)
                             VALUES (?, 'reading', ?, ?, ?, ?, ?, ?)",
                        )
                        .bind(project.as_str())
                        .bind(&begin.reader.harness)
                        .bind(&begin.reader.model)
                        .bind(&begin.reader.effort)
                        .bind(begin.thread.as_ref().map(ThreadId::as_str))
                        .bind(&ts)
                        .bind(&ts)
                        .execute(&mut *conn)
                        .await?;
                        for (at, area) in areas.iter().enumerate() {
                            sqlx::query(
                                "INSERT INTO intake_area (project_id, number, area_json, state)
                                 VALUES (?, ?, ?, 'waiting')",
                            )
                            .bind(project.as_str())
                            .bind(at as i64 + 1)
                            .bind(serde_json::to_string(area)?)
                            .execute(&mut *conn)
                            .await?;
                        }
                    }
                    IntakeState::Offered
                    | IntakeState::Skipped
                    | IntakeState::Reading
                    | IntakeState::Stopped
                    | IntakeState::Report => {
                        sqlx::query(
                            "UPDATE project_intake
                                SET state = 'reading', why = NULL, harness = ?, model = ?,
                                    effort = ?, thread_id = COALESCE(?, thread_id),
                                    updated_at = ?
                              WHERE project_id = ?",
                        )
                        .bind(&begin.reader.harness)
                        .bind(&begin.reader.model)
                        .bind(&begin.reader.effort)
                        .bind(begin.thread.as_ref().map(ThreadId::as_str))
                        .bind(&ts)
                        .bind(project.as_str())
                        .execute(&mut *conn)
                        .await?;
                        sqlx::query(
                            "UPDATE intake_area SET state = 'waiting'
                              WHERE project_id = ? AND state = 'failed'",
                        )
                        .bind(project.as_str())
                        .execute(&mut *conn)
                        .await?;
                    }
                    IntakeState::Known | IntakeState::Indexing => {
                        return Err(IntakeError::Invalid(
                            "there is nothing to take in: the project is new, or Shadows knows \
                             it already"
                                .into(),
                        ));
                    }
                    IntakeState::Choice | IntakeState::Recording | IntakeState::Done => {
                        return Err(IntakeError::Invalid(
                            "the project was read already and has its report".into(),
                        ));
                    }
                }
                Ok(())
            })
        })
        .await
    }

    /// Gives the next waiting area a reader's thread, while fewer than `at_once` run.
    pub async fn claim(
        &self,
        project: &ProjectId,
        at_once: u32,
    ) -> Result<Option<Claimed>, IntakeError> {
        let project = project.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let Some(row) = Self::row_in(conn, &project).await? else {
                        return Ok(None);
                    };
                    let running: i64 = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM intake_area
                          WHERE project_id = ? AND state = 'reading'",
                    )
                    .bind(project.as_str())
                    .fetch_one(&mut *conn)
                    .await?;
                    let next: Option<(i64, String)> = sqlx::query_as(
                        "SELECT number, area_json FROM intake_area
                          WHERE project_id = ? AND state = 'waiting' ORDER BY number LIMIT 1",
                    )
                    .bind(project.as_str())
                    .fetch_optional(&mut *conn)
                    .await?;
                    let (Some((number, area)), Some(reader)) = (next, row.reader()) else {
                        return Ok(None);
                    };
                    if row.state != "reading" || running >= i64::from(at_once) {
                        return Ok(None);
                    }
                    let area: CodeArea = serde_json::from_str(&area)?;
                    let title = format!("Reading {}", area.title);
                    let thread =
                        Threads::create_executor_in(conn, &project, title, &reader.harness).await?;
                    sqlx::query(
                        "UPDATE intake_area SET state = 'reading', thread_id = ?, report_json = NULL
                          WHERE project_id = ? AND number = ?",
                    )
                    .bind(thread.as_str())
                    .bind(project.as_str())
                    .bind(number)
                    .execute(&mut *conn)
                    .await?;
                    changed(conn, &project, Actor::system(), &Storage::now()).await?;
                    Ok(Some(Claimed {
                        number: number as u32,
                        area,
                        thread,
                        reader,
                    }))
                })
            })
            .await
    }

    /// The area `thread` reads now; None for a thread that reads none.
    pub async fn reading(
        &self,
        thread: &ThreadId,
    ) -> Result<Option<(ProjectId, u32, CodeArea)>, IntakeError> {
        let row: Option<(String, i64, String)> = sqlx::query_as(
            "SELECT project_id, number, area_json FROM intake_area
              WHERE thread_id = ? AND state = 'reading'",
        )
        .bind(thread.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        let Some((project, number, area)) = row else {
            return Ok(None);
        };
        Ok(Some((
            ProjectId::from_recorded(project),
            number as u32,
            serde_json::from_str(&area)?,
        )))
    }

    /// Whether the reader of `thread` has reported.
    pub async fn reported(&self, thread: &ThreadId) -> Result<bool, IntakeError> {
        let any = "SELECT EXISTS (SELECT 1 FROM intake_area
                                   WHERE thread_id = ? AND report_json IS NOT NULL)";
        Ok(sqlx::query_scalar(any)
            .bind(thread.as_str())
            .fetch_one(self.storage.reader())
            .await?)
    }

    /// Keeps what the reader of `thread` reported; a second report replaces the first while
    /// it still reads.
    pub async fn keep_area_report(
        &self,
        thread: &ThreadId,
        report: &AreaReport,
    ) -> Result<(), IntakeError> {
        let (thread, report) = (thread.clone(), serde_json::to_string(report)?);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let done = sqlx::query(
                        "UPDATE intake_area SET report_json = ?
                          WHERE thread_id = ? AND state = 'reading'",
                    )
                    .bind(report)
                    .bind(thread.as_str())
                    .execute(&mut *conn)
                    .await?;
                    if done.rows_affected() == 0 {
                        return Err(IntakeError::Invalid(
                            "this reading was stopped: end your turn".into(),
                        ));
                    }
                    Ok(())
                })
            })
            .await
    }

    /// The reader of `thread` ended: read when it reported, else failed for `reason`.
    pub async fn settle(
        &self,
        project: &ProjectId,
        thread: &ThreadId,
        reason: Option<String>,
    ) -> Result<Settled, IntakeError> {
        let (project, thread) = (project.clone(), thread.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let ts = Storage::now();
                    let moved = sqlx::query(
                        "UPDATE intake_area
                            SET state = CASE WHEN report_json IS NULL THEN 'failed'
                                             ELSE 'read' END,
                                reason = CASE WHEN report_json IS NULL THEN ? END,
                                finished_at = ?
                          WHERE project_id = ? AND thread_id = ? AND state = 'reading'",
                    )
                    .bind(reason.unwrap_or_else(|| "it ended without a report".into()))
                    .bind(&ts)
                    .bind(project.as_str())
                    .bind(thread.as_str())
                    .execute(&mut *conn)
                    .await?;
                    if moved.rows_affected() == 0 {
                        return Ok(Settled::Gone);
                    }
                    changed(conn, &project, Actor::system(), &ts).await?;
                    let left: i64 = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM intake_area
                          WHERE project_id = ? AND state IN ('waiting', 'reading')",
                    )
                    .bind(project.as_str())
                    .fetch_one(&mut *conn)
                    .await?;
                    if left > 0 {
                        return Ok(Settled::More);
                    }
                    let (told, planner): (i64, Option<String>) = sqlx::query_as(
                        "UPDATE project_intake SET told = told + 1, updated_at = ?
                          WHERE project_id = ? RETURNING told, thread_id",
                    )
                    .bind(&ts)
                    .bind(project.as_str())
                    .fetch_one(&mut *conn)
                    .await?;
                    Ok(Settled::Last {
                        told: told as u32,
                        thread: planner.map(ThreadId::from_recorded),
                    })
                })
            })
            .await
    }

    /// Stops the reading for the person. Answers the readers that ran, for their sessions to
    /// be closed; their areas wait again.
    pub async fn stop(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
    ) -> Result<Vec<ThreadId>, IntakeError> {
        let running = self.running(project).await?;
        self.command(ctx, project, move |conn, project, ts| {
            Box::pin(async move { Ok(halt(conn, &project, None, &ts).await?) })
        })
        .await?;
        Ok(running)
    }

    /// `stop` by Shadows, which says why.
    pub async fn halt(
        &self,
        project: &ProjectId,
        why: String,
    ) -> Result<Vec<ThreadId>, IntakeError> {
        let running = self.running(project).await?;
        let own = project.clone();
        self.storage
            .write_txn_as::<_, _, IntakeError>(move |conn| {
                Box::pin(async move {
                    let ts = Storage::now();
                    halt(conn, &own, Some(&why), &ts).await?;
                    changed(conn, &own, Actor::system(), &ts).await?;
                    Ok(())
                })
            })
            .await?;
        Ok(running)
    }

    async fn running(&self, project: &ProjectId) -> Result<Vec<ThreadId>, IntakeError> {
        let threads: Vec<String> = sqlx::query_scalar(
            "SELECT thread_id FROM intake_area
              WHERE project_id = ? AND state = 'reading' ORDER BY number",
        )
        .bind(project.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(threads.into_iter().map(ThreadId::from_recorded).collect())
    }

    /// No reader survives its daemon: every reading that ran waits for the person to go on.
    pub async fn recover(&self) -> Result<u64, IntakeError> {
        self.storage
            .write_txn_as(|conn| {
                Box::pin(async move {
                    let ts = Storage::now();
                    let running: Vec<String> = sqlx::query_scalar(
                        "SELECT project_id FROM project_intake p
                          WHERE state = 'reading' AND EXISTS (
                                SELECT 1 FROM intake_area a WHERE a.project_id = p.project_id
                                   AND a.state IN ('waiting', 'reading'))
                          ORDER BY project_id",
                    )
                    .fetch_all(&mut *conn)
                    .await?;
                    for project in &running {
                        let project = ProjectId::from_recorded(project.clone());
                        halt(conn, &project, Some("Shadows was restarted"), &ts).await?;
                    }
                    Ok(running.len() as u64)
                })
            })
            .await
    }

    /// The person wants none of it: the project is planned as it stands. A project that is
    /// known already, or taken in, has nothing to skip.
    pub async fn skip(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        planned: bool,
    ) -> Result<Vec<ThreadId>, IntakeError> {
        let running = self.running(project).await?;
        self.command(ctx, project, move |conn, project, ts| {
            Box::pin(async move {
                let state = Self::standing_in(conn, &project, planned).await?.state;
                if state.settled() {
                    return Err(IntakeError::Invalid(
                        "there is nothing to skip: the project may be planned".into(),
                    ));
                }
                halt(conn, &project, None, &ts).await?;
                sqlx::query(
                    "INSERT INTO project_intake (project_id, state, started_at, updated_at)
                     VALUES (?1, 'skipped', ?2, ?2)
                     ON CONFLICT (project_id) DO UPDATE
                        SET state = 'skipped', why = NULL, updated_at = ?2",
                )
                .bind(project.as_str())
                .bind(&ts)
                .execute(&mut *conn)
                .await?;
                Ok(())
            })
        })
        .await?;
        Ok(running)
    }

    /// Keeps the Planner's report, which it may write again until the person has chosen.
    pub async fn keep_report(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        report: &IntakeReport,
    ) -> Result<(), IntakeError> {
        let report = serde_json::to_string(report)?;
        self.command(ctx, project, move |conn, project, ts| {
            Box::pin(async move {
                let state = Self::standing_in(conn, &project, false).await?.state;
                if !matches!(state, IntakeState::Report | IntakeState::Choice) {
                    return Err(IntakeError::Invalid(match state {
                        IntakeState::Reading | IntakeState::Stopped => {
                            "some areas are not read yet: the report comes when all are in".into()
                        }
                        _ => "there is no reading to report on".into(),
                    }));
                }
                let read = Self::areas_in(conn, &project).await?;
                if !read.iter().any(|area| area.state == ReadingState::Read) {
                    return Err(IntakeError::Invalid(
                        "no area could be read: intake_run with action start tries them again"
                            .into(),
                    ));
                }
                sqlx::query(
                    "UPDATE project_intake SET report_json = ?, updated_at = ?
                      WHERE project_id = ?",
                )
                .bind(report)
                .bind(&ts)
                .bind(project.as_str())
                .execute(&mut *conn)
                .await?;
                Ok(())
            })
        })
        .await
    }

    /// Records what the person chose.
    pub async fn choose(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        choice: IntakeChoice,
    ) -> Result<(), IntakeError> {
        self.command(ctx, project, move |conn, project, ts| {
            Box::pin(async move {
                let done = sqlx::query(
                    "UPDATE project_intake SET choice = ?, updated_at = ?
                      WHERE project_id = ? AND report_json IS NOT NULL",
                )
                .bind(choice.as_str())
                .bind(&ts)
                .bind(project.as_str())
                .execute(&mut *conn)
                .await?;
                if done.rows_affected() == 0 {
                    return Err(IntakeError::Invalid(
                        "there is no report to choose from yet".into(),
                    ));
                }
                Ok(())
            })
        })
        .await
    }

    /// One write under `ctx`: its replay answers as the first did, and the change is told.
    async fn command<W>(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        write: W,
    ) -> Result<(), IntakeError>
    where
        W: for<'c> FnOnce(&'c mut Tx, ProjectId, String) -> Written<'c> + Send + 'static,
    {
        let project = project.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let ts = Storage::now();
                    let own = project.as_str().to_string();
                    if CommandContext::classify(conn, &ctx, SCOPE, &own)
                        .await?
                        .is_some()
                    {
                        return Ok(());
                    }
                    Projects::require_live_in(conn, &project).await?;
                    write(conn, project.clone(), ts.clone()).await?;
                    let actor = Actor {
                        kind: ctx.principal_kind.clone(),
                        id: ctx.principal_id.clone(),
                    };
                    changed(conn, &project, actor, &ts).await?;
                    CommandContext::record_command(conn, &ctx, SCOPE, &own, "Intake", &own, &ts)
                        .await?;
                    Ok(())
                })
            })
            .await
    }
}

type Written<'c> = std::pin::Pin<Box<dyn Future<Output = Result<(), IntakeError>> + Send + 'c>>;

/// The reading stops: the areas in a reader's hands wait again, unless it had reported.
async fn halt(
    conn: &mut Tx,
    project: &ProjectId,
    why: Option<&str>,
    ts: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "UPDATE project_intake SET state = 'stopped', why = ?, updated_at = ?
          WHERE project_id = ? AND state = 'reading'",
    )
    .bind(why)
    .bind(ts)
    .bind(project.as_str())
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "UPDATE intake_area
            SET state = CASE WHEN report_json IS NULL THEN 'waiting' ELSE 'read' END,
                finished_at = CASE WHEN report_json IS NOT NULL THEN ? END
          WHERE project_id = ? AND state = 'reading'",
    )
    .bind(ts)
    .bind(project.as_str())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn changed(
    conn: &mut Tx,
    project: &ProjectId,
    actor: Actor,
    ts: &str,
) -> Result<(), StorageError> {
    let event = JournalEntry::new("IntakeChanged", actor)
        .with_project(project.as_str())
        .with_payload(serde_json::json!({}));
    JournalEntry::append_event(conn, event, ts).await?;
    Ok(())
}
