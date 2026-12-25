//! One job: the workspace rows and their states. SQL lives only in this folder.
mod moves;
mod settings;
mod without;

use std::sync::Arc;

use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_projects::{ProjectId, Projects};
use sqlx::Row;
use sqlx::sqlite::SqliteRow;

use crate::error::WorkspacesError;
use crate::git::Trust;
use crate::keep::WORKING;
use crate::line_ends::KeptEnds;
use crate::model::{
    BroughtIn, Deleted, Held, MadeReady, WorkOwner, Workspace, WorkspaceId, WorkspaceState, Writer,
};

pub(crate) use moves::{Move, MoveKind, MoveState, MoveStep};
pub(crate) use settings::ProjectColumn;

const COLUMNS: &str = "id, project_id, number, owner_kind, owner_key, repository, project_top, \
    prefix, top, branch, base, result, result_tree, state, reason_json, applied_commit, \
    accepted_over_json, taken_over_at, made_ready_json, brought_in_json, ended_as, \
    deleting_json, kept_ref, kept_files, kept_commits, created_at, updated_at";

/// Commands of one project share a scope: an id used for one is refused for another.
const PROJECT: &str = "Project";

#[derive(Clone)]
pub(crate) struct Store {
    storage: Arc<Storage>,
}

/// A workspace about to be made.
pub(crate) struct NewWorkspace<'a> {
    pub(crate) id: &'a WorkspaceId,
    pub(crate) project: &'a ProjectId,
    pub(crate) owner: &'a WorkOwner,
    pub(crate) stands_on: &'a [WorkspaceId],
    pub(crate) repository: &'a str,
    pub(crate) project_top: &'a str,
    pub(crate) prefix: &'a str,
    pub(crate) top: &'a str,
    pub(crate) branch: &'a str,
    pub(crate) base: &'a str,
}

/// The person's branch on its way into a work.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Bringing {
    pub(crate) brought: BroughtIn,
    /// The folders that were not there before: only these go when it is taken back.
    pub(crate) new_folders: Vec<String>,
    /// How the files it writes over ended their lines.
    #[serde(default)]
    pub(crate) line_ends: Vec<KeptEnds>,
}

/// The command identity a step keeps, so a start after a crash records it as the step would have.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeptCommand {
    id: String,
    kind: String,
    fingerprint: String,
}

impl KeptCommand {
    pub(crate) fn of(ctx: &CommandContext) -> Self {
        Self {
            id: ctx.command_id.clone(),
            kind: ctx.command_kind.clone(),
            fingerprint: ctx.request_fingerprint.clone(),
        }
    }

    pub(crate) fn context(&self) -> CommandContext {
        let mut ctx = CommandContext::user(self.id.clone(), &self.kind, serde_json::Value::Null);
        ctx.request_fingerprint = self.fingerprint.clone();
        ctx
    }
}

fn unreadable(what: &str) -> StorageError {
    StorageError::Unavailable(format!("a stored workspace has an unreadable {what}"))
}

impl Store {
    /// Where the person's answer about the programs of a project's folder is read.
    pub(crate) fn trust(&self, project: &ProjectId) -> Trust {
        Trust {
            storage: self.storage.clone(),
            project: project.clone(),
        }
    }

