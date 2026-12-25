//! Taking in a project whose code Shadows did not build: MCP translation, for the Planner and
//! for the readers.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use serde_json::{Value, json};
use shadows_core::{
    AreaReport, CoreError, Grant, IntakeChoice, IntakeChoose, IntakeView, IntakeWrite, ReaderChoice,
};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct IntakeGetArgs {
    /// Numbers of areas to read whole, a few at a time; none for the summary.
    #[serde(default)]
    areas: Vec<u32>,
}

#[derive(Debug, Clone, Copy, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum IntakeAction {
    Start,
    Stop,
    Skip,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct IntakeRunArgs {
    action: IntakeAction,
    /// Who reads, from executor_catalog, when the person wants another model than the small
    /// one intake_get names.
    #[serde(default)]
    reader: Option<ReaderChoice>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct IntakeChooseArgs {
    /// keep: as it is, its own structure is written down and followed. new_only: a structure
    /// for new code. reorder: the old code moves into it too.
    choice: IntakeChoice,
    /// For new_only and reorder; the one the report recommends when left out.
    #[serde(default)]
    structure: Option<String>,
}

/// The intake without its areas' reports: each area in a line's worth.
fn summary(view: &IntakeView) -> Value {
    let areas: Vec<Value> = (view.areas.iter())
        .map(|area| {
            let mut row = json!({
                "number": area.number, "title": area.title, "files": area.files,
                "state": area.state,
            });
            if let Some(reason) = &area.reason {
                row["reason"] = json!(reason);
            }
            if let Some(report) = &area.report {
                row["purpose"] = json!(report.purpose);
            }
            row
        })
        .collect();
    json!({
        "state": view.state, "why": view.why, "size": view.size,
        "area_count": view.area_count, "estimated_tokens": view.estimated_tokens,
        "reader": view.reader, "areas": areas, "report": view.report, "choice": view.choice,
        "left": view.left,
    })
}

#[tool_router(router = intake_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Where taking this project in stands: its size, what reading it costs, \
                       each area with what it is for, the report and the person's choice. With \
                       areas, what their readers found, whole."
    )]
    async fn intake_get(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<IntakeGetArgs>,
    ) -> CallToolResult {
        let view = self.core.intake().view(&grant.project_id).await;
        answer(view.map_err(refused).map(|view| {
            if args.areas.is_empty() {
                return summary(&view);
            }
            let asked = (view.areas.iter()).filter(|area| args.areas.contains(&area.number));
            json!({ "areas": asked.collect::<Vec<_>>() })
        }))
    }

    #[tool(
        description = "Read a project whose code Shadows does not know, at the person's word \
                       only. start: readers go over it, change nothing, and you are told when \
                       all are done; it also goes on with areas left or failed. stop: pause, \
                       what was read stays. skip: the person wants none of it, and the project \
                       is planned as it stands."
    )]
    async fn intake_run(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<IntakeRunArgs>,
    ) -> CallToolResult {
        let intake = self.core.intake();
        let view = match args.action {
            IntakeAction::Start => intake.start_for(&grant, args.reader).await,
            IntakeAction::Stop => intake.stop_for(&grant).await,
            IntakeAction::Skip => intake.skip_for(&grant).await,
        };
        answer(view.map_err(refused).map(|view| summary(&view)))
    }

    #[tool(
        description = "Your report of the whole project once its areas are read; guide intake \
                       first. The person reads it as a page. Shadows counts what each candidate \
                       structure would break, from the places you give, and answers the counts: \
                       say those, never your own. Send it again to correct it until they choose."
    )]
    async fn intake_report(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<IntakeWrite>,
    ) -> CallToolResult {
        let view = self.core.intake().write_report(&grant, args).await;
        answer(
            view.map_err(refused)
                .map(|view| json!({ "state": view.state, "report": view.report })),
        )
    }

    #[tool(
        description = "Record what the person chose for their project's structure, after they \
                       said it. The answer says what comes next. It may change until the first \
                       task starts."
    )]
    async fn intake_choose(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<IntakeChooseArgs>,
    ) -> CallToolResult {
        let choose = IntakeChoose {
            choice: args.choice,
            structure: args.structure,
        };
        answer((self.core.intake().choose_for(&grant, choose).await).map_err(refused))
    }

    #[tool(
        description = "What you found in your area, once, when you are done reading. A refusal \
                       names what to correct: send it again."
    )]
    async fn area_report(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<AreaReport>,
    ) -> CallToolResult {
        let kept = self.core.intake().area_report(&grant, args).await;
        answer(kept.map_err(refused).map(|()| "Kept. End your turn now."))
    }
}

fn refused(error: shadows_core::ProjectIntakeError) -> Refusal {
    CoreError::from(error).into()
}
