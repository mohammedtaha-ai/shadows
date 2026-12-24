//! Structure library MCP translation: how a project's code is divided.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use serde_json::json;
use shadows_core::{Grant, StructurePropose};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct StructureGetArgs {
    /// From structure_list. Leave it out for the one this project uses.
    #[serde(default)]
    id: Option<String>,
    /// A version; the latest when left out.
    #[serde(default)]
    number: Option<i64>,
}

#[tool_router(router = structure_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "The structures a project can use: each one's id, name, what it suits and \
                       latest version."
    )]
    async fn structure_list(&self) -> CallToolResult {
        answer(
            self.core
                .standards()
                .structures()
                .await
                .map(|all| {
                    all.into_iter()
                        .filter(|structure| !structure.archived)
                        .map(|s| {
                            json!({
                                "id": s.id, "name": s.name, "about": s.about,
                                "shipped": s.shipped, "latest": s.latest,
                                "parts": s.parts, "layers": s.layers,
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read a structure as YAML: its part kinds, layers, what each may use, and \
                       rules. Without an id, the one this project uses, whether a newer version \
                       exists, and which parts of the map do not fit it."
    )]
    async fn structure_get(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<StructureGetArgs>,
    ) -> CallToolResult {
        answer(self.read_structure(&grant, args).await)
    }

    #[tool(
        description = "Propose a structure as a card the person approves; read guide structure \
                       first. Send every part and rule whole. With base set to one of the \
                       person's own structures and the same name it becomes that structure's next \
                       version; otherwise a new structure joins the library. use_here also moves \
                       this project to it. A new card replaces this project's pending one."
    )]
    async fn structure_propose(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<StructurePropose>,
    ) -> CallToolResult {
        answer(
            self.core
                .standards()
                .propose_structure(&grant, args)
                .await
                .map(|p| {
                    json!({
                        "proposal_id": p.id, "status": p.status, "name": p.name,
                        "new_version": p.new_version, "changes": p.changes,
                        "use_here": p.use_here,
                    })
                })
                .map_err(Refusal::from),
        )
    }
}

impl Shadows {
    async fn read_structure(
        &self,
        grant: &Grant,
        args: StructureGetArgs,
    ) -> Result<serde_json::Value, Refusal> {
        let standards = self.core.standards();
        let (id, number, here) = match args.id {
            Some(id) => (id, args.number, None),
            None => {
                let used = standards.project_structure(&grant.project_id).await?;
                let misfits = self.core.design().map_misfits(&grant.project_id).await?;
                (
                    used.structure.id.clone(),
                    args.number.or(Some(used.number)),
                    Some(json!({
                        "number": used.number, "newer": used.newer, "enforce": used.enforce,
                        "map_misfits": misfits,
                    })),
                )
            }
        };
        let structure = standards.structure(&id, number).await?;
        let (_, yaml) = standards.export_structure(&id, number).await?;
        let mut read = json!({
            "id": id, "number": structure.number, "shipped": structure.shipped,
            "latest": structure.versions.last().map(|v| v.number), "yaml": yaml,
        });
        if let Some(here) = here {
            read["this_project"] = here;
        }
        Ok(read)
    }
}
