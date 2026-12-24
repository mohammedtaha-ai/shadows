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
    pub(crate) async fn mockup_head_in(
        conn: &mut Tx,
        project: &ProjectId,
        screen: &str,
    ) -> Result<i64, DesignError> {
        Ok(sqlx::query_scalar(
            "SELECT COALESCE(MAX(revision), 0) FROM mockup_revision
              WHERE project_id=? AND mockup_id=?",
        )
        .bind(project.as_str())
        .bind(mockup_identity(project, screen))
        .fetch_one(conn)
        .await?)
    }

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

fn mockup_identity(project: &ProjectId, screen: &str) -> String {
    CommandContext::fingerprint("mockup.identity", &serde_json::json!([project, screen]))
}

async fn check_draft(
    conn: &mut Tx,
    grant: &Grant,
    screen: &DesignScreenRef,
    expected: i64,
    ctx: &CommandContext,
) -> Result<Option<MockupRevision>, DesignError> {
    let (_, screens) = Design::designer_scope(conn, grant).await?;
    if !screens
        .iter()
        .any(|s| s.id == screen.id && s.revision == screen.revision)
    {
        return Err(DesignError::GrantScope(
            "Screen revision is outside this design offer".into(),
        ));
    }
    let project = &grant.project_id;
    if let Some(out) = CommandContext::classify(conn, ctx, "Project", project.as_str()).await? {
        return Ok(Some(serde_json::from_str(&out)?));
    }
    Design::require_screen_revision(conn, project, &screen.id, screen.revision).await?;
    let current = Design::mockup_head_in(conn, project, &screen.id).await?;
    if current != expected {
        return Err(StorageError::RevisionConflict {
            current,
            summary: "mockup draft advanced".into(),
        }
        .into());
    }
    Ok(None)
}

pub struct PreparedMockup {
    pub screen: DesignScreenRef,
    pub scope_revision: Option<i64>,
    grant: Grant,
    ctx: CommandContext,
    expected: i64,
    metadata: MockupRevision,
    staged: crate::mockup_bundle::StagedBundle,
}
pub struct PreparedApproval {
    pub read: MockupRevision,
    ctx: CommandContext,
    expected: i64,
}
pub enum Preparation<T> {
    Replay(Box<MockupRevision>),
    Ready(T),
}

impl super::DesignStore {
    pub(crate) async fn mockup_page(
        &self,
        project: &ProjectId,
        query: MockupQuery,
        screens: Option<&[DesignScreenRef]>,
        approved_anywhere: bool,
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
               AND (?4 IS NULL OR instr(?4, json_array(screen_id, screen_revision)) > 0
                    OR (?7 AND approved_at IS NOT NULL))
             ORDER BY mockup_id, revision DESC LIMIT ?5 OFFSET ?6",
        )
        .bind(project.as_str())
        .bind(query.screen_id)
        .bind(query.design_thread_id.as_ref().map(ThreadId::as_str))
        .bind(allowed)
        .bind(limit + 1)
        .bind(offset as i64)
        .bind(approved_anywhere)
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

