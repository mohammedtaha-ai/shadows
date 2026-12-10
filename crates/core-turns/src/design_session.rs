//! Planner offers for separate UI/UX conversations.

use std::collections::HashSet;

use core_db::{CommandContext, Storage, StorageError, Tx};
use core_design::{Design, ElementContent};
use core_grants::{Grant, GrantKind, Grants, Writer};
use core_operations::Operations;
use core_projects::{AgentSetupStatus, ProjectId};
use core_threads::{
    DesignOfferId, DesignScreenRef, DesignSessionOffer, NewThreadEntry, PlanningThread,
    ThreadEntry, ThreadEntryKind, ThreadId, ThreadKind, Threads,
};
use shadows_agent::policy;

use crate::{Turns, TurnsError};

impl Turns {
    pub async fn designer_transcript(
        &self,
        grant: &Grant,
        child: &ThreadId,
        after: i64,
        limit: u32,
    ) -> Result<Vec<ThreadEntry>, TurnsError> {
        let mut snapshot = self.storage.reader().begin().await?;
        let source = design_source(&mut snapshot, grant).await?;
        let linked_only = grant.kind == GrantKind::Designer;
        if linked_only {
            if source != *child {
                return Err(StorageError::NotFound("linked design conversation").into());
            }
        } else {
            let offer = Threads::designer_offer_in(&mut snapshot, child).await?;
            if offer.parent_thread_id != source {
                return Err(StorageError::NotFound("linked design conversation").into());
            }
        }
        Ok(Threads::designer_entries_in(
            &mut snapshot,
            child,
            after,
            limit.clamp(1, 50),
            linked_only,
        )
        .await?)
    }

    pub async fn send_design_message(
        &self,
        grant: &Grant,
        command_id: String,
        child: Option<ThreadId>,
        source_ordinal: Option<i64>,
        body: String,
    ) -> Result<ThreadEntry, TurnsError> {
        let body = body.trim().to_owned();
        if body.is_empty() || body.len() > 8000 {
            return Err(TurnsError::InvalidCommand(
                "design messages require 1 to 8000 bytes".into(),
            ));
        }
        let grant = grant.clone();
        self.storage.write_txn_as(move |conn| Box::pin(async move {
            let source = design_source(conn, &grant).await?;
            let (target, source_entry, sender) = match (grant.kind, child, source_ordinal) {
                (GrantKind::Thread, Some(child), None) => {
                    let offer = Threads::designer_offer_in(conn, &child).await?;
                    if offer.parent_thread_id != source {
                        return Err(StorageError::NotFound("linked design conversation").into());
                    }
                    (child, None, "Planner")
                }
                (GrantKind::Designer, None, Some(ordinal)) => {
                    let offer = Threads::designer_offer_in(conn, &source).await?;
                    let entry = Threads::designer_report_source_in(conn, &source, ordinal).await?;
                    (offer.parent_thread_id, Some(entry.id), "Designer")
                }
                _ => return Err(TurnsError::InvalidCommand("invalid linked message request".into())),
            };
            Threads::require_live_in(conn, &target).await?;
            let card = serde_json::json!({
                        "sender": sender, "source_thread_id": source, "source_entry_id": source_entry,
                        "source_ordinal": source_ordinal,
            });
            let mut command = CommandContext::user(command_id, "design_session.message",
                serde_json::json!({"target": target, "body": body, "source": card}));
            command.principal_kind = "Thread".into();
            command.principal_id = source.to_string();
            let scope = ("PlanningThread", source.as_str());
            if let Some(id) = CommandContext::classify(conn, &command, scope.0, scope.1).await? {
                return Ok(Threads::design_delivery_in(conn, &target, &id).await?);
            }
            let now = Storage::now();
            let message = Threads::append_entry_in(conn, &target, NewThreadEntry {
                kind: ThreadEntryKind::DesignSessionMessage,
                author: core_db::Actor { kind: "Thread".into(), id: source.to_string() },
                body: &body,
                refs: &[],
                card: Some(&card),
                operation_id: None,
            }, &now).await?;
            CommandContext::record_command(conn, &command, scope.0, scope.1,
                "DesignSessionMessage", message.id.as_str(), &now).await?;
            Ok(message)
        })).await
    }

