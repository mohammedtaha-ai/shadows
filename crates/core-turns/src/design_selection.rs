//! Person-confirmed target changes for standalone designers.
use crate::{Turns, TurnsError, store::TurnsStore};
use core_db::{Actor, CommandContext, JournalEntry, Storage, StorageError, Tx};
use core_grants::{Grant, Grants};
use core_operations::Operations;
use core_threads::{
    DesignOrigin, NewThreadEntry, PlanningThread, ScreenScope, ThreadEntryKind, ThreadId, Threads,
};
use serde_json::{Value, json};

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct SetDesignTargets {
    pub command_id: String,
    pub expected_scope_revision: i64,
    pub targets: Vec<ScreenScope>,
    pub suggestion_entry_id: Option<String>,
}

async fn standalone(tx: &mut Tx, id: &ThreadId) -> Result<PlanningThread, TurnsError> {
    let t = Threads::get_in(tx, id).await?;
    if t.removed_at.is_some() || t.design_origin != Some(DesignOrigin::Standalone) {
        return Err(TurnsError::InvalidCommand(
            "Only a live independent designer has an editable selection.".into(),
        ));
    }
    core_projects::Projects::require_live_in(tx, &t.project_id).await?;
    Ok(t)
}
impl Turns {
    pub async fn set_design_targets(
        &self,
        id: ThreadId,
        mut req: SetDesignTargets,
    ) -> Result<PlanningThread, TurnsError> {
        Self::normalize_targets(&mut req.targets)?;
        let ctx = CommandContext::user(
            req.command_id,
            "design.targets",
            json!({"thread":id,"targets":req.targets,
                "revision":req.expected_scope_revision,
                "suggestion":req.suggestion_entry_id}),
        );
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let row = standalone(tx, &id).await?;
                    if CommandContext::classify(tx, &ctx, "Thread", id.as_str())
                        .await?
                        .is_some()
                    {
                        return Ok(row);
                    }
                    if Operations::pending_or_running_in(tx, &id).await?.is_some()
                        || TurnsStore::has_waiting_in(tx, &id).await?
                    {
                        return Err(TurnsError::ThreadBusy);
                    }
                    if row.scope_revision != Some(req.expected_scope_revision) {
                        return Err(StorageError::RevisionConflict {
                            current: row.scope_revision.unwrap_or_default(),
                            summary: "Design target selection changed".into(),
                        }
                        .into());
                    }
                    Self::validate_targets(tx, &row.project_id, &req.targets, false).await?;
                    let now = Storage::now();
                    if let Some(entry) = req.suggestion_entry_id {
                        let card = Threads::suggestion_in(tx, &id, &entry).await?;
                        let candidates: Vec<ScreenScope> =
                            serde_json::from_value(card["candidates"].clone())?;
                        if card["base_scope_revision"] != req.expected_scope_revision
                            || req.targets.len() <= row.targets.len()
                            || row.targets.iter().any(|s| !req.targets.contains(s))
                            || req
                                .targets
                                .iter()
                                .any(|s| !row.targets.contains(s) && !candidates.contains(s))
                        {
                            return Err(TurnsError::InvalidCommand(
                                "Review the current suggestion".into(),
                            ));
                        }
                        Threads::resolve_suggestion_in(tx, &id, &entry, "confirmed", &now).await?;
                    }
                    let updated = if row.targets == req.targets {
                        row
                    } else {
                        let updated = Threads::set_design_targets_in(tx, &id, &req.targets).await?;
                        JournalEntry::append_event(
                            tx,
                            JournalEntry::new("DesignTargetsChanged", Actor::user("local"))
                                .with_project(updated.project_id.as_str())
                                .with_thread(id.as_str())
                                .with_payload(json!({
                                    "project_id":updated.project_id,
                                    "thread_id":id,
                                    "scope_revision":updated.scope_revision
                                })),
                            &now,
                        )
                        .await?;
                        updated
                    };
                    CommandContext::record_command(
                        tx,
                        &ctx,
                        "Thread",
                        id.as_str(),
                        "PlanningThread",
                        id.as_str(),
                        &now,
                    )
                    .await?;
                    Ok(updated)
                })
            })
            .await
    }

    pub async fn suggest_design_targets(
        &self,
        g: &Grant,
        command_id: String,
        mut candidates: Vec<ScreenScope>,
        reason: String,
    ) -> Result<Value, TurnsError> {
        Self::normalize_targets(&mut candidates)?;
        let reason = reason.trim().to_owned();
        if reason.is_empty() || reason.len() > 2000 || candidates.is_empty() {
            return Err(TurnsError::InvalidCommand(
                "Choose Screens and give a short reason.".into(),
            ));
        }
        let id = g
            .thread_id
            .clone()
            .ok_or(StorageError::NotFound("designer"))?;
        let mut ctx = CommandContext::user(
            command_id,
            "design.suggest",
            json!({"candidates":candidates,"reason":reason,"id":id}),
        );
        ctx.principal_kind = "Thread".into();
        ctx.principal_id = id.to_string();
        let g = g.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    let t = standalone(tx, &id).await?;
                    Grants::check_designer_in(tx, &g, &id)
                        .await
                        .map_err(|e| TurnsError::InvalidCommand(e.to_string()))?;
                    if let Some(out) =
                        CommandContext::classify(tx, &ctx, "Thread", id.as_str()).await?
                    {
                        return Ok(serde_json::from_str(&out)?);
                    }
                    if candidates.len() + t.targets.len() > 32
                        || candidates
                            .iter()
                            .any(|c| t.targets.iter().any(|s| s.screen.id == c.screen.id))
                    {
                        return Err(TurnsError::InvalidCommand(
                            "Suggest only new targets within the limit of 32.".into(),
                        ));
                    }
                    Self::validate_targets(tx, &t.project_id, &candidates, false).await?;
                    let card = json!({
                    "base_scope_revision":t.scope_revision,"reason":reason,
                    "candidates":candidates,"status":"pending","source_thread_id":id});
                    let ts = Storage::now();
                    let entry = Threads::append_entry_in(
                        tx,
                        &id,
                        NewThreadEntry {
                            kind: ThreadEntryKind::DesignTargetSuggestion,
                            author: Actor {
                                kind: "Thread".into(),
                                id: id.to_string(),
                            },
                            body: &reason,
                            refs: &[],
                            card: Some(&card),
                            operation_id: None,
                        },
                        &ts,
                    )
                    .await?;
                    let result =
                        json!({"entry_id":entry.id,"base_scope_revision":t.scope_revision});
                    CommandContext::record_command(
                        tx,
                        &ctx,
                        "Thread",
                        id.as_str(),
                        "DesignTargetSuggestion",
                        &result.to_string(),
                        &ts,
                    )
                    .await?;
                    Ok(result)
                })
            })
            .await
    }

    pub async fn dismiss_suggestion(
        &self,
        id: ThreadId,
        entry: String,
        command_id: String,
    ) -> Result<Value, TurnsError> {
        let ctx =
            CommandContext::user(command_id, "design.dismiss", json!({"id":id,"entry":entry}));
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    standalone(tx, &id).await?;
                    if let Some(out) =
                        CommandContext::classify(tx, &ctx, "Thread", id.as_str()).await?
                    {
                        return Ok(serde_json::from_str(&out)?);
                    }
                    let ts = Storage::now();
                    Threads::resolve_suggestion_in(tx, &id, &entry, "dismissed", &ts).await?;
                    let result = json!({"entry_id":entry,"status":"dismissed"});
                    CommandContext::record_command(
                        tx,
                        &ctx,
                        "Thread",
                        id.as_str(),
                        "DesignTargetSuggestion",
                        &result.to_string(),
                        &ts,
                    )
                    .await?;
                    Ok(result)
                })
            })
            .await
    }
}