    pub(crate) async fn prepare_mockup(
        &self,
        grant: Grant,
        command_id: String,
        input: SaveMockup,
        bundle: Bundle,
        workflow_revision: Option<i64>,
    ) -> Result<Preparation<PreparedMockup>, DesignError> {
        let root = self.data_dir.clone();
        let thread = grant
            .thread_id
            .clone()
            .ok_or(core_grants::GrantsError::GrantScope)?;
        let project = &grant.project_id;
        let files = bundle.manifest()?;
        let mut params = serde_json::json!({
            "screen":input.screen, "expected_revision":input.expected_revision,
            "files":files, "regions":input.regions,
        });
        if let Some(rev) = workflow_revision {
            params["expected_workflow_revision"] = rev.into();
        }
        let mut ctx = CommandContext::user(command_id, "mockup.save", params);
        ctx.principal_kind = "Thread".into();
        ctx.principal_id = thread.to_string();
        let mut reader = self.storage.reader().begin().await?;
        if let Some(saved) = check_draft(
            &mut reader,
            &grant,
            &input.screen,
            input.expected_revision,
            &ctx,
        )
        .await?
        {
            return Ok(Preparation::Replay(Box::new(saved)));
        }
        let scope_revision = Threads::get_in(&mut reader, &thread).await?.scope_revision;
        reader.commit().await?;
        let mockup_id = mockup_identity(project, &input.screen.id);
        let revision = input
            .expected_revision
            .checked_add(1)
            .ok_or_else(|| StorageError::Unavailable("mockup revisions exhausted".into()))?;
        let metadata = MockupRevision {
            project_id: project.clone(),
            mockup_id,
            revision,
            screen_id: input.screen.id.clone(),
            screen_revision: input.screen.revision,
            design_thread_id: thread,
            created_at: Storage::now(),
            approved_at: None,
            entry_file: "index.html".into(),
            regions: input.regions,
            files,
        };
        let publication = metadata.clone();
        let staged = tokio::task::spawn_blocking(move || bundle.stage(&root, &publication))
            .await
            .map_err(|_| StorageError::Unavailable("mockup staging task stopped".into()))??;
        Ok(Preparation::Ready(PreparedMockup {
            screen: input.screen,
            scope_revision,
            grant,
            ctx,
            expected: input.expected_revision,
            metadata,
            staged,
        }))
    }
}
impl Design {
    pub async fn publish_mockup_in(
        conn: &mut Tx,
        prepared: PreparedMockup,
        evidence: &serde_json::Value,
    ) -> Result<MockupRevision, DesignError> {
        let PreparedMockup {
            screen,
            scope_revision,
            grant,
            ctx,
            expected,
            mut metadata,
            staged,
        } = prepared;
        if let Some(saved) = check_draft(conn, &grant, &screen, expected, &ctx).await? {
            return Ok(saved);
        }
        let current = Threads::get_in(conn, &metadata.design_thread_id)
            .await?
            .scope_revision;
        if current != scope_revision {
            return Err(StorageError::RevisionConflict {
                current: current.unwrap_or_default(),
                summary: "Design selection changed".into(),
            }
            .into());
        }
        let project = &grant.project_id;
        metadata.created_at = Storage::now();
        staged.publish()?;
        sqlx::query(
            "INSERT INTO mockup_revision
                 (project_id,mockup_id,revision,screen_id,screen_revision,
                  design_thread_id,created_at,manifest,task_evidence)
                 VALUES (?,?,?,?,?,?,?,?,?)",
        )
        .bind(project.as_str())
        .bind(&metadata.mockup_id)
        .bind(metadata.revision)
        .bind(&metadata.screen_id)
        .bind(metadata.screen_revision)
        .bind(metadata.design_thread_id.as_str())
        .bind(&metadata.created_at)
        .bind(serde_json::to_string(&(
            &metadata.files,
            &metadata.regions,
        ))?)
        .bind(evidence.to_string())
        .execute(&mut *conn)
        .await?;
        let actor = Actor {
            kind: "Thread".into(),
            id: metadata.design_thread_id.to_string(),
        };
        let card = serde_json::json!({"mockup_id":metadata.mockup_id,
                "revision":metadata.revision,"screen_id":metadata.screen_id});
        Threads::append_entry_in(
            conn,
            &metadata.design_thread_id,
            NewThreadEntry {
                kind: ThreadEntryKind::MockupSaved,
                author: actor.clone(),
                body: "Mockup saved",
                refs: &[],
                card: Some(&card),
                operation_id: None,
            },
            &metadata.created_at,
        )
        .await?;
        record(
            conn,
            &ctx,
            project,
            &metadata,
            "MockupSaved",
            actor,
            &metadata.created_at,
        )
        .await?;
        Ok(metadata)
    }

