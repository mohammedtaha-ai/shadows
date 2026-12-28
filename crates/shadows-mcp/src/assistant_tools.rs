//! One job: what the person's assistant sees first, and how its other calls name a project.
use rmcp::{
    model::{CallToolRequestParams, CallToolResult, Tool},
    tool, tool_router,
};
use serde_json::{Value, json};
use shadows_core::{CoreError, Project, ProjectId, WaitingItem};

use super::{
    external_tools::{external_schema, take_project},
    refusal::{Refusal, answer},
    server::Shadows,
};

pub(super) const PROJECTS: &str = "projects";

#[tool_router(router = assistant_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Every project of the person at a glance: its id, folder, plans with their \
                       state, the tasks running now, and what waits for the person's approval. \
                       Start here, then read one project with the other tools by its id. A \
                       project a tool refuses is one that was removed."
    )]
    async fn projects(&self) -> CallToolResult {
        answer(self.glance().await)
    }
}

impl Shadows {
    async fn glance(&self) -> Result<Vec<Value>, Refusal> {
        let listed = self.core.projects().list().await.map_err(CoreError::from)?;
        let mut seen = Vec::new();
        for project in listed.into_iter().filter(|project| !project.assistant) {
            seen.push(self.glance_at(&project).await?);
        }
        Ok(seen)
    }

    async fn glance_at(&self, project: &Project) -> Result<Value, Refusal> {
        let plans = self.core.plans().list(&project.id, false).await;
        let plans = plans.map_err(CoreError::from)?;
        let waiting = self.core.design().waiting(&project.id).await;
        let waiting = waiting.map_err(CoreError::from)?;
        let runs = self.core.runs().project_executions(&project.id).await;
        let runs = runs.map_err(Refusal::from)?;
        Ok(json!({
            "id": project.id, "name": project.name, "folder": project.directory,
            "plans": plans.iter().map(|plan| json!({
                "workflow_id": plan.id, "title": plan.title, "version": plan.version,
                "state": plan.state,
            })).collect::<Vec<_>>(),
            "running": runs.iter().filter(|run| run.ended_at.is_none()).map(|run| json!({
                "task": run.task, "title": run.task_title, "plan": run.plan_title,
                "started_at": run.started_at,
            })).collect::<Vec<_>>(),
            "waiting_for_the_person": waiting.items.iter().map(kind).collect::<Vec<_>>(),
        }))
    }

    /// The live project a call names. The assistant's own holds its conversations and nothing
    /// to look at.
    pub(super) async fn named_project(
        &self,
        request: &mut CallToolRequestParams,
    ) -> Result<ProjectId, Refusal> {
        let named = take_project(request)?;
        let project = self.core.projects().get(&named).await;
        match project.map_err(CoreError::from)? {
            project if project.assistant => Err(Refusal::scope("that is not a project")),
            project => Ok(project.id),
        }
    }
}

fn kind(item: &WaitingItem) -> &'static str {
    match item {
        WaitingItem::Vision(_) => "a change to the vision",
        WaitingItem::Map(_) => "a change to the project map",
        WaitingItem::Roadmap(_) => "a change to the roadmap",
        WaitingItem::Decision(_) => "a decision",
        WaitingItem::Exception(_) => "an exception to the structure",
    }
}

/// As an external agent's, each tool takes the project by its id.
pub(super) fn assistant_schema(tool: Tool) -> Tool {
    if tool.name == PROJECTS {
        return tool;
    }
    let mut tool = external_schema(tool);
    let schema = std::sync::Arc::make_mut(&mut tool.input_schema);
    if let Some(project) = schema
        .get_mut("properties")
        .and_then(|p| p.get_mut("project_id"))
    {
        project["description"] = "The project's id, as projects lists it.".into();
    }
    tool
}
