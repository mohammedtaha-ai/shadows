//! One job: the planning thread row — creating it, the harness it runs on,
//! the session its turns continue. Its entries are `entry.rs`.

use sqlx::SqliteConnection;

#[cfg(feature = "test-support")]
use crate::TurnContext;
use crate::model::{CreatedTitle, PlanningThread, ThreadId, ThreadKind};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError};
use core_projects::ProjectId;

impl super::ThreadsStore {
    pub(in super::super) async fn harness_session_id(
        &self,
        thread: &ThreadId,
    ) -> Result<Option<String>, StorageError> {
        sqlx::query_scalar("SELECT harness_session_id FROM planning_thread WHERE id=?")
            .bind(thread.as_str())
            .fetch_optional(self.storage.reader())
            .await?
            .ok_or(StorageError::NotFound("planning_thread"))
    }

    /// `harness` is the thread's CLI; the caller checks it is one
    /// Shadows knows.
    pub(in super::super) async fn create_planning_thread(
        &self,
        ctx: &CommandContext,
        project_id: &ProjectId,
        title: &str,
        harness: &str,
        profile: Option<&str>,
    ) -> Result<PlanningThread, crate::ThreadsError> {
        let (ctx, project_id, title, harness, ts) = (
            ctx.clone(),
            project_id.clone(),
            title.to_string(),
            harness.to_string(),
            Storage::now(),
        );
        let profile = profile.map(str::to_owned);
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let scope_key = project_id.as_str().to_string();
                    if let Some(id) =
                        CommandContext::classify(conn, &ctx, "Project", &scope_key).await?
                    {
                        return Ok(super::ThreadsStore::load_thread(
                            conn,
                            &ThreadId::from_stored(id),
                        )
                        .await?);
                    }
                    if let Some(profile) = &profile {
                        core_agents::Agents::require_live_in(conn, profile).await?;
                    }
                    let actor = Actor::user(&ctx.principal_id);
                    let id = Self::insert_thread(
                        conn,
                        &project_id,
                        &title,
                        CreatedTitle::Client,
                        &harness,
                        actor,
                        &ts,
                    )
                    .await?;
                    sqlx::query("UPDATE planning_thread SET profile=? WHERE id=?")
                        .bind(&profile)
                        .bind(id.as_str())
                        .execute(&mut *conn)
                        .await
                        .map_err(StorageError::from)?;
                    CommandContext::record_command(
                        conn,
                        &ctx,
                        "Project",
                        &scope_key,
                        "PlanningThread",
                        id.as_str(),
                        &ts,
                    )
                    .await?;
                    Ok(super::ThreadsStore::load_thread(conn, &id).await?)
                })
            })
            .await
    }

    /// `NotFound` when the thread does not exist, so a turn on an unknown
    /// thread is refused before an operation is created for it.
    #[cfg(feature = "test-support")]
    pub(in super::super) async fn turn_context(
        &self,
        thread_id: &ThreadId,
    ) -> Result<TurnContext, StorageError> {
        let mut conn = self.storage.reader().begin().await?;
        crate::Threads::turn_context_in(&mut conn, thread_id).await
    }

    /// Records the harness session this thread's later turns resume. Written
    /// once: when two first turns race, the first to reach its turn-end wins
    /// and the other's session is left unrecorded rather than replacing a
    /// session a later turn may already have resumed. Returns whether it was
    /// recorded.
    ///
    /// Internal write, like `append_thread_entry`: no CommandRecord, and no
    /// journal event — a harness session id is the harness's continuity, not
    /// something a client renders or replays.
    #[cfg(feature = "test-support")]
    pub(in super::super) async fn record_harness_session(
        &self,
        thread_id: &ThreadId,
        session_id: &str,
    ) -> Result<bool, StorageError> {
        let (thread_id, session_id) = (thread_id.clone(), session_id.to_string());
        self.storage
            .write_txn(move |conn| {
                Box::pin(async move {
                    crate::Threads::record_harness_session_in(conn, &thread_id, &session_id).await
                })
            })
            .await
    }

    pub(in super::super) async fn list_threads_for_project(
        &self,
        project_id: &ProjectId,
    ) -> Result<Vec<PlanningThread>, StorageError> {
        // Journal sequence records reply arrival even when timestamp text has
        // varying precision. A call is activity too; other entries must not promote
        // a conversation.
        let rows: Vec<ThreadRow> = sqlx::query_as(
            "SELECT t.id, t.project_id, t.title, t.status, t.created_at, t.harness_kind,
                    t.forked_from_thread, t.removed_at, t.profile, t.kind,
                    t.design_parent_thread_id, t.design_offer_id,t.agent_role,t.scope_revision,
                    COALESCE((SELECT screens_json FROM design_session_offer
                              WHERE id=t.design_offer_id),t.design_targets) AS targets
               FROM planning_thread t
               LEFT JOIN durable_event e
                 ON e.thread_id = t.id AND e.kind = 'PlanningThreadCreated'
              WHERE t.project_id = ? AND t.removed_at IS NULL AND t.hidden = 0
                AND t.kind = 'planning'
              ORDER BY (
                  SELECT MAX(reply.seq) FROM durable_event reply
                   WHERE reply.thread_id = t.id AND reply.kind = 'ThreadEntryAppended'
                     AND json_extract(reply.payload_json, '$.kind')
                         IN ('AgentMessage', 'Spoken')
              ) DESC, e.seq DESC, t.id",
        )
        .bind(project_id.as_str())
        .fetch_all(self.storage.reader())
        .await?;
        rows.into_iter().map(Self::into_thread).collect()
    }
}