    pub async fn saved_evidence_in(
        conn: &mut Tx,
        project: &ProjectId,
        id: &str,
        revision: i64,
    ) -> Result<Option<String>, StorageError> {
        Ok(sqlx::query_scalar(
            "SELECT task_evidence FROM mockup_revision
             WHERE project_id=? AND mockup_id=? AND revision=?",
        )
        .bind(project.as_str())
        .bind(id)
        .bind(revision)
        .fetch_one(conn)
        .await?)
    }
}
impl super::DesignStore {
    pub(crate) async fn prepare_approval(
        &self,
        project: ProjectId,
        id: String,
        revision: i64,
        expected: i64,
        command_id: String,
    ) -> Result<Preparation<PreparedApproval>, DesignError> {
        let root = self.data_dir.clone();
        let ctx = CommandContext::user(
            command_id,
            "mockup.approve",
            serde_json::json!({"id":id,"revision":revision,"expected_screen_revision":expected}),
        );
        let mut reader = self.storage.reader().begin().await?;
        if let Some(out) =
            CommandContext::classify(&mut reader, &ctx, "Project", project.as_str()).await?
        {
            return Ok(Preparation::Replay(serde_json::from_str(&out)?));
        }
        let read = Design::mockup_revision_in(&mut reader, &project, &id, revision).await?;
        reader.commit().await?;
        // The revision's manifest is immutable. Approval and Screen state can still change.
        if read.approved_at.is_none() {
            let read = read.clone();
            tokio::task::spawn_blocking(move || {
                Bundle::read(&root, &read)?.validate_previews(&read.regions)
            })
            .await
            .map_err(|_| StorageError::Unavailable("mockup verification task stopped".into()))??;
        }
        Ok(Preparation::Ready(PreparedApproval {
            read,
            expected,
            ctx,
        }))
    }
}
impl Design {
    pub async fn approve_mockup_in(
        conn: &mut Tx,
        prepared: PreparedApproval,
    ) -> Result<MockupRevision, DesignError> {
        let PreparedApproval {
            read,
            expected,
            ctx,
        } = prepared;
        let (project, id, revision) = (read.project_id, read.mockup_id, read.revision);
        if let Some(out) = CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?
        {
            return Ok(serde_json::from_str(&out)?);
        }
        let mut found = Design::mockup_revision_in(conn, &project, &id, revision).await?;
        Design::require_screen_revision(conn, &project, &found.screen_id, expected).await?;
        if found.screen_revision != expected {
            return Err(StorageError::RevisionConflict {
                current: expected,
                summary: "mockup targets a different Screen revision".into(),
            }
            .into());
        }
        let now = Storage::now();
        if found.approved_at.is_none() {
            sqlx::query(
                "UPDATE mockup_revision SET approved_at=?
                      WHERE project_id=? AND mockup_id=? AND revision=?",
            )
            .bind(&now)
            .bind(project.as_str())
            .bind(&id)
            .bind(revision)
            .execute(&mut *conn)
            .await?;
            found.approved_at = Some(now.clone());
            record(
                conn,
                &ctx,
                &project,
                &found,
                "MockupApproved",
                Actor::user("local"),
                &now,
            )
            .await?;
        } else {
            CommandContext::record_command(
                conn,
                &ctx,
                "Project",
                project.as_str(),
                "MockupRevision",
                &serde_json::to_string(&found)?,
                &now,
            )
            .await?;
        }
        Ok(found)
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

impl super::DesignStore {
    /// The Screens with an approved mockup, at any revision.
    pub(crate) async fn approved_mockup_screens_in(
        conn: &mut sqlx::SqliteConnection,
        project: &ProjectId,
    ) -> Result<std::collections::BTreeSet<String>, DesignError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT screen_id FROM mockup_revision
              WHERE project_id=? AND approved_at IS NOT NULL ORDER BY screen_id",
        )
        .bind(project.as_str())
        .fetch_all(conn)
        .await?;
        Ok(ids.into_iter().collect())
    }
}
