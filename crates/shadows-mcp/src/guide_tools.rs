//! Shadows' guides: how to do one kind of work here, read when the work starts rather than
//! carried by every session.
use super::{refusal::answer, server::Shadows};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{Grant, GuideTopic};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct GuideArgs {
    #[schemars(with = "String")]
    topic: GuideTopic,
}

#[tool_router(router = guide_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "How one kind of work is done in Shadows. Read a topic once, when you first \
            do that work. topic: intake (taking in a project that has code Shadows does not \
            know), analysis (vision, technologies, tables, flows, screens, identity, \
            the designer), structure (designing how a project's code is divided), map \
            (parts, layers, roadmap), plan (writing the plan, tasks, links, \
            acceptance), contracts (what an executor builds from), running (starting, judging, \
            correcting)."
    )]
    async fn guide(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<GuideArgs>,
    ) -> CallToolResult {
        let mut text = args.topic.text().to_string();
        if args.topic == GuideTopic::Plan {
            match self.core.runs().lessons_told(&grant).await {
                Ok(told) => text.push_str(&told.unwrap_or_default()),
                Err(error) => tracing::warn!(%error, "guide.lessons_unread"),
            }
        }
        answer(Ok(text))
    }
}
