//! Persist immutable mockup revision metadata and approvals.

use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_grants::Grant;
use core_projects::{ProjectId, Projects};
use core_threads::{DesignScreenRef, NewThreadEntry, ThreadEntryKind, ThreadId, Threads};
use sqlx::FromRow;

use crate::{
    Design, DesignError, MockupPage, MockupQuery, MockupRevision, SaveMockup, mockup_bundle::Bundle,
};

#[derive(FromRow)]
struct MockupRow {
    project_id: String,
    mockup_id: String,
    revision: i64,
    screen_id: String,
    screen_revision: i64,
    design_thread_id: String,
    created_at: String,
    approved_at: Option<String>,
    manifest: String,
}

impl MockupRow {
    fn into_revision(self) -> Result<MockupRevision, DesignError> {
        let (files, regions) = serde_json::from_str(&self.manifest)?;
        Ok(MockupRevision {
            project_id: ProjectId::from_recorded(self.project_id),
            mockup_id: self.mockup_id,
            revision: self.revision,
            screen_id: self.screen_id,
            screen_revision: self.screen_revision,
            design_thread_id: ThreadId::from_recorded(self.design_thread_id),
            created_at: self.created_at,
            approved_at: self.approved_at,
            entry_file: "index.html".into(),
            files,
            regions,
        })
    }
}

impl Design {
    pub async fn mockup_revision_in(
        conn: &mut Tx,
        project: &ProjectId,
        id: &str,
        revision: i64,
    ) -> Result<MockupRevision, DesignError> {
        Projects::require_live_in(conn, project).await?;
        sqlx::query_as::<_, MockupRow>(
            "SELECT * FROM mockup_revision WHERE project_id=? AND mockup_id=? AND revision=?",
        )
        .bind(project.as_str())
        .bind(id)
        .bind(revision)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| DesignError::from(StorageError::NotFound("mockup revision")))?
        .into_revision()
    }
}