    pub(crate) fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }

    async fn read(conn: &mut Tx, row: SqliteRow) -> Result<Workspace, WorkspacesError> {
        let id = WorkspaceId::from_recorded(row.get("id"));
        let stands_on: Vec<String> = sqlx::query_scalar(
            "SELECT s.on_id FROM workspace_stands_on s JOIN workspace w ON w.id = s.on_id
              WHERE s.workspace_id = ? ORDER BY w.number",
        )
        .bind(id.as_str())
        .fetch_all(conn)
        .await?;
        let state: String = row.get("state");
        let (kind, key): (String, String) = (row.get("owner_kind"), row.get("owner_key"));
        let (top, prefix): (String, String) = (row.get("top"), row.get("prefix"));
        // Never ending in a separator, as `join("")` leaves it: an agent's program names its own
        // records of the work after this text, and Shadows finds them by it.
        let folder = match prefix.trim_end_matches('/') {
            "" => std::path::PathBuf::from(&top),
            inside => std::path::Path::new(&top).join(inside),
        };
        let state = WorkspaceState::parse(&state).ok_or_else(|| unreadable("state"))?;
        let reason: Option<String> = row.get("reason_json");
        let over: Option<String> = row.get("accepted_over_json");
        let ready: Option<String> = row.get("made_ready_json");
        let brought: Option<String> = row.get("brought_in_json");
        let ended: Option<String> = row.get("ended_as");
        Ok(Workspace {
            id,
            project_id: ProjectId::from_recorded(row.get("project_id")),
            number: row.get("number"),
            owner: WorkOwner::from_stored(&kind, &key).ok_or_else(|| unreadable("owner"))?,
            folder: folder.to_string_lossy().into_owned(),
            prefix,
            branch: row.get("branch"),
            base: row.get("base"),
            result: row.get("result"),
            result_tree: row.get("result_tree"),
            stands_on: stands_on
                .into_iter()
                .map(WorkspaceId::from_recorded)
                .collect(),
            state,
            reason: reason.map(|text| serde_json::from_str(&text)).transpose()?,
            applied_commit: row.get("applied_commit"),
            accepted_over: over.map(|text| serde_json::from_str(&text)).transpose()?,
            taken_over_at: row.get("taken_over_at"),
            made_ready: ready.map(|text| serde_json::from_str(&text)).transpose()?,
            brought_in: brought
                .map(|text| serde_json::from_str(&text))
                .transpose()?,
            ended_as: ended.as_deref().and_then(WorkspaceState::parse),
            deleted: (state == WorkspaceState::Deleted).then(|| Deleted {
                files: row.get("kept_files"),
                commits: row.get("kept_commits"),
                kept_ref: row.get("kept_ref"),
            }),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            top,
            repository: row.get("repository"),
            project_top: row.get("project_top"),
            deleting: row.get::<Option<String>, _>("deleting_json").is_some(),
        })
    }

    async fn select(&self, rest: &str, binds: &[&str]) -> Result<Vec<Workspace>, WorkspacesError> {
        let mut conn = self.storage.reader().begin().await?;
        let text = format!("SELECT {COLUMNS} FROM workspace {rest}");
        let mut query = sqlx::query(sqlx::AssertSqlSafe(text));
        for bind in binds {
            query = query.bind(*bind);
        }
        let mut found = Vec::new();
        for row in query.fetch_all(&mut *conn).await? {
            found.push(Self::read(&mut conn, row).await?);
        }
        Ok(found)
    }

    pub(crate) async fn get(&self, id: &WorkspaceId) -> Result<Workspace, WorkspacesError> {
        let found = self.select("WHERE id = ?", &[id.as_str()]).await?;
        let found = found.into_iter().next();
        found.ok_or_else(|| StorageError::NotFound("workspace").into())
    }

    /// The owner's workspaces, newest first.
    pub(crate) async fn of_owner(
        &self,
        owner: &WorkOwner,
    ) -> Result<Vec<Workspace>, WorkspacesError> {
        self.select(
            "WHERE owner_kind = ? AND owner_key = ? ORDER BY created_at DESC, number DESC",
            &[owner.kind(), &owner.key()],
        )
        .await
    }

    /// The works of every project that wait for the person: a result, and one that Shadows
    /// stopped half way, which carries its reason. Not one whose checks run now.
    pub(crate) async fn waiting(&self) -> Result<Vec<Workspace>, WorkspacesError> {
        let waits = "WHERE (state = 'ready' OR reason_json IS NOT NULL)
              AND COALESCE(json_extract(reason_json, '$.kind'), '') != 'checking'
              ORDER BY project_id, number";
        self.select(waits, &[]).await
    }

    /// The works whose checks an earlier daemon was running.
    pub(crate) async fn checking(&self) -> Result<Vec<Workspace>, WorkspacesError> {
        let checking = "WHERE json_extract(reason_json, '$.kind') = 'checking'
              ORDER BY project_id, number";
        self.select(checking, &[]).await
    }

    pub(crate) async fn of_project(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<Workspace>, WorkspacesError> {
        self.select("WHERE project_id = ? ORDER BY number", &[project.as_str()])
            .await
    }

    /// The works that stand directly on `id`, in the order they were made.
    pub(crate) async fn standing_on(
        &self,
        id: &WorkspaceId,
    ) -> Result<Vec<Workspace>, WorkspacesError> {
        self.select(
            "WHERE id IN (SELECT workspace_id FROM workspace_stands_on WHERE on_id = ?)
             ORDER BY number",
            &[id.as_str()],
        )
        .await
    }

    /// Rows with a step on their folder half done, in `repository`, or everywhere: it is being
    /// made, removed, or brought together with the person's branch, or a run has files out of it.
    pub(crate) async fn half_done(
        &self,
        repository: Option<&str>,
    ) -> Result<Vec<Workspace>, WorkspacesError> {
        let what = "(state = 'opening' OR bringing_in_json IS NOT NULL
              OR (deleting_json IS NOT NULL AND state != 'deleted')
              OR id IN (SELECT workspace_id FROM workspace_without))";
        match repository {
            Some(repository) => {
                self.select(
                    &format!("WHERE {what} AND repository = ? ORDER BY project_id, number"),
                    &[repository],
                )
                .await
            }
            None => {
                self.select(&format!("WHERE {what} ORDER BY project_id, number"), &[])
                    .await
            }
        }
    }

    /// The outcome of a command that already ran in `project`; refused when its id was used for
    /// another request.
    pub(crate) async fn replay(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
    ) -> Result<Option<String>, WorkspacesError> {
        let mut conn = self.storage.reader().begin().await?;
        Ok(CommandContext::classify(&mut conn, ctx, PROJECT, project.as_str()).await?)
    }

    async fn record(
        conn: &mut Tx,
        ctx: &CommandContext,
        project: &str,
        outcome: &str,
    ) -> Result<(), StorageError> {
        let now = Storage::now();
        CommandContext::record_command(conn, ctx, PROJECT, project, "Workspace", outcome, &now)
            .await
    }

    /// Tells the project's readers that a work changed. Only its id and state are told.
    async fn tell(conn: &mut Tx, id: &WorkspaceId) -> Result<(), StorageError> {
        let row = sqlx::query("SELECT project_id, state FROM workspace WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&mut *conn)
            .await?;
        let Some(row) = row else { return Ok(()) };
        let (project, state): (String, String) = (row.get(0), row.get(1));
        let event = JournalEntry::new("WorkspaceChanged", Actor::system())
            .with_project(&project)
            .with_payload(serde_json::json!({ "workspace_id": id, "state": state }));
        JournalEntry::append_event(conn, event, &Storage::now()).await?;
        Ok(())
    }

    pub(crate) async fn insert(&self, new: NewWorkspace<'_>) -> Result<(), WorkspacesError> {
        let id = new.id.clone();
        let project = new.project.clone();
        let stands_on = new.stands_on.to_vec();
        let texts = [
            new.owner.kind().to_string(),
            new.owner.key(),
            new.repository.to_string(),
            new.project_top.to_string(),
            new.prefix.to_string(),
            new.top.to_string(),
            new.branch.to_string(),
            new.base.to_string(),
        ];
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    Projects::require_live_in(conn, &project).await?;
                    let now = Storage::now();
                    let number: i64 = sqlx::query_scalar(
                        "SELECT COALESCE(MAX(number), 0) + 1 FROM workspace WHERE project_id = ?",
                    )
                    .bind(project.as_str())
                    .fetch_one(&mut *conn)
                    .await?;
                    let mut query = sqlx::query(
                        "INSERT INTO workspace (id, project_id, number, owner_kind, owner_key,
                           repository, project_top, prefix, top, branch, base, state,
                           created_at, updated_at)
                         VALUES (?,?,?,?,?,?,?,?,?,?,?,'opening',?,?)",
                    )
                    .bind(id.as_str())
                    .bind(project.as_str())
                    .bind(number);
                    for text in texts {
                        query = query.bind(text);
                    }
                    query.bind(&now).bind(&now).execute(&mut *conn).await?;
                    for on in &stands_on {
                        sqlx::query(
                            "INSERT OR IGNORE INTO workspace_stands_on (workspace_id, on_id)
                             VALUES (?,?)",
                        )
                        .bind(id.as_str())
                        .bind(on.as_str())
                        .execute(&mut *conn)
                        .await?;
                    }
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// Forgets a workspace that never opened.
    pub(crate) async fn forget(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("DELETE FROM workspace WHERE id = ? AND state = 'opening'")
                        .bind(id.as_str())
                        .execute(conn)
                        .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// Moves one work from a state in `from` to `to`, with the reason it waits. Refused when it
    /// is in another state, or a step on its folder is half done.
    pub(crate) async fn shift(
        &self,
        id: &WorkspaceId,
        from: &'static [WorkspaceState],
        to: WorkspaceState,
        result: Option<(String, String)>,
        reason: Option<Held>,
    ) -> Result<(), WorkspacesError> {
        let id = id.clone();
        let reason = reason.map(|r| serde_json::to_string(&r)).transpose()?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    Self::shift_in(conn, &id, from, to, reason).await?;
                    if let Some((commit, tree)) = result {
                        sqlx::query(
                            "UPDATE workspace SET result = ?, result_tree = ? WHERE id = ?",
                        )
                        .bind(commit)
                        .bind(tree)
                        .bind(id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    }
                    Ok(Self::tell(conn, &id).await?)
                })
            })
            .await
    }

    /// Writes why a work's step is half done; the state stays what the step made it.
    pub(crate) async fn say(&self, id: &WorkspaceId, reason: &Held) -> Result<(), WorkspacesError> {
        let (id, reason) = (id.clone(), serde_json::to_string(reason)?);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace SET reason_json = ?, updated_at = ? WHERE id = ?",
                    )
                    .bind(reason)
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Ok(Self::tell(conn, &id).await?)
                })
            })
            .await
    }

    async fn shift_in(
        conn: &mut Tx,
        id: &WorkspaceId,
        from: &[WorkspaceState],
        to: WorkspaceState,
        reason_json: Option<String>,
    ) -> Result<(), WorkspacesError> {
        let half = "deleting_json IS NOT NULL OR bringing_in_json IS NOT NULL";
        let text = format!("SELECT state, {half} FROM workspace WHERE id = ?");
        let row = sqlx::query(sqlx::AssertSqlSafe(text))
            .bind(id.as_str())
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(StorageError::NotFound("workspace"))?;
        let found: String = row.get(0);
        let found = WorkspaceState::parse(&found).ok_or_else(|| unreadable("state"))?;
        if !from.contains(&found) || row.get::<bool, _>(1) {
            let wanted = to.as_str();
            return Err(WorkspacesError::WrongState { found, wanted });
        }
        sqlx::query("UPDATE workspace SET state = ?, reason_json = ?, updated_at = ? WHERE id = ?")
            .bind(to.as_str())
            .bind(reason_json)
            .bind(Storage::now())
            .bind(id.as_str())
            .execute(&mut *conn)
            .await?;
        Ok(())
    }

    /// Opens a work again without its result, for one command.
    pub(crate) async fn send_back(
        &self,
        ctx: &CommandContext,
        work: &Workspace,
    ) -> Result<(), WorkspacesError> {
        let (ctx, id, project) = (ctx.clone(), work.id.clone(), work.project_id.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let project = project.as_str();
                    let done = CommandContext::classify(conn, &ctx, PROJECT, project).await?;
                    if done.is_some() {
                        return Ok(());
                    }
                    Self::open_again_in(conn, &id).await?;
                    Self::tell(conn, &id).await?;
                    Ok(Self::record(conn, &ctx, project, id.as_str()).await?)
                })
            })
            .await
    }

    /// Written before the work's folder changes: the person's branch is on its way into it.
    pub(crate) async fn begin_bring_in(
        &self,
        id: &WorkspaceId,
        bringing: &Bringing,
    ) -> Result<(), WorkspacesError> {
        self.set_bringing_in(id, Some(serde_json::to_string(bringing)?))
            .await
    }

    /// The work's folder is as it was before.
    pub(crate) async fn drop_bring_in(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        self.set_bringing_in(id, None).await
    }

    async fn set_bringing_in(
        &self,
        id: &WorkspaceId,
        text: Option<String>,
    ) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE workspace SET bringing_in_json = ? WHERE id = ?")
                        .bind(text)
                        .bind(id.as_str())
                        .execute(conn)
                        .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// Nobody has to settle the two versions any more.
    pub(crate) async fn settle_both(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace SET brought_in_json =
                           json_set(brought_in_json, '$.settled', json('true')) WHERE id = ?",
                    )
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Ok(Self::tell(conn, &id).await?)
                })
            })
            .await
    }

    pub(crate) async fn bringing_in(
        &self,
        id: &WorkspaceId,
    ) -> Result<Option<Bringing>, WorkspacesError> {
        let text: Option<String> =
            sqlx::query_scalar("SELECT bringing_in_json FROM workspace WHERE id = ?")
                .bind(id.as_str())
                .fetch_one(self.storage.reader())
                .await?;
        Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
    }

    /// The work's branch holds both versions: it begins at the person's commit since, and what
    /// it had as its result no longer is one.
    pub(crate) async fn finish_bring_in(
        &self,
        id: &WorkspaceId,
        brought: &BroughtIn,
    ) -> Result<(), WorkspacesError> {
        let (id, base) = (id.clone(), brought.theirs.clone());
        let brought = serde_json::to_string(brought)?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace SET base = ?, brought_in_json = ?,
                           bringing_in_json = NULL WHERE id = ?",
                    )
                    .bind(base)
                    .bind(brought)
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Self::open_again_in(conn, &id).await?;
                    Ok(Self::tell(conn, &id).await?)
                })
            })
            .await
    }

    /// The work goes on: it has no result, whoever made the last one.
    async fn open_again_in(conn: &mut Tx, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        Self::shift_in(conn, id, WORKING, WorkspaceState::Open, None).await?;
        sqlx::query(
            "UPDATE workspace SET result = NULL, result_tree = NULL, made_ready_json = NULL
              WHERE id = ?",
        )
        .bind(id.as_str())
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Opens a work again in the person's hands, for one command.
    pub(crate) async fn take_over(
        &self,
        ctx: &CommandContext,
        work: &Workspace,
    ) -> Result<(), WorkspacesError> {
        let (ctx, work) = (ctx.clone(), work.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let project = work.project_id.as_str();
                    let done = CommandContext::classify(conn, &ctx, PROJECT, project).await?;
                    if done.is_some() {
                        return Ok(());
                    }
                    Self::open_again_in(conn, &work.id).await?;
                    sqlx::query("UPDATE workspace SET taken_over_at = ? WHERE id = ?")
                        .bind(Storage::now())
                        .bind(work.id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    Self::tell(conn, &work.id).await?;
                    Ok(Self::record(conn, &ctx, project, work.id.as_str()).await?)
                })
            })
            .await
    }

    /// An agent goes on in the work: it is in the person's hands no more.
    pub(crate) async fn hand_on(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE workspace SET taken_over_at = NULL WHERE id = ?")
                        .bind(id.as_str())
                        .execute(&mut *conn)
                        .await?;
                    Ok(Self::tell(conn, &id).await?)
                })
            })
            .await
    }

    /// The person's own result of a work they took over, for one command, whose answer is kept
    /// for a repeat.
    pub(crate) async fn make_ready(
        &self,
        ctx: &CommandContext,
        work: &Workspace,
        (commit, tree): (String, String),
        words: String,
        not_taken: &[String],
    ) -> Result<(), WorkspacesError> {
        let (ctx, work) = (ctx.clone(), work.clone());
        let at = Storage::now();
        let ready = serde_json::to_string(&MadeReady { words, at })?;
        let answer = serde_json::to_string(not_taken)?;
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let project = work.project_id.as_str();
                    let done = CommandContext::classify(conn, &ctx, PROJECT, project).await?;
                    if done.is_some() {
                        return Ok(());
                    }
                    let from = &[WorkspaceState::Open];
                    Self::shift_in(conn, &work.id, from, WorkspaceState::Ready, None).await?;
                    sqlx::query(
                        "UPDATE workspace SET result = ?, result_tree = ?, made_ready_json = ?
                          WHERE id = ?",
                    )
                    .bind(commit)
                    .bind(tree)
                    .bind(ready)
                    .bind(work.id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Self::tell(conn, &work.id).await?;
                    Ok(Self::record(conn, &ctx, project, &answer).await?)
                })
            })
            .await
    }

    /// Rejects every work of `works` in one step, for one command.
    pub(crate) async fn reject(
        &self,
        ctx: &CommandContext,
        project: &ProjectId,
        works: Vec<WorkspaceId>,
    ) -> Result<(), WorkspacesError> {
        let (ctx, project) = (ctx.clone(), project.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for id in &works {
                        let to = WorkspaceState::Rejected;
                        Self::shift_in(conn, id, WORKING, to, None).await?;
                        Self::tell(conn, id).await?;
                    }
                    let outcome = serde_json::to_string(&works)?;
                    Ok(Self::record(conn, &ctx, project.as_str(), &outcome).await?)
                })
            })
            .await
    }

    /// Records who wrote each of `commits`; a commit already recorded keeps its writer.
    pub(crate) async fn wrote(
        &self,
        id: &WorkspaceId,
        commits: Vec<(String, Writer)>,
    ) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    for (commit, writer) in commits {
                        let (kind, name) = match writer {
                            Writer::Agent { name } => ("agent", Some(name)),
                            Writer::Person => ("person", None),
                            Writer::Unknown => continue,
                        };
                        sqlx::query(
                            "INSERT OR IGNORE INTO workspace_commit
                               (workspace_id, commit_sha, writer, name) VALUES (?,?,?,?)",
                        )
                        .bind(id.as_str())
                        .bind(commit)
                        .bind(kind)
                        .bind(name)
                        .execute(&mut *conn)
                        .await?;
                    }
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    pub(crate) async fn writers(
        &self,
        id: &WorkspaceId,
    ) -> Result<std::collections::HashMap<String, Writer>, WorkspacesError> {
        let rows = sqlx::query(
            "SELECT commit_sha, writer, name FROM workspace_commit
              WHERE workspace_id = ? ORDER BY commit_sha",
        )
        .bind(id.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let writer: String = row.get("writer");
                let writer = match writer.as_str() {
                    "agent" => Writer::Agent {
                        name: row.get::<Option<String>, _>("name").unwrap_or_default(),
                    },
                    _ => Writer::Person,
                };
                (row.get("commit_sha"), writer)
            })
            .collect())
    }

    /// Writes down that the person asked to delete it, before anything is done.
    pub(crate) async fn begin_delete(
        &self,
        id: &WorkspaceId,
        ctx: &CommandContext,
    ) -> Result<(), WorkspacesError> {
        let text = serde_json::to_string(&KeptCommand::of(ctx))?;
        self.set_deleting(id, Some(text)).await
    }

    pub(crate) async fn stop_delete(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        self.set_deleting(id, None).await
    }

    async fn set_deleting(
        &self,
        id: &WorkspaceId,
        text: Option<String>,
    ) -> Result<(), WorkspacesError> {
        let id = id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query("UPDATE workspace SET deleting_json = ? WHERE id = ?")
                        .bind(text)
                        .bind(id.as_str())
                        .execute(conn)
                        .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    pub(crate) async fn deleting(
        &self,
        id: &WorkspaceId,
    ) -> Result<Option<KeptCommand>, WorkspacesError> {
        let text: Option<String> =
            sqlx::query_scalar("SELECT deleting_json FROM workspace WHERE id = ?")
                .bind(id.as_str())
                .fetch_one(self.storage.reader())
                .await?;
        Ok(text.map(|text| serde_json::from_str(&text)).transpose()?)
    }

    /// Where the work is kept, written before its folder goes.
    pub(crate) async fn kept(
        &self,
        id: &WorkspaceId,
        kept: &Deleted,
    ) -> Result<(), WorkspacesError> {
        let (id, kept) = (id.clone(), kept.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace SET kept_ref = ?, kept_files = ?, kept_commits = ?
                          WHERE id = ?",
                    )
                    .bind(&kept.kept_ref)
                    .bind(kept.files)
                    .bind(kept.commits)
                    .bind(id.as_str())
                    .execute(conn)
                    .await?;
                    Ok::<_, WorkspacesError>(())
                })
            })
            .await
    }

    /// The folder is gone: the row says deleted and the command that asked is recorded.
    pub(crate) async fn finish_delete(
        &self,
        work: &Workspace,
        ctx: &CommandContext,
    ) -> Result<(), WorkspacesError> {
        let (id, project, ctx) = (work.id.clone(), work.project_id.clone(), ctx.clone());
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE workspace SET ended_as = state, state = 'deleted',
                           deleting_json = NULL, reason_json = NULL, updated_at = ?
                          WHERE id = ?",
                    )
                    .bind(Storage::now())
                    .bind(id.as_str())
                    .execute(&mut *conn)
                    .await?;
                    Self::record(conn, &ctx, project.as_str(), id.as_str()).await?;
                    Ok(Self::tell(conn, &id).await?)
                })
            })
            .await
    }
}
