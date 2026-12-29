//! One job: the person's choice of what happens with the project's structure.

use core_db::CommandContext;
use core_grants::Grant;
use core_intake::IntakeChoice;
use core_projects::ProjectId;
use core_standards::{Enforce, StructureChoice};

use crate::{Intake, IntakeNotice, ProjectIntakeError, Result};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct IntakeChoose {
    pub choice: IntakeChoice,
    /// The structure's id, for new_only and reorder; the one the report recommends when
    /// left out.
    #[serde(default)]
    pub structure: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct IntakeChosen {
    pub choice: IntakeChoice,
    /// The name of the structure the project follows now; null while it keeps its own, which
    /// the Planner writes down.
    #[schema(required)]
    pub structure: Option<String>,
    /// What the Planner does next.
    pub next: String,
}

impl Intake {
    /// The person's own choice, on the page; their Planner hears it.
    pub async fn choose(
        &self,
        command_id: String,
        project: &ProjectId,
        choose: IntakeChoose,
    ) -> Result<IntakeChosen> {
        let params = serde_json::json!({ "project": project, "choose": choose });
        let ctx = CommandContext::user(command_id.clone(), "intake.choose", params);
        let chosen = self.choose_with(ctx, project, choose).await?;
        let thread = self.view(project).await?.thread_id;
        let card = IntakeNotice::Chosen {
            choice: chosen.choice,
            structure: chosen.structure.clone(),
        };
        let text = format!(
            "[Shadows] The person chose what happens with their project's structure. {}",
            chosen.next
        );
        let id = format!("intake-choice-{command_id}");
        self.message(thread, id, text, card).await;
        Ok(chosen)
    }

    /// The choice the person said to their Planner, or to an external agent.
    pub async fn choose_for(&self, grant: &Grant, choose: IntakeChoose) -> Result<IntakeChosen> {
        Self::plans(grant)?;
        let ctx = Self::command(grant, "intake.choose");
        self.choose_with(ctx, &grant.project_id, choose).await
    }

    async fn choose_with(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        choose: IntakeChoose,
    ) -> Result<IntakeChosen> {
        let Some(report) = self.view(project).await?.report else {
            return Err(ProjectIntakeError::Invalid(
                "there is no report to choose from yet".into(),
            ));
        };
        let structure = match choose.choice {
            IntakeChoice::Keep => None,
            IntakeChoice::NewOnly | IntakeChoice::Reorder => {
                let id = (choose.structure)
                    .or(report.fits.map(|fit| fit.structure))
                    .ok_or_else(|| {
                        ProjectIntakeError::Invalid(
                            "structure: say which one, from structure_list".into(),
                        )
                    })?;
                let structure = self.standards.structure(&id, None).await?;
                let settled = self.runs.structure_settled(project).await?;
                let take = StructureChoice {
                    structure_id: structure.id,
                    number: structure.number,
                    enforce: Enforce::Refuse,
                };
                let command = format!("{}:structure", ctx.command_id);
                (self.standards)
                    .choose_structure(command, project, take, settled)
                    .await?;
                Some(structure.name)
            }
        };
        self.record.choose(ctx, project, choose.choice).await?;
        Ok(IntakeChosen {
            choice: choose.choice,
            next: next(choose.choice, structure.as_deref()),
            structure,
        })
    }
}

fn next(choice: IntakeChoice, structure: Option<&str>) -> String {
    let name = structure.unwrap_or_default();
    match choice {
        IntakeChoice::Keep => {
            "They keep it as it is: propose its own structure from structure_survey \
             with structure_propose and use_here, then record what was read. guide intake says \
             in what order."
                .into()
        }
        IntakeChoice::NewOnly => format!(
            "New code keeps to {name}, and what the old code breaks stays listed until a task \
             touches it. Record what was read, each layer placed where its code lives now. \
             guide intake says in what order."
        ),
        IntakeChoice::Reorder => format!(
            "All of it goes in order under {name}. Record what was read, with the map as it \
             should be, then write one plan that moves the code there. guide intake says how to \
             keep it safe."
        ),
    }
}
