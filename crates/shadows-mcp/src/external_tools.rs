//! Project discovery for a connection and its per-call routing argument.

use std::sync::Arc;

use rmcp::{
    handler::server::tool::Extension,
    model::{CallToolRequestParams, CallToolResult, Tool},
    tool, tool_router,
};
use serde_json::{Value, json};
use shadows_core::{CoreError, ExternalConnection, ProjectId};

use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};

pub(super) const PROJECT_LIST: &str = "project_list";

#[tool_router(router = external_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(description = "List the live projects this connection may access. \
                       Pass a returned id as project_id to the other tools.")]
    async fn project_list(
        &self,
        Extension(connection): Extension<ExternalConnection>,
    ) -> CallToolResult {
        let listed = self.core.projects().list().await;
        let allowed = listed.map(|projects| {
            projects
                .into_iter()
                .filter(|project| connection.project_ids.contains(&project.id))
                .map(|p| json!({ "id": p.id, "name": p.name, "slug": p.slug }))
                .collect::<Vec<_>>()
        });
        answer(allowed.map_err(|error| Refusal::from(CoreError::from(error))))
    }
}

const WORKFLOW_LIST: &str = "List the latest version of each plan in the selected project. \
                             Set archived to include archived plans.";
const WORKFLOW_GET: &str = "Read a plan version in the selected project, including its goal, \
                            tasks, links, revision, state and approval blockers.";
// An external agent has no conversation to be told in, so it reads an attempt's end itself.
const TASK_START: &str = "Start an executor on one task of an approved plan version in the \
                          selected project. Shadows checks the task again as the Start button \
                          does (an approved version, its needs links done, a git folder, no \
                          overlapping task running) and answers the attempt, or the refusal with \
                          its code. The executor works on its own; wait for its report with \
                          task_wait (see the instructions for a background wait). Then read \
                          `project_state`: its `next` says the step after this one.";
const PROJECT_RECHECK: &str = "Rerun the checks of every done task of the selected project, in \
                               the background. Ask for it when you suspect later work broke \
                               earlier tasks. It answers recheck_id (null when no done task has \
                               checks); read each task's checks with task_checks.";

// An external agent's approval stands for the person's, so it asks in its own conversation first.
fn ask(tool: &str) -> String {
    format!(
        "After proposing, ask the person with your question tool (AskUserQuestion): show the \
         proposal's content and offer Accept and Decline. Approve only when the person chose \
         Accept, with `{tool}`. On Decline, ask what to change and propose a replacement; if \
         they want none, tell them they can decline it on Shadows' Waiting page. If no person \
         can answer (a headless or scheduled run), do not approve: the proposal waits for the \
         person in Shadows."
    )
}
const NEXT: &str = "Then read `project_state`: its `next` says the step after this one.";
const VISION_PROPOSE: &str = "Propose one change to the vision: add an item to a field (give \
                              field and text), or edit or remove an item by its id (give item_id, \
                              and text for an edit; never field). One call is one proposal. \
                              Nothing changes until it is approved.";
const MAP_PROPOSE: &str = "Propose a project map. first proposes all parts with slug keys and \
                           parent_key; add/change proposes one part, change names part_id. A \
                           change replaces content and parent: give the current parent to keep \
                           the part in place, another part's id to move it under that part, or \
                           none to move it to the top level. Include served vision ids, the \
                           folder, layers with their stack-specific places and contract rules. \
                           First-map waivers, of waivable kinds, need written reasons. One call \
                           draws one card. Approval is separate; this tool writes no \
                           approved parts.";
const MAP_WAIVER: &str = "A first map that carries a waiver is approved only by the person's \
                          button in Shadows: do not call `map_approve` for it; tell the person it \
                          waits on Shadows' Waiting page.";
const ROADMAP_PROPOSE: &str = "Propose the roadmap once the map is approved. first proposes \
                               every outcome with slug keys and parent_key; after it, add, change \
                               or remove one outcome (change and remove name outcome_id; add may \
                               name an existing parent; a change replaces content, parts and \
                               parent, so give the current parent to keep it and omit it to move \
                               the outcome to the top). Each outcome has a title, intended \
                               result, acceptance items and the part ids it references (at least \
                               one). One call draws one card. Approval is separate; this tool \
                               writes no outcome.";
const DECISION_PROPOSE: &str = "Propose a project decision (a library, a data shape, a layout \
                                rule) or a new revision of one.";
const DECISION_PIN: &str = "Pin accepted revisions in a task contract's `decisions`.";
const APPROVE: &str = "Approve your own proposal after the person chose Accept in your question \
                       to them in this conversation. Recorded as the person's approval through \
                       this connection.";
const WITHDRAW: &str = "Withdraw your own pending proposal or decision revision when it is wrong \
                        and no replacement follows. To replace one, propose again with \
                        `replaces`, or propose a new decision revision.";
const APPROVE_WAIVER: &str = "A first map with a waiver needs the person's button in Shadows.";

pub(super) fn external_schema(mut tool: Tool) -> Tool {
    if tool.name != PROJECT_LIST {
        let description = match tool.name.as_ref() {
            "workflow_list" => Some(WORKFLOW_LIST.into()),
            "workflow_get" => Some(WORKFLOW_GET.into()),
            "task_start" => Some(TASK_START.into()),
            "project_recheck" => Some(PROJECT_RECHECK.into()),
            "vision_propose" => Some(format!("{VISION_PROPOSE} {} {NEXT}", ask("vision_approve"))),
            "map_propose" => Some(format!(
                "{MAP_PROPOSE} {} {MAP_WAIVER} {NEXT}",
                ask("map_approve")
            )),
            "roadmap_propose" => Some(format!(
                "{ROADMAP_PROPOSE} {} {NEXT}",
                ask("roadmap_approve")
            )),
            "decision_propose" => Some(format!(
                "{DECISION_PROPOSE} {} {DECISION_PIN}",
                ask("decision_accept")
            )),
            "vision_approve" | "map_approve" | "roadmap_approve" => {
                Some(format!("{APPROVE} {APPROVE_WAIVER}"))
            }
            "decision_accept" | "design_approve" => Some(APPROVE.into()),
            "proposal_withdraw" => Some(WITHDRAW.into()),
            _ => None,
        };
        if let Some(description) = description {
            tool.description = Some(description.into());
        }
        let approves = matches!(
            tool.name.as_ref(),
            "vision_approve"
                | "map_approve"
                | "roadmap_approve"
                | "design_approve"
                | "proposal_withdraw"
        );
        let schema = Arc::make_mut(&mut tool.input_schema);
        let properties = schema.entry("properties").or_insert_with(|| json!({}));
        if let Some(properties) = properties.as_object_mut() {
            properties.remove("project");
            properties.insert(
                "project_id".into(),
                json!({
                    "type": "string",
                    "description": "The project id returned by project_list."
                }),
            );
        }
        let required = schema.entry("required").or_insert_with(|| json!([]));
        if let Some(required) = required.as_array_mut() {
            required.push(json!("project_id"));
            if approves {
                required.push(json!("command_id"));
            }
        }
    }
    tool
}

pub(super) fn take_project(request: &mut CallToolRequestParams) -> Result<ProjectId, Refusal> {
    let args = request.arguments.get_or_insert_with(Default::default);
    if args.remove("project").is_some_and(|value| !value.is_null()) {
        return Err(Refusal::scope(
            "name the target only by project_id, as project_list returns it",
        ));
    }
    match args.remove("project_id") {
        Some(Value::String(id)) if !id.is_empty() => Ok(ProjectId::from_recorded(id)),
        _ => Err(Refusal::scope("project_id from project_list is required")),
    }
}