impl super::ThreadsStore {
    /// Creates an open thread in `project_id`, named by `named_by`, and
    /// journals `PlanningThreadCreated` by `actor`, inside the caller's
    /// transaction. `NotFound`, not the foreign key's constraint failure: a
    /// thread asked for under a project that does not exist names something
    /// missing, not a conflict with what is stored.
    pub(super) async fn insert_thread(
        conn: &mut SqliteConnection,
        project_id: &ProjectId,
        title: &str,
        named_by: CreatedTitle,
        harness: &str,
        actor: Actor,
        ts: &str,
    ) -> Result<ThreadId, StorageError> {
        core_projects::Projects::require_live_in(conn, project_id).await?;
        let id = ThreadId::generate();
        sqlx::query(
            "INSERT INTO planning_thread
           (id, project_id, title, title_source, status, next_entry_ordinal, harness_kind,
            created_at)
         VALUES (?,?,?,?, 'Open', 1, ?, ?)",
        )
        .bind(id.as_str())
        .bind(project_id.as_str())
        .bind(title)
        .bind(named_by.as_str())
        .bind(harness)
        .bind(ts)
        .execute(&mut *conn)
        .await?;
        JournalEntry::append_event(
            conn,
            core_db::JournalEntry::new("PlanningThreadCreated", actor)
                .with_project(project_id.as_str())
                .with_thread(id.as_str())
                .with_payload(serde_json::json!({ "title": title, "harness": harness })),
            ts,
        )
        .await?;
        Ok(id)
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct ThreadRow {
    id: String,
    project_id: String,
    title: String,
    status: String,
    created_at: String,
    harness_kind: String,
    forked_from_thread: Option<String>,
    removed_at: Option<String>,
    profile: Option<String>,
    kind: String,
    design_parent_thread_id: Option<String>,
    design_offer_id: Option<String>,
    agent_role: Option<String>,
    scope_revision: Option<i64>,
    targets: String,
}

impl super::ThreadsStore {
    pub(super) fn into_thread(r: ThreadRow) -> Result<PlanningThread, StorageError> {
        let design_origin = match r.agent_role.as_deref() {
            Some("ui_ux") if r.design_offer_id.is_some() => Some(crate::DesignOrigin::Linked),
            Some("ui_ux") => Some(crate::DesignOrigin::Standalone),
            Some("planner") | None => None,
            _ => return Err(StorageError::Constraint("unknown project role".into())),
        };
        let targets = if r.design_offer_id.is_some() {
            serde_json::from_str::<Vec<crate::OfferedScreen>>(&r.targets)?
                .into_iter()
                .map(|s| s.scope())
                .collect()
        } else {
            serde_json::from_str(&r.targets)?
        };
        Ok(PlanningThread {
            id: ThreadId::from_stored(r.id),
            project_id: ProjectId::from_recorded(r.project_id),
            title: r.title,
            status: r.status,
            created_at: r.created_at,
            harness: r.harness_kind,
            forked_from_thread: r.forked_from_thread.map(ThreadId::from_stored),
            removed_at: r.removed_at,
            profile: r.profile,
            kind: ThreadKind::from_stored(&r.kind),
            design_parent_thread_id: r.design_parent_thread_id.map(ThreadId::from_stored),
            design_offer_id: r.design_offer_id.map(crate::DesignOfferId::from_stored),
            agent_role: r.agent_role,
            scope_revision: r.scope_revision,
            design_origin,
            targets,
        })
    }
}

impl super::ThreadsStore {
    pub(in crate::store) async fn load_thread(
        conn: &mut SqliteConnection,
        id: &ThreadId,
    ) -> Result<PlanningThread, StorageError> {
        let row: ThreadRow = sqlx::query_as(
            "SELECT id, project_id, title, status, created_at, harness_kind, \
         forked_from_thread, removed_at, profile, kind, design_parent_thread_id,
         design_offer_id,agent_role,scope_revision,
         COALESCE((SELECT screens_json FROM design_session_offer
                   WHERE id=planning_thread.design_offer_id),design_targets) AS targets
           FROM planning_thread WHERE id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(StorageError::NotFound("planning_thread"))?;
        Self::into_thread(row)
    }
}

impl super::ThreadsStore {
    pub(in super::super) async fn list_threads_for_profile(
        &self,
        slug: &str,
    ) -> Result<Vec<PlanningThread>, StorageError> {
        let mut conn = self.storage.reader().acquire().await?;
        Self::profile_threads(&mut conn, slug, false).await
    }
}

impl crate::Threads {
    /// Creates a group's member thread inside the caller's command transaction.
    pub async fn create_hidden_in(
        conn: &mut core_db::Tx,
        project: &ProjectId,
        title: &str,
        profile: &str,
        now: &str,
    ) -> Result<PlanningThread, crate::ThreadsError> {
        core_projects::Projects::harness_fits_in(conn, project, shadows_agent::policy::AYLUL)
            .await?;
        core_agents::Agents::require_live_in(conn, profile).await?;
        let id = super::ThreadsStore::insert_thread(
            conn,
            project,
            title,
            CreatedTitle::Client,
            shadows_agent::policy::AYLUL,
            Actor::system(),
            now,
        )
        .await?;
        sqlx::query("UPDATE planning_thread SET profile = ?, hidden = 1 WHERE id = ?")
            .bind(profile)
            .bind(id.as_str())
            .execute(&mut *conn)
            .await?;
        Ok(super::ThreadsStore::load_thread(conn, &id).await?)
    }

    /// Creates the thread an executor session runs in; no conversation lists it.
    pub async fn create_executor_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        title: String,
        harness: &str,
    ) -> Result<ThreadId, StorageError> {
        let now = Storage::now();
        let id = super::ThreadsStore::insert_thread(
            conn,
            project,
            &title,
            CreatedTitle::Client,
            harness,
            Actor::system(),
            &now,
        )
        .await?;
        sqlx::query("UPDATE planning_thread SET kind = 'executor' WHERE id = ?")
            .bind(id.as_str())
            .execute(&mut *conn)
            .await?;
        Ok(id)
    }

    /// The folder an executor's sessions open in, in place of its project's own.
    pub async fn set_folder_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        folder: &str,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE planning_thread SET folder=? WHERE id=?")
            .bind(folder)
            .bind(thread.as_str())
            .execute(conn)
            .await?;
        Ok(())
    }

    pub async fn profile_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
    ) -> Result<Option<String>, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT profile FROM planning_thread WHERE id=?")
                .bind(thread.as_str())
                .fetch_one(conn)
                .await?,
        )
    }
}

impl crate::Threads {
    /// Updates and journals the thread row inside Harness's guarded command write.
    pub async fn set_harness_in(
        conn: &mut SqliteConnection,
        thread: &ThreadId,
        project: &ProjectId,
        harness: &str,
        actor: Actor,
        ts: &str,
    ) -> Result<PlanningThread, crate::ThreadsError> {
        if crate::Threads::is_designer_in(conn, thread).await? {
            return Err(crate::ThreadsError::HarnessLocked);
        }
        sqlx::query("UPDATE planning_thread SET harness_kind = ? WHERE id = ?")
            .bind(harness)
            .bind(thread.as_str())
            .execute(&mut *conn)
            .await
            .map_err(|e| match e.as_database_error() {
                Some(db) if db.message().contains("harness_locked") => {
                    crate::ThreadsError::HarnessLocked
                }
                _ => e.into(),
            })?;
        JournalEntry::append_event(
            conn,
            core_db::JournalEntry::new("PlanningThreadHarnessChanged", actor)
                .with_project(project.as_str())
                .with_thread(thread.as_str())
                .with_payload(serde_json::json!({ "harness": harness })),
            ts,
        )
        .await?;
        Ok(super::ThreadsStore::load_thread(conn, thread).await?)
    }
}
