//! Persist immutable mockup revision metadata and approvals.

use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_grants::Grant;
use core_projects::{ProjectId, Projects};
use core_threads::{DesignScreenRef, NewThreadEntry, ThreadEntryKind, ThreadId, Threads};
use sqlx::FromRow;

use crate::{
    Design, DesignError, MockupDigest, MockupPage, MockupQuery, MockupRevision, MockupSaved,
    MockupSummary, SaveMockup, mockup_bundle::Bundle,
};

/// A saved revision with its Screen's name now.
const REVISION: &str = "SELECT m.*, (SELECT name FROM design_elements e
       WHERE e.project_id=m.project_id AND e.element_id=m.screen_id
       ORDER BY e.revision DESC LIMIT 1) AS screen_name
  FROM mockup_revision m";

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
    summary: Option<String>,
    screen_name: Option<String>,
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
            summary: match &self.summary {
                Some(summary) => serde_json::from_str(summary)?,
                None => MockupSummary::default(),
            },
            screen_name: self.screen_name,
        })
    }
}

impl Design {
    pub(crate) async fn mockup_head_in(
        conn: &mut Tx,
        project: &ProjectId,
        screen: &str,
    ) -> Result<Option<MockupRevision>, DesignError> {
        sqlx::query_as::<_, MockupRow>(sqlx::AssertSqlSafe(format!(
            "{REVISION} WHERE m.project_id=? AND m.mockup_id=? ORDER BY m.revision DESC LIMIT 1"
        )))
        .bind(project.as_str())
        .bind(mockup_identity(project, screen))
        .fetch_optional(conn)
        .await?
        .map(MockupRow::into_revision)
        .transpose()
    }