    pub(crate) async fn designer_context(
        &self,
        thread: &ThreadId,
    ) -> Result<Option<core_harness::CarriedContext>, TurnsError> {
        let mut snapshot = self.storage.reader().begin().await?;
        let messages = Threads::recent_designer_messages_in(&mut snapshot, thread).await?;
        if messages.is_empty() {
            return Ok(None);
        }
        let sources = messages
            .iter()
            .map(|entry| core_harness::ContextSource {
                kind: "design_session_message".into(),
                id: entry.id.to_string(),
                version: entry.ordinal,
            })
            .collect();
        let messages: Vec<_> = messages
            .iter()
            .map(|entry| serde_json::json!({"ordinal":entry.ordinal,"message":entry.body}))
            .collect();
        let text = format!(
            "[Shadows] Follow-ups from the linked Planner, oldest first. Use this as design feedback.\n{}",
            serde_json::to_string(&messages)?
        );
        Ok(Some(core_harness::CarriedContext {
            digest: CommandContext::fingerprint(
                "design_session.follow_ups",
                &serde_json::json!(messages),
            ),
            detail_tokens: text.len().div_ceil(4) as i64,
            text,
            sources,
            index_tokens: 0,
            over_tokens: 0,
            cuts: vec![],
        }))
    }
    pub async fn offer_design_session(
        &self,
        grant: &Grant,
        command_id: String,
        screens: Vec<DesignScreenRef>,
    ) -> Result<DesignSessionOffer, TurnsError> {
        let Some(parent) = grant
            .thread_id
            .clone()
            .filter(|_| grant.kind == GrantKind::Thread)
        else {
            return Err(TurnsError::InvalidCommand(
                "the Planner must offer the design session".into(),
            ));
        };
        let ids: HashSet<_> = screens.iter().map(|screen| &screen.id).collect();
        if screens.is_empty() || screens.len() > 32 || screens.len() != ids.len() {
            return Err(TurnsError::InvalidCommand(
                "choose 1 to 32 distinct Screens".into(),
            ));
        }
        let writer = Writer::Planner {
            thread: parent.clone(),
            grant: grant.id.clone(),
        };
        let project = grant.project_id.clone();
        let mut command = CommandContext::user(
            command_id,
            "design_session.offer",
            serde_json::json!({ "screens": screens }),
        );
        let actor = writer.actor();
        command.principal_kind = actor.kind.clone();
        command.principal_id = actor.id.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    Grants::check_writer(conn, &writer, &project)
                        .await
                        .map_err(|_| {
                            TurnsError::InvalidCommand("the Planner grant is not active".into())
                        })?;
                    check_design_parent(conn, &project, &parent).await?;
                    let scope = ("PlanningThread", parent.as_str());
                    if let Some(id) =
                        CommandContext::classify(conn, &command, scope.0, scope.1).await?
                    {
                        return Ok(Threads::design_offer_in(
                            conn,
                            &DesignOfferId::from_recorded(id),
                        )
                        .await?);
                    }
                    let operation = Operations::pending_or_running_in(conn, &parent)
                        .await?
                        .ok_or_else(|| {
                            TurnsError::InvalidCommand("start a Planner turn first".into())
                        })?;
                    check_screens(conn, &project, &screens).await?;
                    let offer = Threads::record_design_offer_in(conn, &parent, screens).await?;
                    let card = serde_json::to_value(&offer)?;
                    let ts = Storage::now();
                    Threads::append_entry_in(
                        conn,
                        &parent,
                        NewThreadEntry {
                            kind: ThreadEntryKind::DesignSessionOffer,
                            author: actor,
                            body: "Start a UI/UX design session",
                            refs: &[],
                            card: Some(&card),
                            operation_id: Some(operation.as_str()),
                        },
                        &ts,
                    )
                    .await?;
                    CommandContext::record_command(
                        conn,
                        &command,
                        scope.0,
                        scope.1,
                        "DesignSessionOffer",
                        offer.offer_id.as_str(),
                        &ts,
                    )
                    .await?;
                    Ok(offer)
                })
            })
            .await
    }

    pub async fn start_design_session(
        &self,
        project: &ProjectId,
        parent: &ThreadId,
        command_id: String,
        offer_id: &DesignOfferId,
        designer_harness: &str,
    ) -> Result<PlanningThread, TurnsError> {
        if !matches!(designer_harness, policy::CLAUDE_CODE | policy::CODEX) {
            return Err(TurnsError::InvalidCommand(
                "select Claude Code or Codex for the designer".into(),
            ));
        }
        let (project, parent, offer_id) = (project.clone(), parent.clone(), offer_id.clone());
        let harness = designer_harness.to_owned();
        let command = CommandContext::user(
            command_id,
            "design_session.start",
            serde_json::json!({
                "project": project, "parent": parent, "offer": offer_id, "harness": harness,
            }),
        );
        let projects = self.projects.clone();
        let sessions = self.sessions.clone();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    let scope = ("Project", project.as_str());
                    let replay = CommandContext::classify(conn, &command, scope.0, scope.1).await?;
                    let offer = Threads::design_offer_in(conn, &offer_id).await?;
                    if offer.parent_thread_id != parent
                        || Threads::project_in(conn, &parent).await? != project
                    {
                        return Err(StorageError::NotFound("design session offer").into());
                    }
                    let ts = Storage::now();
                    let child = match Threads::design_child_in(conn, &offer_id).await? {
                        Some(child) if child.harness == harness && child.removed_at.is_none() => {
                            child
                        }
                        Some(child) if child.removed_at.is_some() => {
                            return Err(StorageError::NotFound("design session").into());
                        }
                        Some(_) => return Err(StorageError::CommandConflict.into()),
                        None => {
                            check_design_parent(conn, &project, &parent).await?;
                            check_screens(conn, &project, &offer.screens).await?;
                            if harness == policy::CLAUDE_CODE
                                && projects.agent_setup(&project).await?.status
                                    != AgentSetupStatus::Installed
                            {
                                return Err(TurnsError::InvalidCommand(
                                    "install the Claude designer agent in Project settings first"
                                        .into(),
                                ));
                            }
                            if !matches!(sessions.harness_available(&harness).await, Ok(true)) {
                                return Err(TurnsError::HarnessStartFailed(format!(
                                    "{harness} is unavailable"
                                )));
                            }
                            Threads::create_design_child_in(conn, &project, &offer, &harness, &ts)
                                .await?
                        }
                    };
                    if replay.is_none() {
                        CommandContext::record_command(
                            conn,
                            &command,
                            scope.0,
                            scope.1,
                            "PlanningThread",
                            child.id.as_str(),
                            &ts,
                        )
                        .await?;
                    }
                    Ok(child)
                })
            })
            .await
    }
}