impl super::DesignStore {
    pub(crate) async fn mockup_page(
        &self,
        project: &ProjectId,
        query: MockupQuery,
        screens: Option<&[DesignScreenRef]>,
    ) -> Result<MockupPage, DesignError> {
        let mut conn = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut conn, project).await?;
        // Both sides encode each pair as a complete JSON array, including its brackets.
        let allowed = screens
            .map(|screens| {
                let keys: Vec<_> = screens
                    .iter()
                    .map(|screen| (&screen.id, screen.revision))
                    .collect();
                serde_json::to_string(&keys)
            })
            .transpose()?;
        let offset = query.after.unwrap_or(0).min(i64::MAX as u64);
        let limit = query.limit.unwrap_or(25).clamp(1, 50);
        let rows = sqlx::query_as::<_, MockupRow>(
            "SELECT * FROM mockup_revision
             WHERE project_id=?1
               AND (?2 IS NULL OR screen_id=?2)
               AND (?3 IS NULL OR design_thread_id=?3)
               AND (?4 IS NULL OR instr(?4, json_array(screen_id, screen_revision)) > 0)
             ORDER BY mockup_id, revision DESC LIMIT ?5 OFFSET ?6",
        )
        .bind(project.as_str())
        .bind(query.screen_id)
        .bind(query.design_thread_id.as_ref().map(ThreadId::as_str))
        .bind(allowed)
        .bind(limit + 1)
        .bind(offset as i64)
        .fetch_all(&mut *conn)
        .await?;
        let next = (rows.len() > limit as usize).then_some(offset + u64::from(limit));
        let items = rows
            .into_iter()
            .take(limit as usize)
            .map(MockupRow::into_revision)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(MockupPage { items, next })
    }

    pub(crate) async fn save_mockup(
        &self,
        grant: Grant,
        command_id: String,
        input: SaveMockup,
        bundle: Bundle,
    ) -> Result<MockupRevision, DesignError> {
        let root = self.data_dir.clone();
        self.storage.write_txn_as(move |conn| Box::pin(async move {
            let (thread, screens) = Design::designer_scope(conn, &grant).await?;
            let project = &grant.project_id;
            if !screens.iter().any(|s| s.id == input.screen.id && s.revision == input.screen.revision) {
                return Err(DesignError::GrantScope("Screen revision is outside this design offer".into()));
            }
            let files = bundle.manifest()?;
            let params = serde_json::json!({
                "screen":input.screen, "expected_revision":input.expected_revision,
                "files":files, "regions":input.regions,
            });
            let mut ctx = CommandContext::user(command_id, "mockup.save", params);
            ctx.principal_kind = "Thread".into();
            ctx.principal_id = thread.to_string();
            let scope = ("Project", project.as_str());
            if let Some(out) = CommandContext::classify(conn, &ctx, scope.0, scope.1).await? {
                return Ok(serde_json::from_str(&out)?);
            }
            Design::require_screen_revision(conn, project, &input.screen.id, input.screen.revision).await?;
            let mockup_id = CommandContext::fingerprint("mockup.identity",
                &serde_json::json!([project, input.screen.id]));
            let current: i64 = sqlx::query_scalar(
                "SELECT COALESCE(MAX(revision), 0) FROM mockup_revision WHERE project_id=? AND mockup_id=?",
            ).bind(scope.1).bind(&mockup_id).fetch_one(&mut *conn).await?;
            if current != input.expected_revision {
                return Err(StorageError::RevisionConflict { current, summary: "mockup draft advanced".into() }.into());
            }
            let revision = current.checked_add(1).ok_or_else(|| StorageError::Unavailable("mockup revisions exhausted".into()))?;
            let metadata = MockupRevision {
                project_id: project.clone(), mockup_id, revision, screen_id: input.screen.id,
                screen_revision: input.screen.revision, design_thread_id: thread,
                created_at: Storage::now(), approved_at: None, entry_file: "index.html".into(),
                regions: input.regions, files,
            };
            let publication = metadata.clone();
            let staged = tokio::task::spawn_blocking(move || bundle.stage(&root, &publication))
                .await.map_err(|_| StorageError::Unavailable("mockup staging task stopped".into()))??;
            staged.publish()?;
            sqlx::query(
                "INSERT INTO mockup_revision
                 (project_id,mockup_id,revision,screen_id,screen_revision,design_thread_id,created_at,manifest)
                 VALUES (?,?,?,?,?,?,?,?)",
            ).bind(scope.1).bind(&metadata.mockup_id).bind(metadata.revision)
                .bind(&metadata.screen_id).bind(metadata.screen_revision)
                .bind(metadata.design_thread_id.as_str()).bind(&metadata.created_at)
                .bind(serde_json::to_string(&(&metadata.files, &metadata.regions))?)
                .execute(&mut *conn).await?;
            let actor = Actor { kind: "Thread".into(), id: metadata.design_thread_id.to_string() };
            let card = serde_json::json!({"mockup_id":metadata.mockup_id,
                "revision":metadata.revision,"screen_id":metadata.screen_id});
            Threads::append_entry_in(conn, &metadata.design_thread_id, NewThreadEntry {
                kind: ThreadEntryKind::MockupSaved,
                author: actor.clone(),
                body: "Mockup saved",
                refs: &[],
                card: Some(&card),
                operation_id: None,
            }, &metadata.created_at).await?;
            record(conn, &ctx, project, &metadata, "MockupSaved", actor, &metadata.created_at).await?;
            Ok(metadata)
        })).await
    }

    pub(crate) async fn approve_mockup(
        &self,
        project: ProjectId,
        id: String,
        revision: i64,
        expected: i64,
        command_id: String,
    ) -> Result<MockupRevision, DesignError> {
        let root = self.data_dir.clone();
        self.storage.write_txn_as(move |conn| Box::pin(async move {
            let ctx = CommandContext::user(command_id, "mockup.approve",
                serde_json::json!({"id":id,"revision":revision,"expected_screen_revision":expected}));
            if let Some(out) = CommandContext::classify(conn, &ctx, "Project", project.as_str()).await? {
                return Ok(serde_json::from_str(&out)?);
            }
            let mut found = Design::mockup_revision_in(conn, &project, &id, revision).await?;
            Design::require_screen_revision(conn, &project, &found.screen_id, expected).await?;
            if found.screen_revision != expected {
                return Err(StorageError::RevisionConflict {
                    current: expected, summary: "mockup targets a different Screen revision".into(),
                }.into());
            }
            let now = Storage::now();
            if found.approved_at.is_none() {
                let read = found.clone();
                tokio::task::spawn_blocking(move || {
                    Bundle::read(&root, &read)?.validate_previews(&read.regions)
                })
                    .await.map_err(|_| StorageError::Unavailable("mockup verification task stopped".into()))??;
                sqlx::query(
                    "UPDATE mockup_revision SET approved_at=? WHERE project_id=? AND mockup_id=? AND revision=?",
                ).bind(&now).bind(project.as_str()).bind(&id).bind(revision)
                    .execute(&mut *conn).await?;
                found.approved_at = Some(now.clone());
                record(conn, &ctx, &project, &found, "MockupApproved", Actor::user("local"), &now).await?;
            } else {
                CommandContext::record_command(conn, &ctx, "Project", project.as_str(),
                    "MockupRevision", &serde_json::to_string(&found)?, &now).await?;
            }
            Ok(found)
        })).await
    }
}

async fn record(
    conn: &mut Tx,
    ctx: &CommandContext,
    project: &ProjectId,
    value: &MockupRevision,
    event: &str,
    actor: Actor,
    at: &str,
) -> Result<(), DesignError> {
    let payload = serde_json::json!({"mockup_id":value.mockup_id,"revision":value.revision,
        "screen_id":value.screen_id,"design_thread_id":value.design_thread_id});
    let event = JournalEntry::new(event, actor)
        .with_project(project.as_str())
        .with_payload(payload);
    JournalEntry::append_event(conn, event, at).await?;
    CommandContext::record_command(
        conn,
        ctx,
        "Project",
        project.as_str(),
        "MockupRevision",
        &serde_json::to_string(value)?,
        at,
    )
    .await?;
    Ok(())
}
