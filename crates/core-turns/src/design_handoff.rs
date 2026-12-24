//! A person can deliver a reference without running the Planner.
use crate::{QueuedMessageId, Turns, TurnsError};
use core_db::{Actor, CommandContext, Storage, StorageError};
use core_design::Design;
use core_projects::{ProjectId, Projects};
use core_threads::{NewThreadEntry, ThreadEntryKind, ThreadId, Threads};
use serde::{Deserialize, Serialize};
use serde_json::json;
use shadows_agent::{TurnSettings, policy};
use utoipa::ToSchema;

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PlannerDestination {
    Existing { thread_id: ThreadId },
    New { harness: String },
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HandoffQuestion {
    text: String,
    model: String,
    mode: String,
    #[schema(required)]
    effort: Option<String>,
}
#[derive(Serialize, Deserialize, ToSchema, Default, PartialEq, Copy, Clone)]
#[serde(rename_all = "snake_case")]
pub enum HandoffAction {
    #[default]
    Reference,
    Ask,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DesignHandoff {
    command_id: String,
    destination: PlannerDestination,
    note: Option<String>,
    #[serde(default)]
    action: HandoffAction,
    question: Option<HandoffQuestion>,
}
#[derive(Serialize, Deserialize, ToSchema)]
pub struct HandoffAsk {
    command_id: String,
    prompt: String,
    model: String,
    mode: String,
    #[schema(required)]
    effort: Option<String>,
}
#[derive(Serialize, Deserialize, ToSchema)]
pub struct HandoffResult {
    thread_id: ThreadId,
    entry_id: String,
    mockup_id: String,
    revision: i64,
    action: HandoffAction,
    ask: Option<HandoffAsk>,
}

impl Turns {
    pub async fn handoff_design(
        &self,
        p: ProjectId,
        id: String,
        revision: i64,
        input: DesignHandoff,
    ) -> Result<HandoffResult, TurnsError> {
        let DesignHandoff {
            command_id,
            destination,
            note,
            action,
            mut question,
        } = input;
        let note = note.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(q) = &mut question {
            q.text = q.text.trim().to_string();
        }
        let ctx = CommandContext::user(
            command_id,
            "mockup.handoff",
            json!({
                "project":p,"id":id,"revision":revision,"destination":destination,
                "note":note,"action":action,"question":question
            }),
        );
        // A cold protocol check or an in-progress catalog probe may await a
        // subprocess. Release the reader before either and reserve the writer
        // only for the final identity checks and the atomic card publication.
        let mut read = self.storage.reader().begin().await?;
        Projects::require_live_in(&mut read, &p).await?;
        if let Some(out) = CommandContext::classify(&mut read, &ctx, "Project", p.as_str()).await? {
            return Ok(serde_json::from_str(&out)?);
        }
        let saved = Design::mockup_revision_in(&mut read, &p, &id, revision).await?;
        if saved.approved_at.is_none() {
            return Err(TurnsError::InvalidCommand(
                "Approve this revision first.".into(),
            ));
        }
        let selected_harness = match &destination {
            PlannerDestination::Existing { thread_id } => {
                Self::check_design_parent(&mut read, &p, thread_id).await?;
                Threads::get_in(&mut read, thread_id).await?.harness
            }
            PlannerDestination::New { harness } => harness.clone(),
        };
        read.commit().await?;
        let available = if matches!(destination, PlannerDestination::New { .. }) {
            matches!(
                selected_harness.as_str(),
                policy::CLAUDE_CODE | policy::CODEX
            ) && self.sessions.harness_available(&selected_harness).await?
        } else {
            true
        };
        let cached = if question.is_some() && available {
            self.sessions.cached_catalog(&selected_harness).await
        } else {
            None
        };
        let sessions = self.sessions.clone();
        let projects = self.projects.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    Projects::require_live_in(tx, &p).await?;
                    if let Some(out) =
                        CommandContext::classify(tx, &ctx, "Project", p.as_str()).await?
                    {
                        return Ok(serde_json::from_str(&out)?);
                    }
                    if (action == HandoffAction::Ask) != question.is_some()
                        || note.as_ref().is_some_and(|n| n.len() > 4000)
                    {
                        return Err(TurnsError::InvalidCommand(
                            "Review the action, note and question.".into(),
                        ));
                    }
                    let saved = Design::mockup_revision_in(tx, &p, &id, revision).await?;
                    if saved.approved_at.is_none() {
                        return Err(TurnsError::InvalidCommand(
                            "Approve this revision first.".into(),
                        ));
                    }
                    let current = Design::element_in(tx, &p, &saved.screen_id, None)
                        .await?
                        .filter(|e| !e.deleted)
                        .ok_or(StorageError::NotFound("Screen"))?;
                    if current.revision != saved.screen_revision {
                        return Err(StorageError::RevisionConflict {
                            current: current.revision,
                            summary: "The Screen has changed.".into(),
                        }
                        .into());
                    }
                    let ts = Storage::now();
                    let thread_id = match destination {
                        PlannerDestination::Existing { thread_id } => {
                            Self::check_design_parent(tx, &p, &thread_id).await?;
                            thread_id
                        }
                        PlannerDestination::New { harness } => {
                            if !available {
                                return Err(TurnsError::InvalidCommand(
                                    "Choose an available Planner CLI.".into(),
                                ));
                            }
                            Threads::handoff_planner_in(tx, &p, &harness, &ts).await?
                        }
                    };
                    let tasks = Self::saved_tasks(tx, &saved).await?;
                    let mut card = json!({"thread_id":thread_id,"mockup_id":id,"revision":revision,
                                "screen":{"id":saved.screen_id,"revision":saved.screen_revision},
                                "screen_name":saved.screen_name,
                                "design":saved.digest(),
                                "source_thread_id":saved.design_thread_id,
                                "tasks":tasks,"note":note,"action":action});
                    let ask = if let Some(q) = question {
                        let harness = Threads::get_in(tx, &thread_id).await?.harness;
                        if harness != selected_harness {
                            return Err(TurnsError::InvalidCommand(
                                "The Planner CLI changed. Review the settings again.".into(),
                            ));
                        }
                        if q.text.is_empty()
                            || q.text.starts_with('/')
                            || q.text.len() > 8000
                            || q.model.trim().is_empty()
                            || q.mode.trim().is_empty()
                        {
                            return Err(TurnsError::InvalidCommand(
                                "Provide an ordinary Planner question and explicit settings."
                                    .into(),
                            ));
                        }
                        let settings = TurnSettings {
                            model: q.model,
                            mode: q.mode,
                            effort: q.effort,
                        };
                        if !projects
                            .allowed_modes(&p, &harness)
                            .await?
                            .contains(&settings.mode)
                        {
                            return Err(TurnsError::ModeNotAllowed(settings.mode));
                        }
                        let supported = if let Some(offer) = sessions
                            .offered(&thread_id)
                            .await
                            .filter(|o| o.current.model == settings.model)
                        {
                            offer.refusal(&harness, &settings).is_none()
                        } else {
                            cached.is_some_and(|c| {
                                c.models.iter().any(|m| {
                                    m.id == settings.model
                                        && settings.effort.as_ref().map_or(
                                            m.efforts.is_empty(),
                                            |effort| {
                                                m.efforts
                                                    .iter()
                                                    .any(|e| e.enabled && e.id == *effort)
                                            },
                                        )
                                })
                            })
                        };
                        if !supported {
                            return Err(TurnsError::InvalidCommand(
                                "Refresh Planner choices and review the model and effort.".into(),
                            ));
                        }
                        let ask = HandoffAsk {
                            command_id: format!("handoff:{}", uuid::Uuid::new_v4()),
                            prompt: format!(
                                "{}\n\n[Shadows] Approved design reference: {} v{} of {}",
                                q.text, id, revision, saved.screen_id
                            ),
                            model: settings.model,
                            mode: settings.mode,
                            effort: settings.effort,
                        };
                        card["ask"] = json!(ask);
                        Some(ask)
                    } else {
                        None
                    };
                    let body = format!(
                        "Approved design for {} r{} · v{}",
                        saved.screen_id, saved.screen_revision, revision
                    );
                    let entry = Threads::append_entry_in(
                        tx,
                        &thread_id,
                        NewThreadEntry {
                            kind: ThreadEntryKind::DesignHandoff,
                            author: Actor::user("local"),
                            body: &body,
                            refs: &[],
                            card: Some(&card),
                            operation_id: None,
                        },
                        &ts,
                    )
                    .await?;
                    let result = HandoffResult {
                        thread_id,
                        entry_id: entry.id.to_string(),
                        mockup_id: id,
                        revision,
                        action,
                        ask,
                    };
                    CommandContext::record_command(
                        tx,
                        &ctx,
                        "Project",
                        p.as_str(),
                        "DesignHandoff",
                        &serde_json::to_string(&result)?,
                        &ts,
                    )
                    .await?;
                    Ok(result)
                })
            })
            .await
    }

    pub(crate) async fn planner_delivery_context(
        &self,
        thread: &ThreadId,
        p: &ProjectId,
        queued: Option<&QueuedMessageId>,
        person: bool,
    ) -> Result<Option<core_harness::CarriedContext>, TurnsError> {
        let mut context = self.planning_context(thread, p).await?;
        let Some(c) = context.as_mut().filter(|_| person) else {
            return Ok(context);
        };
        let before = match queued {
            Some(id) => Some(
                self.store
                    .queued_message(thread, id)
                    .await?
                    .ok_or(TurnsError::QueuedMessageGone)?
                    .created_at,
            ),
            None => None,
        };
        let mut tx = self.storage.reader().begin().await?;
        let cards = Threads::design_references_in(&mut tx, thread, before.as_deref()).await?;
        if cards.is_empty() {
            return Ok(context);
        }
        let heard = core_harness::Harness::heard_design_references_in(&mut tx, thread).await?;
        let mut pending = Vec::new();
        for entry in cards {
            if !heard.contains(entry.id.as_str()) {
                c.sources.push(core_harness::ContextSource {
                    kind: "design_handoff".into(),
                    id: entry.id.to_string(),
                    version: entry.ordinal,
                });
                pending.push(entry.card);
            }
        }
        if !pending.is_empty() {
            let text = format!(
                "\n[Shadows] Approved design references for consideration. No automatic plan \
                 changes or execution. {}",
                json!(pending)
            );
            c.detail_tokens += text.len().div_ceil(4) as i64;
            c.text.push_str(&text);
            c.digest =
                CommandContext::fingerprint("planning.design", &json!([c.digest, c.sources]));
        }
        Ok(context)
    }
}
