//! Design conversation MCP translation.

use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{Grant, OfferedScreen};

use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct OfferTask {
    workflow_id: String,
    version: i64,
    task: u32,
}
#[derive(serde::Deserialize, schemars::JsonSchema)]
struct ScreenRef {
    #[serde(default)]
    task: Option<OfferTask>,
    id: String,
    revision: i64,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct OfferArgs {
    command_id: String,
    screens: Vec<ScreenRef>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct TranscriptArgs {
    child_thread_id: String,
    #[serde(default)]
    after_ordinal: i64,
    #[serde(default)]
    limit: Option<u32>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct FollowUpArgs {
    command_id: String,
    child_thread_id: String,
    message: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct ReportArgs {
    command_id: String,
    source_ordinal: i64,
    message: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct SuggestArgs {
    command_id: String,
    reason: String,
    candidates: Vec<Candidate>,
}
#[derive(serde::Deserialize, schemars::JsonSchema)]
struct Candidate {
    screen: ScreenRef,
    task: Option<OfferTask>,
}

#[tool_router(router = design_session_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Suggest eligible additional Screens. This creates a review card. Wait for \
                       the person to confirm before saving."
    )]
    async fn design_target_suggest(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<SuggestArgs>,
    ) -> CallToolResult {
        let candidates = args
            .candidates
            .into_iter()
            .map(|c| shadows_core::ScreenScope {
                screen: shadows_core::DesignScreenRef {
                    id: c.screen.id,
                    revision: c.screen.revision,
                },
                task: c.task.map(|t| shadows_core::DesignTaskRef {
                    workflow_id: t.workflow_id,
                    version: t.version,
                    task: t.task,
                }),
            })
            .collect();
        answer(
            self.core
                .turns()
                .suggest_design_targets(&grant, args.command_id, candidates, args.reason)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Read your linked design conversation after an ordinal, including direct \
                       messages, designer responses and Planner follow-ups. From the designer, \
                       only the current child is readable."
    )]
    async fn design_session_transcript(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TranscriptArgs>,
    ) -> CallToolResult {
        let child = shadows_core::ThreadId::from_recorded(args.child_thread_id);
        answer(
            self.core
                .turns()
                .designer_transcript(&grant, &child, args.after_ordinal, args.limit.unwrap_or(20))
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Send a follow-up to your linked UI/UX conversation. The designer can read \
                       it on their next turn."
    )]
    async fn design_session_follow_up(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<FollowUpArgs>,
    ) -> CallToolResult {
        let child = shadows_core::ThreadId::from_recorded(args.child_thread_id);
        answer(
            self.core
                .turns()
                .send_design_message(&grant, args.command_id, Some(child), None, args.message)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Post a report in your parent Planner conversation. Link it to a visible \
                       entry in this design conversation by ordinal. A report does not start an \
                       automatic turn."
    )]
    async fn design_session_report(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ReportArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .turns()
                .send_design_message(
                    &grant,
                    args.command_id,
                    None,
                    Some(args.source_ordinal),
                    args.message,
                )
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Offer a fresh linked UI/UX design conversation for the chosen Screen \
                       revisions. For a Draft include task: {workflow_id, version, task} on each \
                       matching Screen. The person starts it from a card."
    )]
    async fn design_session_offer(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<OfferArgs>,
    ) -> CallToolResult {
        let screens = args
            .screens
            .into_iter()
            .map(|screen| OfferedScreen {
                task: screen.task.map(|t| shadows_core::DesignTaskRef {
                    workflow_id: t.workflow_id,
                    version: t.version,
                    task: t.task,
                }),
                workflow_revision: None,
                id: screen.id,
                revision: screen.revision,
            })
            .collect();
        answer(
            self.core
                .turns()
                .offer_design_session(&grant, args.command_id, screens)
                .await
                .map_err(Refusal::from),
        )
    }
}
