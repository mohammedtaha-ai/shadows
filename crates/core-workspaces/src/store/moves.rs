//! One job: the rows of one move of the person's branch, an apply or an undo.
use core_db::{CommandContext, Storage, StorageError};
use core_projects::ProjectId;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;

use super::{KeptCommand, Store, unreadable};
use crate::error::WorkspacesError;
use crate::line_ends::KeptEnds;
use crate::model::{AcceptedOver, Held, PreparedId, WorkspaceId, WorkspaceState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveKind {
    Apply,
    Undo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveState {
    Prepared,
    Applying,
    Applied,
    Dropped,
}

impl MoveState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Prepared => "prepared",
            Self::Applying => "applying",
            Self::Applied => "applied",
            Self::Dropped => "dropped",
        }
    }
}

/// One work a move brings, or takes back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MoveStep {
    pub(crate) work: WorkspaceId,
    /// The work's result when this was prepared.
    pub(crate) result: String,
    /// The commit that brings it; none when the branch had it already.
    pub(crate) commit: Option<String>,
    /// Its checks did not pass, and the person takes it all the same.
    #[serde(default)]
    pub(crate) over: Option<AcceptedOver>,
}

#[derive(Debug, Clone)]
pub(crate) struct Move {
    pub(crate) id: PreparedId,
    pub(crate) project_id: ProjectId,
    pub(crate) kind: MoveKind,
    pub(crate) repository: String,
    pub(crate) project_top: String,
    pub(crate) branch: String,
    pub(crate) head: String,
    pub(crate) commit: String,
    pub(crate) tree: String,
    pub(crate) steps: Vec<MoveStep>,
    pub(crate) new_folders: Vec<String>,
    /// How the files it writes over or removes ended their lines, where Git ends them otherwise.
    pub(crate) line_ends: Vec<KeptEnds>,
    pub(crate) folder: Option<String>,
    pub(crate) command: Option<KeptCommand>,
    pub(crate) state: MoveState,
}

const COLUMNS: &str = "id, project_id, kind, repository, project_top, branch, head, commit_sha, \
    tree, steps_json, new_folders_json, line_ends_json, folder, command_json, state";

impl Move {
    fn read(row: SqliteRow) -> Result<Self, WorkspacesError> {
        let text = |name: &str| row.get::<String, _>(name);
        let command: Option<String> = row.get("command_json");
        Ok(Self {
            id: PreparedId::from_recorded(text("id")),
            project_id: ProjectId::from_recorded(text("project_id")),
            kind: match text("kind").as_str() {
                "undo" => MoveKind::Undo,
                _ => MoveKind::Apply,
            },
            repository: text("repository"),
            project_top: text("project_top"),
            branch: text("branch"),
            head: text("head"),
            commit: text("commit_sha"),
            tree: text("tree"),
            steps: serde_json::from_str(&text("steps_json"))?,
            new_folders: serde_json::from_str(&text("new_folders_json"))?,
            line_ends: (row.get::<Option<String>, _>("line_ends_json"))
                .map_or(Ok(Vec::new()), |text| serde_json::from_str(&text))?,
            folder: row.get("folder"),
            command: command.map(|c| serde_json::from_str(&c)).transpose()?,
            state: match text("state").as_str() {
                "prepared" => MoveState::Prepared,
                "applying" => MoveState::Applying,
                "applied" => MoveState::Applied,
                "dropped" => MoveState::Dropped,
                _ => return Err(unreadable("move").into()),
            },
        })
    }

    pub(crate) fn works(&self) -> Vec<WorkspaceId> {
        self.steps.iter().map(|step| step.work.clone()).collect()
    }
}

impl Store {
    pub(crate) async fn get_move(&self, id: &PreparedId) -> Result<Move, WorkspacesError> {
        let text = format!("SELECT {COLUMNS} FROM workspace_move WHERE id = ?");
        let row = sqlx::query(sqlx::AssertSqlSafe(text))
            .bind(id.as_str())
            .fetch_optional(self.storage.reader())
            .await?;
        Move::read(row.ok_or(StorageError::NotFound("prepared result"))?)
    }

