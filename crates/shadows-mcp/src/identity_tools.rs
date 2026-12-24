//! The project identity's translation for the agents that design.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{Grant, Identity, IdentityContent, IdentityInput};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct IdentityPutArgs {
    command_id: String,
    /// A short name for this direction, such as "Calm green".
    #[serde(default)]
    label: String,
    content: IdentityContent,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct IdentityGetArgs {
    /// A version; the approved one, or the newest draft, when left out.
    version: Option<i64>,
}

#[tool_router(router = identity_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Write a version of the project's identity: name and voice, colours by role \
            for light and dark, Arabic and Latin fonts, radius, spacing, density, logos, component \
            library and notes. Every call is a new version with its whole content. To let the \
            person compare directions, write two or three with a label each. The person approves \
            one. The answer names text that would be hard to read."
    )]
    async fn identity_put(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<IdentityPutArgs>,
    ) -> CallToolResult {
        let input = IdentityInput {
            label: args.label,
            content: args.content,
        };
        answer(
            self.core
                .design()
                .put_identity_for(&grant, args.command_id, input)
                .await
                .map(|v| serde_json::json!({"version": v.version, "low_contrast": v.contrast}))
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read the project's identity in full with its theme as CSS variables \
            (--color-primary, --font-body, --text-lg, --radius, --space), and the other versions \
            by number and label."
    )]
    async fn identity_get(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<IdentityGetArgs>,
    ) -> CallToolResult {
        let design = self.core.design();
        let project = &grant.project_id;
        let read = async {
            let view = design.identity(project).await?;
            let css = design.theme_css(project, args.version).await?;
            let line = |v: &Identity| {
                serde_json::json!({
                    "version": v.version, "label": v.label, "approved": v.approved_at.is_some(),
                })
            };
            let others: Vec<_> = view.versions.iter().map(line).collect();
            let shown = match args.version {
                Some(version) => view.versions.into_iter().find(|v| v.version == version),
                None => view.current,
            };
            Ok::<_, shadows_core::DesignError>(serde_json::json!({
                "identity": shown, "css": css, "versions": others,
            }))
        };
        answer(read.await.map_err(Refusal::from))
    }
}