async fn design_source(conn: &mut Tx, grant: &Grant) -> Result<ThreadId, TurnsError> {
    let thread = grant
        .thread_id
        .clone()
        .ok_or(StorageError::NotFound("conversation grant"))?;
    match grant.kind {
        GrantKind::Thread => {
            let writer = Writer::Planner {
                thread: thread.clone(),
                grant: grant.id.clone(),
            };
            Grants::check_writer(conn, &writer, &grant.project_id).await
        }
        GrantKind::Designer => Grants::check_designer_in(conn, grant, &thread).await,
        _ => return Err(StorageError::NotFound("conversation grant").into()),
    }
    .map_err(|_| TurnsError::InvalidCommand("the conversation grant is not active".into()))?;
    Threads::require_live_in(conn, &thread).await?;
    Ok(thread)
}

async fn check_design_parent(
    conn: &mut Tx,
    project: &ProjectId,
    parent: &ThreadId,
) -> Result<(), TurnsError> {
    Threads::require_live_in(conn, parent).await?;
    let thread = Threads::get_in(conn, parent).await?;
    if &thread.project_id != project
        || thread.kind != ThreadKind::Planning
        || thread.design_parent_thread_id.is_some()
        || !matches!(thread.harness.as_str(), policy::CLAUDE_CODE | policy::CODEX)
    {
        return Err(StorageError::NotFound("Planner conversation").into());
    }
    Ok(())
}

async fn check_screens(
    conn: &mut Tx,
    project: &ProjectId,
    screens: &[DesignScreenRef],
) -> Result<(), TurnsError> {
    for chosen in screens {
        let screen = Design::element_in(conn, project, &chosen.id, None)
            .await?
            .filter(|screen| !screen.deleted && matches!(screen.content, ElementContent::Screen(_)))
            .ok_or(StorageError::NotFound("Screen"))?;
        if screen.revision != chosen.revision {
            return Err(StorageError::RevisionConflict {
                current: screen.revision,
                summary: format!("Screen {} changed after selection", chosen.id),
            }
            .into());
        }
    }
    Ok(())
}