    /// What was noted of the line ends when the result of `work` was last applied.
    pub(crate) async fn ends_at_apply(
        &self,
        work: &WorkspaceId,
    ) -> Result<Vec<KeptEnds>, WorkspacesError> {
        let text: Option<Option<String>> = sqlx::query_scalar(
            "SELECT line_ends_json FROM workspace_move
              WHERE kind = 'apply' AND state = 'applied' AND EXISTS (
                SELECT 1 FROM json_each(steps_json) WHERE json_extract(value, '$.work') = ?)
              ORDER BY updated_at DESC, id DESC LIMIT 1",
        )
        .bind(work.as_str())
        .fetch_optional(self.storage.reader())
        .await?;
        let text = text.flatten();
        Ok(text.map_or(Ok(Vec::new()), |text| serde_json::from_str(&text))?)
    }

    /// Moves Git may have left half way, in `repository` or everywhere, oldest first.
    pub(crate) async fn applying(
        &self,
        repository: Option<&str>,
    ) -> Result<Vec<Move>, WorkspacesError> {
        let here = "(? IS NULL OR repository = ?)";
        let text = format!(
            "SELECT {COLUMNS} FROM workspace_move WHERE state = 'applying' AND {here}
              ORDER BY created_at, id"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(text))
            .bind(repository)
            .bind(repository)
            .fetch_all(self.storage.reader())
            .await?;
        rows.into_iter().map(Move::read).collect()
    }

    /// Prepared results nobody will apply any more after a start, and the folders of others.
    pub(crate) async fn left_prepared(&self) -> Result<Vec<Move>, WorkspacesError> {
        let text = format!(
            "SELECT {COLUMNS} FROM workspace_move
              WHERE state = 'prepared' OR (folder IS NOT NULL AND state != 'applying')
              ORDER BY created_at, id"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(text))
            .fetch_all(self.storage.reader())
            .await?;
        rows.into_iter().map(Move::read).collect()
    }

    pub(crate) async fn insert_move(&self, new: &Move) -> Result<(), WorkspacesError> {
        let new = new.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let now = Storage::now();
                    sqlx::query(
                        "INSERT INTO workspace_move (id, project_id, kind, repository,
                           project_top, branch, head, commit_sha, tree, steps_json, state,
                           created_at, updated_at)
                         VALUES (?,?,?,?,?,?,?,?,?,?,'prepared',?,?)",
                    )
                    .bind(new.id.as_str())
                    .bind(new.project_id.as_str())
                    .bind(match new.kind {
                        MoveKind::Apply => "apply",
                        MoveKind::Undo => "undo",
                    })
                    .bind(&new.repository)
                    .bind(&new.project_top)
                    .bind(&new.branch)
                    .bind(&new.head)
                    .bind(&new.commit)
                    .bind(&new.tree)
                    .bind(serde_json::to_string(&new.steps)?)
                    .bind(&now)
                    .bind(&now)
                    .execute(conn)
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    pub(crate) async fn set_move_folder(
        &self,
        id: &PreparedId,
        folder: Option<&str>,
    ) -> Result<(), WorkspacesError> {
        let (id, folder) = (id.clone(), folder.map(str::to_string));
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace_move SET folder = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(folder)
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(conn)
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// The move's last commit was made again, with the person's word in it.
    pub(crate) async fn sign_move(&self, signed: &Move) -> Result<(), WorkspacesError> {
        let signed = signed.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace_move SET commit_sha = ?, steps_json = ?, updated_at = ?
                          WHERE id = ? AND state = 'prepared'",
                    )
                    .bind(&signed.commit)
                    .bind(serde_json::to_string(&signed.steps)?)
                    .bind(Storage::now())
                    .bind(signed.id.as_str())
                    .execute(conn)
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// Nobody will apply it. One that was applied stays so.
    pub(crate) async fn drop_move(&self, id: &PreparedId) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace_move SET state = 'dropped', updated_at = ?
                          WHERE id = ? AND state = 'prepared'",
                    )
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(conn)
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// Written before Git runs: the move and its works are applying. A work that is not the one
    /// that was prepared any more refuses the whole move.
    pub(crate) async fn begin_move(
        &self,
        moving: &Move,
        ctx: &CommandContext,
        new_folders: &[String],
        line_ends: &[KeptEnds],
    ) -> Result<(), WorkspacesError> {
        let (moving, now) = (moving.clone(), Storage::now());
        let command = serde_json::to_string(&KeptCommand::of(ctx))?;
        let folders = serde_json::to_string(new_folders)?;
        let ends = (!line_ends.is_empty()).then(|| serde_json::to_string(line_ends));
        let ends = ends.transpose()?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for step in &moving.steps {
                        let result: Option<Option<String>> =
                            sqlx::query_scalar("SELECT result FROM workspace WHERE id = ?")
                                .bind(step.work.as_str())
                                .fetch_optional(&mut *conn)
                                .await?;
                        if moving.kind == MoveKind::Undo {
                            continue;
                        }
                        if result.flatten().as_deref() != Some(step.result.as_str()) {
                            let why = "a work it takes has another result".to_string();
                            return Err(WorkspacesError::PrepareAgain(why));
                        }
                        let from = [WorkspaceState::Ready];
                        let to = WorkspaceState::Applying;
                        Self::shift_in(conn, &step.work, &from, to, None).await?;
                        Self::tell(conn, &step.work).await?;
                    }
                    let changed = sqlx::query(
                        "UPDATE workspace_move SET state = 'applying', command_json = ?,
                           new_folders_json = ?, line_ends_json = ?, updated_at = ?
                          WHERE id = ? AND state = 'prepared'",
                    )
                    .bind(command)
                    .bind(folders)
                    .bind(ends)
                    .bind(now)
                    .bind(moving.id.as_str())
                    .execute(conn)
                    .await?;
                    if changed.rows_affected() == 0 {
                        let why = "it was dropped".to_string();
                        return Err(WorkspacesError::PrepareAgain(why));
                    }
                    Ok(())
                })
            })
            .await
    }

    /// The branch holds the move: its works are applied, or undone, and the command is recorded.
    pub(crate) async fn finish_move(
        &self,
        moving: &Move,
        ctx: &CommandContext,
    ) -> Result<(), WorkspacesError> {
        let (moving, ctx, now) = (moving.clone(), ctx.clone(), Storage::now());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for step in &moving.steps {
                        let (state, commit) = match moving.kind {
                            MoveKind::Apply => (WorkspaceState::Applied, step.commit.clone()),
                            MoveKind::Undo => (WorkspaceState::Undone, None),
                        };
                        let over = step.over.as_ref().map(serde_json::to_string).transpose()?;
                        // A deleted one stays deleted: only its commit left the branch. That it
                        // was accepted over a check stays said, also once it is undone.
                        sqlx::query(
                            "UPDATE workspace SET
                               ended_as = CASE state WHEN 'deleted' THEN ? END,
                               state = CASE state WHEN 'deleted' THEN state ELSE ? END,
                               reason_json = NULL, applied_commit = ?,
                               accepted_over_json = COALESCE(?, accepted_over_json),
                               updated_at = ?
                              WHERE id = ?",
                        )
                        .bind(state.as_str())
                        .bind(state.as_str())
                        .bind(commit)
                        .bind(over)
                        .bind(&now)
                        .bind(step.work.as_str())
                        .execute(&mut *conn)
                        .await?;
                        Self::tell(conn, &step.work).await?;
                    }
                    Self::set_move_state(conn, &moving.id, MoveState::Applied).await?;
                    let (project, id) = (moving.project_id.as_str(), moving.id.as_str());
                    Ok(Self::record(conn, &ctx, project, id).await?)
                })
            })
            .await
    }

    /// The branch did not move. The works of an apply wait again, with the reason, and it can be
    /// tried again as it was prepared. An undo changed nothing of its work; it is made anew.
    pub(crate) async fn take_back_move(
        &self,
        moving: &Move,
        reason: &Held,
    ) -> Result<(), WorkspacesError> {
        let (moving, now) = (moving.clone(), Storage::now());
        let reason = serde_json::to_string(reason)?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for step in &moving.steps {
                        // The work of an undo is as it was: what a start wrote on it is over.
                        sqlx::query(
                            "UPDATE workspace SET
                               reason_json = CASE state WHEN 'applying' THEN ? END,
                               state = CASE state WHEN 'applying' THEN 'ready' ELSE state END,
                               updated_at = ? WHERE id = ?",
                        )
                        .bind(&reason)
                        .bind(&now)
                        .bind(step.work.as_str())
                        .execute(&mut *conn)
                        .await?;
                        Self::tell(conn, &step.work).await?;
                    }
                    let state = match moving.kind {
                        MoveKind::Apply => MoveState::Prepared,
                        MoveKind::Undo => MoveState::Dropped,
                    };
                    Ok(Self::set_move_state(conn, &moving.id, state).await?)
                })
            })
            .await
    }

    async fn set_move_state(
        conn: &mut core_db::Tx,
        id: &PreparedId,
        state: MoveState,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE workspace_move SET state = ?, updated_at = ? WHERE id = ?")
            .bind(state.as_str())
            .bind(Storage::now())
            .bind(id.as_str())
            .execute(conn)
            .await?;
        Ok(())
    }
}
