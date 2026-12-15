use crate::{TaskEvidence, Turns, TurnsError, design_targets::Evidence};
use core_db::{StorageError, Tx};
use core_design::{Design, MockupRevision, Preparation, SaveMockup};
use core_grants::Grant;
use core_threads::{DesignOrigin, DesignScreenRef, ScreenScope, ThreadId, Threads};

impl Turns {
    pub async fn mockup_targets_for(
        &self,
        grant: &Grant,
    ) -> Result<Vec<serde_json::Value>, TurnsError> {
        let targets = self.design.mockup_targets_for(grant).await?;
        let mut tx = self.storage.reader().begin().await?;
        let thread = Threads::get_in(
            &mut tx,
            grant
                .thread_id
                .as_ref()
                .ok_or(StorageError::NotFound("designer"))?,
        )
        .await?;
        let ev = Evidence::load(&mut tx, &grant.project_id).await?;
        let mut result = vec![];
        for target in targets {
            let mut item = serde_json::to_value(&target)?;
            if let Some(binding) = thread.targets.iter().find(|s| {
                s.screen.id == target.screen.id && s.screen.revision == target.screen.revision
            }) {
                let tasks = ev.matches(
                    &binding.screen,
                    binding.task.as_ref(),
                    thread.design_origin == Some(DesignOrigin::Linked),
                );
                if let Some(d) = tasks.iter().find(|t| t.state == "Draft") {
                    item["workflow_revision"] = d.workflow_revision.into();
                }
                item["tasks"] = serde_json::to_value(tasks)?;
                result.push(item);
            }
        }
        Ok(result)
    }

    pub async fn save_mockup_for(
        &self,
        grant: &Grant,
        id: String,
        input: SaveMockup,
        workflow_revision: Option<i64>,
    ) -> Result<MockupRevision, TurnsError> {
        let prepared = match self
            .design
            .prepare_mockup_for(grant, id, input, workflow_revision)
            .await?
        {
            Preparation::Replay(saved) => return Ok(*saved),
            Preparation::Ready(x) => x,
        };
        let thread = grant
            .thread_id
            .clone()
            .ok_or(StorageError::NotFound("designer"))?;
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let row = Threads::get_in(tx, &thread).await?;
                    let scope = row
                        .targets
                        .iter()
                        .find(|t| t.screen == prepared.screen)
                        .ok_or(StorageError::NotFound("design target"))?;
                    let facts = Evidence::load(tx, &row.project_id)
                        .await?
                        .require(
                            tx,
                            &row.project_id,
                            scope,
                            row.design_origin == Some(DesignOrigin::Linked),
                        )
                        .await?;
                    if let Some(d) = facts.iter().find(|t| t.state == "Draft")
                        && Some(d.workflow_revision) != workflow_revision
                    {
                        return Err(StorageError::RevisionConflict {
                            current: d.workflow_revision,
                            summary: "Draft changed. Refresh mockup_targets before saving.".into(),
                        }
                        .into());
                    }
                    Ok(
                        Design::publish_mockup_in(tx, prepared, &serde_json::to_value(facts)?)
                            .await?,
                    )
                })
            })
            .await
    }

    pub async fn approve_mockup(
        &self,
        p: &core_projects::ProjectId,
        id: &str,
        revision: i64,
        expected: i64,
        command_id: String,
    ) -> Result<MockupRevision, TurnsError> {
        let prepared = match self
            .design
            .prepare_approval(p, id, revision, expected, command_id)
            .await?
        {
            Preparation::Replay(saved) => return Ok(*saved),
            Preparation::Ready(x) => x,
        };
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let read = &prepared.read;
                    if read.approved_at.is_none() {
                        let ev = Evidence::load(tx, &read.project_id).await?;
                        let saved = Self::saved_tasks(tx, read).await?;
                        let linked = Threads::get_in(tx, &read.design_thread_id)
                            .await?
                            .design_origin
                            == Some(DesignOrigin::Linked);
                        let screen = DesignScreenRef {
                            id: read.screen_id.clone(),
                            revision: read.screen_revision,
                        };
                        let mut scope = ScreenScope { screen, task: None };
                        if !saved.is_empty() {
                            let matching = saved.iter().find(|t| {
                                !ev.matches(&scope.screen, Some(&t.binding), linked)
                                    .is_empty()
                            });
                            scope.task = Some(
                                matching
                                    .ok_or_else(|| {
                                        TurnsError::InvalidCommand(
                                            "The original task no longer matches this design"
                                                .into(),
                                        )
                                    })?
                                    .binding
                                    .clone(),
                            )
                        }
                        ev.require(tx, &read.project_id, &scope, linked).await?;
                    }
                    Ok(Design::approve_mockup_in(tx, prepared).await?)
                })
            })
            .await
    }
    pub(crate) async fn saved_tasks(
        tx: &mut Tx,
        m: &MockupRevision,
    ) -> Result<Vec<TaskEvidence>, TurnsError> {
        let raw = Design::saved_evidence_in(tx, &m.project_id, &m.mockup_id, m.revision).await?;
        Ok(serde_json::from_str(raw.as_deref().unwrap_or("[]"))?)
    }
    pub(crate) async fn reject_design_focus(
        &self,
        thread: &ThreadId,
        turn: &crate::SendTurn,
    ) -> Result<(), TurnsError> {
        if turn.plan.is_some() || turn.focus.is_some() {
            let mut tx = self.storage.reader().begin().await?;
            if Threads::is_designer_in(&mut tx, thread).await? {
                return Err(TurnsError::InvalidCommand(
                    "Designers use Screen targets".into(),
                ));
            }
        }
        Ok(())
    }
}
