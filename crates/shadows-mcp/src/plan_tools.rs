//! Plan service MCP translation.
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
use serde_json::json;
use shadows_core::Grant;
use shadows_core::{DraftStart, PlanEdit, PlanOp, WorkflowId};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct PlanArgs {
    /// Own project by default; a linked project's slug for a read only.
    #[serde(default)]
    project: Option<String>,
    /// The plan version; workflow_list lists each plan's latest version.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    workflow_id: Option<WorkflowId>,
    /// true answers each task's number, title and counts, not its content; read a task with
    /// task_get.
    #[serde(default)]
    summary: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct PlanApproveArgs {
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    expected_revision: i64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskArgs {
    /// As for `workflow_get`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    workflow_id: Option<WorkflowId>,
    /// The task's number: 4 for T4.
    number: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskContextArgs {
    /// The approved plan version. An executor leaves it out: its own task's is read.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    workflow_id: Option<WorkflowId>,
    /// The task's number: 4 for T4.
    task_number: u32,
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    phase_id: Option<shadows_core::PhaseId>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DraftStartArgs {
    /// The first version's title. Needed only when starting a new plan.
    #[serde(default)]
    title: Option<String>,
    /// The first version's goal. Needed only when starting a new plan.
    #[serde(default)]
    goal: Option<String>,
    /// A plan to start its next version, or none for a new plan.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    plan_id: Option<shadows_core::PlanId>,
    /// Why the plan changes, required for every version after the first.
    #[serde(default)]
    reason: Option<String>,
    /// External agents: your id for this start. The same id with the same
    /// arguments answers the same plan; a new start takes a new id.
    #[serde(default)]
    command_id: Option<String>,
    /// parts: the part ids this plan changes; a plan cannot be approved until
    /// it is tied to at least one part.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    parts: Vec<shadows_core::PartId>,
    /// outcomes: the roadmap outcome ids this plan serves; `project_state` lists them.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    outcomes: Vec<shadows_core::OutcomeId>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct WorkflowListArgs {
    /// Own project by default; a linked project's slug for a read only.
    #[serde(default)]
    project: Option<String>,
    /// Include archived plans alongside Active plans.
    #[serde(default)]
    archived: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct PlanEditArgs {
    /// As for `workflow_get`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    workflow_id: Option<WorkflowId>,
    /// The revision the edit was built on, as `workflow_get` answered it.
    expected_revision: i64,
    /// Applied together or not at all; the revision moves once.
    ops: Vec<PlanOp>,
    /// Leave it out: Shadows derives one, so a retry of the same edit
    /// answers the first result.
    #[serde(default)]
    command_id: Option<String>,
}

#[tool_router(router = plan_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Approve a plan only at the person's request. Records Planner attribution."
    )]
    async fn plan_approve(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<PlanApproveArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .plans()
                .approve_as_planner(&grant, &args.workflow_id, args.expected_revision)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "List plans: each one's latest version. Use project for a linked \
                       project's slug, archived to include archived plans."
    )]
    async fn workflow_list(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<WorkflowListArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .plans()
                .list_for(&grant, args.archived, args.project.as_deref())
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read a plan version: title, goal, tasks, links, revision, state, \
                       and what blocks approval. Use project for a linked project's slug. \
                       On a large plan pass summary: true and read tasks with task_get."
    )]
    async fn workflow_get(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<PlanArgs>,
    ) -> CallToolResult {
        let plans = self.core.plans();
        let (named, project) = (args.workflow_id.as_ref(), args.project.as_deref());
        if args.summary == Some(true) {
            return answer(
                plans
                    .summary_for(&grant, named, project)
                    .await
                    .map_err(Refusal::from),
            );
        }
        answer(
            plans
                .get_for(&grant, named, project)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(description = "Read one task of a plan version by its number.")]
    async fn task_get(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .plans()
                .task_for(&grant, args.workflow_id.as_ref(), args.number)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "First read before building a task: its approved content with its \
                       contract, the contracts of the outputs it uses, its parts, layers and \
                       rules. This grants no permission to execute. Name workflow_id, \
                       unless you are an executor reading your own task."
    )]
    async fn task_context(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskContextArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .plans()
                .task_context(
                    &grant,
                    args.workflow_id.as_ref(),
                    args.task_number,
                    args.phase_id.as_ref(),
                )
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Start a plan version to edit. Give plan_id to continue that plan, \
                       or leave it out to create a new plan from a title and goal. \
                       A later version needs a reason; an existing Draft is returned unchanged. \
                       parts: the part ids this plan changes; a plan cannot be approved until \
                       it is tied to at least one part. outcomes: the roadmap outcome ids this \
                       plan serves; `project_state` lists them. \
                       Then read `project_state`: its `next` says the step after this one."
    )]
    async fn draft_start(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<DraftStartArgs>,
    ) -> CallToolResult {
        let args = DraftStart {
            title: args.title,
            goal: args.goal,
            plan_id: args.plan_id,
            reason: args.reason,
            command_id: args.command_id,
            parts: args.parts,
            outcomes: args.outcomes,
        };
        answer(
            self.core
                .project_state()
                .start_draft(&grant, args)
                .await
                .map(|opened| json!(opened))
                .map_err(Refusal::from),
        )
    }

    // The example is the schema's shape made concrete: a client that skims the
    // `$defs` still sees every nested object once. `mcp_tools` parses it as ops.
    #[tool(description = concat!(
        "Edit a draft plan version at expected_revision with a list of \
         operations: plan_put, task_add, task_update, task_patch, task_remove, link_put, \
         link_remove, phases_set. task_patch {number, set} replaces only the fields set \
         gives (title, goal, reads, writes, acceptance, contract; a list given empty is \
         emptied, contract null removes it) and keeps the rest. phases_set replaces \
         the ordered phase list: retain existing ids, omit ids for new phases. \
         Numbers are server-derived. Put changes made together in one call. \
         A task may carry contract: its \
         files (path, action, purpose), its symbols (id, path, kind, name, inputs, \
         returns, behavior, errors), what it produces and what it uses; task_add and \
         task_update carry the whole task, contract included. Each op names its \
         object: task_add and task_update under task, link_put under link. A use \
         names a task of this plan version (target kind local). \
         Then read `project_state`: its `next` says the step after this one. \
         Example ops, valid as written: ",
        r#"[{"op": "task_add", "task": {"number": 2, "title": "Finder", "#,
        r#""goal": "Find a customer by email", "reads": ["app/Models/**"], "#,
        r#""writes": ["app/Services/**"], "acceptance": [{"number": 1, "#,
        r#""text": "A known email returns its customer"}], "contract": {"#,
        r#""files": [{"path": "app/Services/CustomerFinder.php", "action": "create", "#,
        r#""purpose": "Looks customers up"}], "symbols": [{"id": "s1", "#,
        r#""path": "app/Services/CustomerFinder.php", "kind": "method", "#,
        r#""name": "findByEmail", "inputs": [{"name": "email", "type_name": "string", "#,
        r#""meaning": "The address"}], "returns": {"type_name": "?Customer", "#,
        r#""meaning": "The match, or null"}, "behavior": ["#,
        r#""Returns the customer whose email matches"], "errors": []}], "#,
        r#""produces": [{"id": "o1", "symbol_id": "s1", "acceptance": [1]}], "#,
        r#""uses": [{"source": {"kind": "task", "target": {"kind": "local", "task": 1}, "#,
        r#""output": "o1"}, "purpose": "Reads the customer T1 stores"}]}}}, "#,
        r#"{"op": "link_put", "link": {"task": 2, "after": 1, "kind": "needs", "#,
        r#""label": "the customer model"}}]"#
    ))]
    async fn plan_edit(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<PlanEditArgs>,
    ) -> CallToolResult {
        let args = PlanEdit {
            workflow_id: args.workflow_id,
            expected_revision: args.expected_revision,
            ops: args.ops,
            command_id: args.command_id,
        };
        answer(
            self.core
                .plans()
                .edit(&grant, args)
                .await
                .map(|outcome| json!(outcome))
                .map_err(Refusal::from),
        )
    }
}
