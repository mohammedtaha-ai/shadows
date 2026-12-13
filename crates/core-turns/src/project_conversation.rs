//! Person-initiated project conversations. Linked sessions start through their offer.
use crate::{Turns, TurnsError, design_targets::Evidence};
use core_db::{CommandContext, Storage, Tx};
use core_projects::{AgentSetupStatus, ProjectId, Projects};
use core_threads::{PlanningThread, ScreenScope, ThreadId, Threads};
use shadows_agent::policy;

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct CreateThread {
    pub command_id: String,
    pub title: String,
    pub harness: Option<String>,
    pub profile: Option<String>,
    pub agent_role: Option<String>,
    #[serde(default)]
    pub targets: Vec<ScreenScope>,
}
impl Turns {
    pub(crate) fn normalize_targets(targets: &mut [ScreenScope]) -> Result<(), TurnsError> {
        targets.sort_by(|a, b| a.screen.id.cmp(&b.screen.id));
        if targets.len() > 32 || targets.windows(2).any(|w| w[0].screen.id == w[1].screen.id) {
            return Err(TurnsError::InvalidCommand(
                "Choose up to 32 distinct Screens".into(),
            ));
        }
        Ok(())
    }
    pub(crate) async fn validate_targets(
        tx: &mut Tx,
        p: &ProjectId,
        targets: &[ScreenScope],
        creating: bool,
    ) -> Result<(), TurnsError> {
        let evidence = Evidence::load(tx, p).await?;
        for s in targets {
            evidence.require(tx, p, s, false).await?;
        }
        if creating && targets.is_empty() && !evidence.standalone_available(tx, p).await? {
            return Err(TurnsError::InvalidCommand(
                "A designer needs a matching approved task".into(),
            ));
        }
        Ok(())
    }

    pub async fn create_project_conversation(
        &self,
        threads: &Threads,
        p: &ProjectId,
        mut input: CreateThread,
    ) -> Result<PlanningThread, TurnsError> {
        if input.agent_role.as_deref().unwrap_or("planner") == "planner" {
            if !input.targets.is_empty()
                || (input.agent_role.is_some()
                    && (input.profile.is_some() || input.harness.as_deref() == Some(policy::AYLUL)))
            {
                return Err(TurnsError::InvalidCommand(
                    "Invalid Planner profile or targets".into(),
                ));
            }
            return Ok(threads
                .create(
                    input.command_id,
                    p,
                    &input.title,
                    input.harness.as_deref(),
                    input.profile.as_deref(),
                )
                .await?);
        }
        let harness = input.harness.unwrap_or_default();
        if input.agent_role.as_deref() != Some("ui_ux")
            || input.profile.is_some()
            || !matches!(harness.as_str(), policy::CODEX | policy::CLAUDE_CODE)
        {
            return Err(TurnsError::InvalidCommand(
                "Unknown role or incompatible CLI".into(),
            ));
        }
        Self::normalize_targets(&mut input.targets)?;
        let ctx = CommandContext::user(
            input.command_id,
            "thread.create",
            serde_json::json!({"project":p,"title":input.title,"harness":harness,
                "agent_role":"ui_ux","targets":input.targets}),
        );
        let mut read = self.storage.reader().begin().await?;
        if let Some(id) = CommandContext::classify(&mut read, &ctx, "Project", p.as_str()).await? {
            return Ok(Threads::get_in(&mut read, &ThreadId::from_recorded(id)).await?);
        }
        read.commit().await?;
        if harness == policy::CLAUDE_CODE
            && self.projects.agent_setup(p).await?.status != AgentSetupStatus::Installed
        {
            return Err(TurnsError::InvalidCommand(
                "Install the Claude UI/UX agent in Project settings".into(),
            ));
        }
        if !self.sessions.harness_available(&harness).await? {
            return Err(TurnsError::HarnessStartFailed("CLI unavailable".into()));
        }
        let p = p.clone();
        self.storage
            .write_txn_as(move |tx| {
                Box::pin(async move {
                    if let Some(id) =
                        CommandContext::classify(tx, &ctx, "Project", p.as_str()).await?
                    {
                        return Ok(Threads::get_in(tx, &ThreadId::from_recorded(id)).await?);
                    }
                    Projects::harness_fits_in(tx, &p, &harness).await?;
                    Self::validate_targets(tx, &p, &input.targets, true).await?;
                    let thread = Threads::create_designer_in(
                        tx,
                        &p,
                        &input.title,
                        &harness,
                        &input.targets,
                        &Storage::now(),
                    )
                    .await?;
                    CommandContext::record_command(
                        tx,
                        &ctx,
                        "Project",
                        p.as_str(),
                        "PlanningThread",
                        thread.id.as_str(),
                        &Storage::now(),
                    )
                    .await?;
                    Ok(thread)
                })
            })
            .await
    }
}
