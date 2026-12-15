//! Codex designer instructions and the built-in design skills.

use core_db::CommandContext;
use core_projects::ProjectId;

use crate::{Instructions, InstructionsError, InstructionsVersion, store::InstructionRole};

const BASE_PROMPT: &str = include_str!("../assets/ui-ux/role.md");
const STARTER_SKILLS: &[DesignerSkill] = &[
    DesignerSkill {
        name: "screen-layout",
        version: 1,
        body: include_str!("../assets/ui-ux/screen-layout.md"),
    },
    DesignerSkill {
        name: "screen-states",
        version: 1,
        body: include_str!("../assets/ui-ux/screen-states.md"),
    },
];

#[derive(Clone, serde::Serialize, utoipa::ToSchema)]
pub struct DesignerSkill {
    pub name: &'static str,
    pub version: u32,
    pub body: &'static str,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct DesignerInstructions {
    pub base_prompt: &'static str,
    pub starter_skills: Vec<DesignerSkill>,
    pub project: Option<InstructionsVersion>,
}

impl Instructions {
    pub async fn designer_instructions(
        &self,
        project: &ProjectId,
    ) -> Result<DesignerInstructions, InstructionsError> {
        Ok(DesignerInstructions {
            base_prompt: BASE_PROMPT,
            starter_skills: STARTER_SKILLS.to_vec(),
            project: self
                .store
                .current(project, InstructionRole::Designer)
                .await?,
        })
    }

    pub async fn save_designer_instructions(
        &self,
        command_id: String,
        project: &ProjectId,
        body: &str,
    ) -> Result<InstructionsVersion, InstructionsError> {
        let params = serde_json::json!({ "project": project, "body": body });
        let command = CommandContext::user(command_id, "CodexDesignerInstructionsSave", params);
        Ok(self
            .store
            .save(&command, project, body, InstructionRole::Designer)
            .await?)
    }
}
