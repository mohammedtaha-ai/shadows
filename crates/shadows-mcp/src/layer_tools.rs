//! The project's structure against its code: the survey, and asking for an exception.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use serde::Deserialize;
use shadows_core::{Asker, ExceptionInput, Grant};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SurveyArgs {
    /// A linked project's slug, to survey that one. Leave it out for this project.
    #[serde(default)]
    project: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExceptionArgs {
    /// The file that needs it, relative to the project; a folder only when every file
    /// in it does.
    path: String,
    /// The layer it must use, as the refusal names it: `frontend.data_access`.
    to_layer: String,
    /// Why the work cannot be done through a layer that may, in a sentence or two the
    /// person can decide by.
    reason: String,
}

#[tool_router(router = layer_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "A project's structure as its code shows it, without reading the code: \
                       its folders with how many files and definitions of each kind they hold \
                       and a few names, and which folder uses which by its imports, with a \
                       count and two examples each. Start here to describe an existing \
                       project's structure or to see which folders cross. A note says what was \
                       left out. It changes nothing."
    )]
    async fn structure_survey(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<SurveyArgs>,
    ) -> CallToolResult {
        let asker = match grant.kind {
            shadows_core::GrantKind::Project => Asker::External(&grant.project_id),
            _ => Asker::Grant(&grant.project_id),
        };
        let asked = async {
            let code = self.core.codebase();
            let project = code.reachable(asker, args.project.as_deref()).await?;
            code.survey(&project).await
        };
        answer(asked.await.map_err(Refusal::from))
    }

    #[tool(
        description = "Ask the person to let one file or folder use a layer its own layer may \
                       not, when the work cannot be done through a layer that may. It waits in \
                       \"Waiting for you\" with your reason; only the person grants it, and what \
                       they decline has to be undone. Asked again it answers the one that stands."
    )]
    async fn structure_exception_ask(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ExceptionArgs>,
    ) -> CallToolResult {
        let input = ExceptionInput {
            path: args.path,
            to_layer: args.to_layer,
            reason: args.reason,
        };
        answer((self.core.runs().ask_exception(&grant, input).await).map_err(Refusal::from))
    }
}