    pub(crate) async fn mockup_approved_in(
        conn: &mut Tx,
        project: &ProjectId,
        screen: &str,
    ) -> Result<Option<i64>, DesignError> {
        Ok(sqlx::query_scalar(
            "SELECT MAX(revision) FROM mockup_revision
              WHERE project_id=? AND mockup_id=? AND approved_at IS NOT NULL",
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
        sqlx::query_as::<_, MockupRow>(sqlx::AssertSqlSafe(format!(
            "{REVISION} WHERE m.project_id=? AND m.mockup_id=? AND m.revision=?"
        )))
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

/// Nothing another conversation saved is written over unless the designer names it.
fn check_head(
    head: Option<&MockupRevision>,
    input: &SaveMockup,
    thread: &ThreadId,
) -> Result<(), DesignError> {
    let current = head.map_or(0, |head| head.revision);
    let refused = match input.expected_revision {
        Some(expected) => (expected != current).then(|| {
            format!(
                "{} is at mockup revision {current}, not {expected}",
                input.screen
            )
        }),
        None => head
            .filter(|head| &head.design_thread_id != thread)
            .map(|head| {
                format!(
                    "{} v{} was saved in another design conversation: look at it with \
                     mockup_list, then pass expected_revision {} to design over it",
                    input.screen, head.revision, head.revision
                )
            }),
    };
    match refused {
        Some(summary) => Err(StorageError::RevisionConflict { current, summary }.into()),
        None => Ok(()),
    }
}

struct PreparedMockup {
    saved: MockupSaved,
    /// What to write; none when the files are the latest revision's already.
    write: Option<(MockupRevision, crate::mockup_bundle::StagedBundle)>,
}
pub struct PreparedMockups {
    grant: Grant,
    ctx: CommandContext,
    items: Vec<PreparedMockup>,
}
impl PreparedMockups {
    pub fn screens(&self) -> Vec<String> {
        self.items.iter().map(|i| i.saved.screen.clone()).collect()
    }
}
pub struct PreparedApproval {
    pub read: MockupRevision,
    ctx: CommandContext,
    expected: i64,
}
/// A command's recorded answer `R`, or what remains to write.
pub enum Preparation<R, T> {
    Replay(Box<R>),
    Ready(T),
}

impl super::DesignStore {
    pub(crate) async fn mockup_page(
        &self,
        project: &ProjectId,
        query: MockupQuery,
    ) -> Result<MockupPage, DesignError> {
        let mut conn = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut conn, project).await?;
        let offset = query.after.unwrap_or(0).min(i64::MAX as u64);
        let limit = query.limit.unwrap_or(25).clamp(1, 50);
        let rows = sqlx::query_as::<_, MockupRow>(sqlx::AssertSqlSafe(format!(
            "{REVISION}
             WHERE m.project_id=?1
               AND (?2 IS NULL OR m.screen_id=?2)
               AND (?3 IS NULL OR m.design_thread_id=?3)
             ORDER BY m.mockup_id, m.revision DESC LIMIT ?4 OFFSET ?5"
        )))
        .bind(project.as_str())
        .bind(query.screen_id)
        .bind(query.design_thread_id.as_ref().map(ThreadId::as_str))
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

    /// One entry for each Screen with a mockup: its latest approved revision and a draft
    /// newer than it. `screens` limits it to those Screen revisions, and `approved_anywhere`
    /// adds what is approved outside them.
    pub(crate) async fn mockup_digests(
        &self,
        project: &ProjectId,
        screen: Option<String>,
        screens: Option<&[DesignScreenRef]>,
        approved_anywhere: bool,
    ) -> Result<Vec<MockupDigest>, DesignError> {
        let mut conn = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut conn, project).await?;
        let rows = sqlx::query_as::<_, MockupRow>(sqlx::AssertSqlSafe(format!(
            "{REVISION} WHERE m.project_id=?1 AND (?2 IS NULL OR m.screen_id=?2)
              ORDER BY length(m.screen_id), m.screen_id, m.revision DESC"
        )))
        .bind(project.as_str())
        .bind(screen)
        .fetch_all(&mut *conn)
        .await?;
        let mut digests: Vec<MockupDigest> = Vec::new();
        for row in rows {
            let revision = row.into_revision()?;
            let approved = revision.approved_at.is_some();
            let selected = screens.is_none_or(|screens| {
                screens
                    .iter()
                    .any(|s| s.id == revision.screen_id && s.revision == revision.screen_revision)
            });
            if !selected && !(approved && approved_anywhere) {
                continue;
            }
            if digests
                .last()
                .is_none_or(|d| d.mockup_id != revision.mockup_id)
            {
                digests.push(MockupDigest {
                    mockup_id: revision.mockup_id.clone(),
                    screen: revision.screen_id.clone(),
                    name: revision.screen_name.clone(),
                    approved: None,
                    draft: None,
                    earlier: Vec::new(),
                });
            }
            let Some(digest) = digests.last_mut() else {
                continue;
            };
            if approved && digest.approved.is_none() {
                digest.approved = Some(revision.digest());
            } else if digest.approved.is_none() && digest.draft.is_none() {
                digest.draft = Some(revision.digest());
            } else {
                digest.earlier.push(revision.revision);
            }
        }
        Ok(digests)
    }

    pub(crate) async fn prepare_mockups(
        &self,
        grant: Grant,
        thread: ThreadId,
        command_id: String,
        inputs: Vec<SaveMockup>,
        workspace: std::path::PathBuf,
    ) -> Result<Preparation<Vec<MockupSaved>, PreparedMockups>, DesignError> {
        let project = grant.project_id.clone();
        let mut reader = self.storage.reader().begin().await?;
        let (_, selected) = Design::designer_scope(&mut reader, &grant).await?;
        let known: Vec<_> = Design::screens_in(&mut reader, &project)
            .await?
            .into_iter()
            .map(|screen| screen.id)
            .collect();
        let mut wanted = Vec::with_capacity(inputs.len());
        for input in inputs {
            let Some(screen) = selected.iter().find(|s| s.id == input.screen).cloned() else {
                let names: Vec<_> = selected.iter().map(|s| s.id.as_str()).collect();
                return Err(DesignError::GrantScope(format!(
                    "Screen {} is outside this design conversation, which designs {}",
                    input.screen,
                    names.join(", ")
                )));
            };
            let head = Design::mockup_head_in(&mut reader, &project, &screen.id).await?;
            wanted.push((input, screen, head));
        }
        reader.commit().await?;

        let root = self.data_dir.clone();
        let built = tokio::task::spawn_blocking(move || {
            let mut built = Vec::with_capacity(wanted.len());
            for (input, screen, head) in wanted {
                let (bundle, mut warnings) = Bundle::from_input(
                    &input,
                    &workspace,
                    head.as_ref().map(|head| (root.as_path(), head)),
                )?;
                let regions = input.regions.clone().unwrap_or_else(|| {
                    let mut kept = head.as_ref().map(|h| h.regions.clone()).unwrap_or_default();
                    kept.retain(|region| bundle.files.contains_key(&region.page));
                    kept
                });
                bundle.check_regions(&regions)?;
                let notes = match (&input.summary, &head) {
                    (Some(notes), _) => notes.clone(),
                    (None, Some(head)) => head.summary.notes.clone(),
                    (None, None) => Default::default(),
                };
                if notes.purpose.trim().is_empty() {
                    warnings.push(
                        "no summary: the Planner and the builders would have to read your files"
                            .into(),
                    );
                }
                let summary = MockupSummary::of(notes, &bundle);
                for id in summary.opens.iter().filter(|id| !known.contains(id)) {
                    warnings.push(format!("data-screen {id} names no Screen of the project"));
                }
                built.push((input, screen, head, bundle, regions, summary, warnings));
            }
            Ok::<_, DesignError>(built)
        })
        .await
        .map_err(|_| StorageError::Unavailable("mockup validation task stopped".into()))??;

        let params: Vec<_> = built
            .iter()
            .map(|(input, screen, _, bundle, regions, summary, _)| {
                serde_json::json!({
                    "screen": screen, "expected_revision": input.expected_revision,
                    "files": bundle.manifest(), "regions": regions, "summary": summary.notes,
                })
            })
            .collect();
        let mut ctx = CommandContext::user(command_id, "mockup.save", params.into());
        ctx.principal_kind = "Thread".into();
        ctx.principal_id = thread.to_string();
        let mut reader = self.storage.reader().begin().await?;
        if let Some(out) =
            CommandContext::classify(&mut reader, &ctx, "Project", project.as_str()).await?
        {
            return Ok(Preparation::Replay(serde_json::from_str(&out)?));
        }
        reader.commit().await?;

        let root = self.data_dir.clone();
        let items = tokio::task::spawn_blocking(move || {
            let mut items: Vec<PreparedMockup> = Vec::with_capacity(built.len());
            for (input, screen, head, bundle, regions, summary, warnings) in built {
                // Several directions of one Screen in one save follow each other.
                let before = items
                    .iter()
                    .rev()
                    .find(|item| item.saved.screen == screen.id)
                    .map(|item| item.saved.revision);
                if before.is_none() {
                    check_head(head.as_ref(), &input, &thread)?;
                }
                let files = bundle.manifest();
                let same = before.is_none()
                    && head.as_ref().is_some_and(|head| {
                        head.regions == regions
                            && head.summary.notes == summary.notes
                            && head.screen_revision == screen.revision
                            && head.files == files
                    });
                let current = before.or(head.as_ref().map(|h| h.revision)).unwrap_or(0);
                let revision = MockupRevision {
                    project_id: project.clone(),
                    mockup_id: mockup_identity(&project, &screen.id),
                    revision: if same { current } else { current + 1 },
                    screen_id: screen.id.clone(),
                    screen_revision: screen.revision,
                    design_thread_id: thread.clone(),
                    created_at: Storage::now(),
                    approved_at: None,
                    entry_file: "index.html".into(),
                    regions,
                    files,
                    summary,
                    screen_name: None,
                };
                let saved = MockupSaved {
                    screen: screen.id,
                    mockup_id: revision.mockup_id.clone(),
                    revision: revision.revision,
                    unchanged: same,
                    pages: revision
                        .files
                        .iter()
                        .filter(|f| f.media_type == "text/html" && !f.path.starts_with("source/"))
                        .map(|f| f.path.clone())
                        .collect(),
                    files: revision.files.len(),
                    bytes: revision.files.iter().map(|f| u64::from(f.bytes)).sum(),
                    warnings,
                };
                let write = if same {
                    None
                } else {
                    let staged = bundle.stage(&root, &revision)?;
                    Some((revision, staged))
                };
                items.push(PreparedMockup { saved, write });
            }
            Ok::<_, DesignError>(items)
        })
        .await
        .map_err(|_| StorageError::Unavailable("mockup staging task stopped".into()))??;
        Ok(Preparation::Ready(PreparedMockups { grant, ctx, items }))
    }
}
impl Design {
    /// `evidence` holds, for each Screen, the tasks it was designed for.
    pub async fn publish_mockups_in(
        conn: &mut Tx,
        prepared: PreparedMockups,
        evidence: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Result<Vec<MockupSaved>, DesignError> {
        let PreparedMockups { grant, ctx, items } = prepared;
        let project = &grant.project_id;
        if let Some(out) = CommandContext::classify(conn, &ctx, "Project", project.as_str()).await?
        {
            return Ok(serde_json::from_str(&out)?);
        }
        let (thread, selected) = Design::designer_scope(conn, &grant).await?;
        let now = Storage::now();
        let mut answer = Vec::with_capacity(items.len());
        for PreparedMockup { saved, write } in items {
            let Some((mut revision, staged)) = write else {
                answer.push(saved);
                continue;
            };
            if !selected
                .iter()
                .any(|s| s.id == revision.screen_id && s.revision == revision.screen_revision)
            {
                return Err(StorageError::RevisionConflict {
                    current: revision.screen_revision,
                    summary: format!("{} left this design conversation", revision.screen_id),
                }
                .into());
            }
            Design::require_screen_revision(
                conn,
                project,
                &revision.screen_id,
                revision.screen_revision,
            )
            .await?;
            let current = Design::mockup_head_in(conn, project, &revision.screen_id)
                .await?
                .map_or(0, |head| head.revision);
            if current + 1 != revision.revision {
                return Err(StorageError::RevisionConflict {
                    current,
                    summary: format!("{} was saved meanwhile", revision.screen_id),
                }
                .into());
            }
            revision.created_at = now.clone();
            staged.publish()?;
            sqlx::query(
                "INSERT INTO mockup_revision
                     (project_id,mockup_id,revision,screen_id,screen_revision,
                      design_thread_id,created_at,manifest,task_evidence,summary)
                     VALUES (?,?,?,?,?,?,?,?,?,?)",
            )
            .bind(project.as_str())
            .bind(&revision.mockup_id)
            .bind(revision.revision)
            .bind(&revision.screen_id)
            .bind(revision.screen_revision)
            .bind(thread.as_str())
            .bind(&now)
            .bind(serde_json::to_string(&(
                &revision.files,
                &revision.regions,
            ))?)
            .bind(evidence.get(&revision.screen_id).map(ToString::to_string))
            .bind(serde_json::to_string(&revision.summary)?)
            .execute(&mut *conn)
            .await?;
            let actor = Actor {
                kind: "Thread".into(),
                id: thread.to_string(),
            };
            let card = serde_json::json!({"mockup_id":revision.mockup_id,
                "revision":revision.revision,"screen_id":revision.screen_id});
            Threads::append_entry_in(
                conn,
                &thread,
                NewThreadEntry {
                    kind: ThreadEntryKind::MockupSaved,
                    author: actor.clone(),
                    body: "Mockup saved",
                    refs: &[],
                    card: Some(&card),
                    operation_id: None,
                },
                &now,
            )
            .await?;
            journal(conn, project, &revision, "MockupSaved", actor, &now).await?;
            answer.push(saved);
        }
        CommandContext::record_command(
            conn,
            &ctx,
            "Project",
            project.as_str(),
            "MockupsSaved",
            &serde_json::to_string(&answer)?,
            &now,
        )
        .await?;
        Ok(answer)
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
    ) -> Result<Preparation<MockupRevision, PreparedApproval>, DesignError> {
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
            tokio::task::spawn_blocking(move || Bundle::read(&root, &read).map(drop))
                .await
                .map_err(|_| {
                    StorageError::Unavailable("mockup verification task stopped".into())
                })??;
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
            let person = Actor::user("local");
            journal(conn, &project, &found, "MockupApproved", person, &now).await?;
        }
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
        Ok(found)
    }
}

async fn journal(
    conn: &mut Tx,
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
