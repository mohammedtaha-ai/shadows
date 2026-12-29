//! Design's project element translation for the agents that design.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{
    ApprovalItem, ElementContent, ElementDelete, ElementInput, ElementKind, Grant, OutcomeId,
    PartId,
};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ElementPutArgs {
    command_id: String,
    id: Option<String>,
    expected_revision: Option<i64>,
    /// The part that holds it, once the project has a map.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    part_id: Option<PartId>,
    /// The roadmap outcomes it serves, once the project has a roadmap.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    outcomes: Vec<OutcomeId>,
    content: ElementContent,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ElementsPutArgs {
    command_id: String,
    /// 1 to 100 elements, all written or none.
    elements: Vec<ElementInput>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ElementDeleteArgs {
    command_id: String,
    id: String,
    expected_revision: i64,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ElementsArgs {
    id: Option<String>,
    kind: Option<ElementKind>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ApproveArgs {
    command_id: Option<String>,
    items: Vec<ApprovalItem>,
}

#[tool_router(router = element_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Write one element of the project's design, or a new revision of one: a \
            table, a screen, a flow (one piece of business logic) or a technology. Any time, \
            with no map or roadmap needed. Leave id out for a new element; with id, give the \
            expected_revision of its latest revision. Name other elements by id or by name. \
            part_id and outcomes are optional and only place it: the same content with another \
            part makes no new revision."
    )]
    async fn design_element_put(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ElementPutArgs>,
    ) -> CallToolResult {
        let input = ElementInput {
            id: args.id,
            expected_revision: args.expected_revision,
            part_id: args.part_id,
            outcomes: args.outcomes,
            content: args.content,
        };
        answer(
            self.core
                .design()
                .put_element_for(&grant, args.command_id, input)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Write several tables, screens, flows and technologies in one call, each \
            as design_element_put takes it, all or none. They may name each other by name in any \
            order, so write a whole area at once. Example: {\"command_id\":\"c1\",\"elements\":[\
            {\"content\":{\"kind\":\"table\",\"name\":\"reports\",\"purpose\":\"One field report\",\
            \"columns\":[{\"name\":\"id\",\"type_name\":\"uuid\",\"primary_key\":true},\
            {\"name\":\"guard_id\",\"type_name\":\"uuid\",\"references\":{\"table\":\"guards\",\
            \"column\":\"id\"}}]}},{\"content\":{\"kind\":\"flow\",\"name\":\"Send a report\",\
            \"purpose\":\"A guard reports from the field\",\"actor\":\"guard\",\
            \"trigger\":\"taps Send\",\
            \"steps\":[\"Store it on the phone\",\"Upload it when there is a connection\"],\
            \"rules\":[\"A sent report is never edited\"],\"errors\":[{\"when\":\"no connection\",\
            \"then\":\"it waits in the outbox\"}],\"writes\":[\"reports\"],\
            \"screens\":[\"New report\"]}}]}"
    )]
    async fn design_elements_put(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ElementsPutArgs>,
    ) -> CallToolResult {
        // The whole of what was sent back would double its cost: ids and revisions are enough.
        let written = self
            .core
            .design()
            .put_elements_for(&grant, args.command_id, args.elements)
            .await
            .map(|elements| {
                elements
                    .iter()
                    .map(|e| {
                        serde_json::json!({
                            "id": e.id, "revision": e.revision, "kind": e.content.kind(),
                            "name": e.content.name(),
                        })
                    })
                    .collect::<Vec<_>>()
            });
        answer(written.map_err(Refusal::from))
    }

    #[tool(
        description = "How complete the project's design is: for the vision, technologies, \
            tables, flows, screens, identity, decisions and map, what is written and approved, \
            what is missing and what does not agree, then what waits for the person's approval. \
            Read it to lead the talk. It blocks nothing."
    )]
    async fn design_analysis(&self, Extension(grant): Extension<Grant>) -> CallToolResult {
        let found = self.core.design().analysis(&grant.project_id).await;
        answer(
            found
                .map(|a| serde_json::json!({"areas": a.areas, "pending": a.pending}))
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Approve many pending items at once, only after the person told you to in \
            this turn: vision and map cards, decisions, elements at their latest revision, and \
            the identity. Take the items from design_analysis pending. Each is answered on its \
            own; a refused one stops no other. command_id is for an external agent."
    )]
    async fn design_approve(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ApproveArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .approve_many_as_agent(&grant, args.command_id, args.items)
                .await
                .map(|outcomes| {
                    let refused: Vec<_> = outcomes.iter().filter(|o| !o.approved).collect();
                    serde_json::json!({
                        "approved": outcomes.len() - refused.len(), "refused": refused,
                    })
                })
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Mark an element as deleted in the project's design. This writes \
            its final revision for a task with action delete. Refused while another element \
            refers to it."
    )]
    async fn design_element_delete(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ElementDeleteArgs>,
    ) -> CallToolResult {
        let input = ElementDelete {
            id: args.id,
            expected_revision: args.expected_revision,
        };
        answer(
            self.core
                .design()
                .delete_element_for(&grant, args.command_id, input)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "List this project's tables, screens, flows and technologies at their \
            latest revision, those of one kind, or every revision of one by id. Read only."
    )]
    async fn design_elements(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ElementsArgs>,
    ) -> CallToolResult {
        let design = self.core.design();
        let result = match args.id {
            Some(id) => design.element_revisions(&grant.project_id, &id).await,
            None => design.elements(&grant.project_id).await.map(|mut all| {
                // A deleted element is still listed: a task with action delete pins its revision.
                all.retain(|e| args.kind.as_ref().is_none_or(|k| *k == e.content.kind()));
                all
            }),
        };
        answer(result.map_err(Refusal::from))
    }
}
