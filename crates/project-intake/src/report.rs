//! One job: the Planner's report of the whole project. It names the structures worth
//! comparing and where each layer's code lives now; Shadows counts what each would break.

use core_design::LayerName;
use core_grants::Grant;
use core_intake::{
    ChoiceAdvice, CodeFinding, IntakeReport, IntakeView, LayerPlace, StructureCandidate,
    StructureFit,
};

use crate::{Intake, ProjectIntakeError, Result};

/// Sentences of each candidate's first violations.
const EXAMPLES: usize = 12;

/// A structure to measure the code against.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct CandidateInput {
    /// Its id, from structure_list.
    pub structure: String,
    /// Where each of its layers' code lives now; a layer may have several places, and one
    /// this project has nothing of is left out.
    pub places: Vec<LayerPlace>,
}

/// The report as the Planner writes it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct IntakeWrite {
    /// What the project is and does, for the person: a short paragraph.
    pub what_it_is: String,
    /// How its code is divided today.
    pub how_it_is_divided: String,
    /// What is worth keeping.
    pub good: Vec<String>,
    /// What is wrong, most important first, each with a few `path:line` that show it.
    pub wrong: Vec<CodeFinding>,
    /// The structure you recommend; left out when its own suits it best.
    #[serde(default)]
    pub fits: Option<StructureFit>,
    /// One to three structures of the library, that of its framework first.
    #[serde(default)]
    pub candidates: Vec<CandidateInput>,
    /// What you would do in their place.
    pub advises: ChoiceAdvice,
}

impl Intake {
    /// Keeps the report with Shadows' counts, and answers the whole intake for the Planner to
    /// put before the person.
    pub async fn write_report(&self, grant: &Grant, write: IntakeWrite) -> Result<IntakeView> {
        Self::plans(grant)?;
        let project = &grant.project_id;
        if write.what_it_is.trim().is_empty() || write.how_it_is_divided.trim().is_empty() {
            return Err(ProjectIntakeError::Invalid(
                "what_it_is and how_it_is_divided are the report: write both".into(),
            ));
        }
        self.check_places(project, write.wrong.iter().flat_map(|f| &f.examples))
            .await?;
        let mut candidates = Vec::new();
        for input in write.candidates {
            candidates.push(self.measure(project, input).await?);
        }
        if let Some(fit) = &write.fits
            && !candidates.iter().any(|c| c.structure == fit.structure)
        {
            return Err(ProjectIntakeError::Invalid(format!(
                "fits names {}, which is not among the candidates: measure it too",
                fit.structure
            )));
        }
        let report = IntakeReport {
            what_it_is: write.what_it_is,
            how_it_is_divided: write.how_it_is_divided,
            good: write.good,
            wrong: write.wrong,
            fits: write.fits,
            candidates,
            advises: Some(write.advises),
            written_at: core_db::Storage::now(),
        };
        let ctx = Self::command(grant, "intake.report");
        self.record.keep_report(ctx, project, &report).await?;
        self.view(project).await
    }

    async fn measure(
        &self,
        project: &core_projects::ProjectId,
        input: CandidateInput,
    ) -> Result<StructureCandidate> {
        let structure = self.standards.structure(&input.structure, None).await?;
        let mut unknown = Vec::new();
        let mut places = Vec::new();
        for place in &input.places {
            let named = place.layer.split_once('.').filter(|(part, layer)| {
                (structure.content.parts.iter())
                    .any(|k| k.name == *part && k.layers.iter().any(|l| l.id == *layer))
            });
            match named {
                Some((part, layer)) => places.push((
                    LayerName {
                        part: part.into(),
                        layer: layer.into(),
                    },
                    place.path.clone(),
                )),
                None => unknown.push(place.layer.clone()),
            }
        }
        if !unknown.is_empty() {
            return Err(ProjectIntakeError::Invalid(format!(
                "{} has no layer {}: write kind.layer as structure_get names them",
                structure.name,
                unknown.join(", ")
            )));
        }
        let content = &structure.content;
        let trial = (self.code_record)
            .violations_at(project, content, &places)
            .await?;
        if !trial.empty.is_empty() {
            return Err(ProjectIntakeError::Invalid(format!(
                "no file of the project is there: {}. Leave out a layer it has no code for",
                trial.empty.join("; ")
            )));
        }
        Ok(StructureCandidate {
            structure: structure.id,
            name: structure.name,
            number: structure.number,
            places: input.places,
            violations: trial.violations.len() as u32,
            examples: (trial.violations.iter().take(EXAMPLES))
                .map(|v| v.told())
                .collect(),
            placed: trial.placed,
            files: trial.files,
            outside: trial.outside,
        })
    }
}
