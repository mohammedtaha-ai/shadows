//! One job: taking in a project whose code Shadows did not build — the `Intake` service.
//!
//! `core-intake` holds what is known of it; this runs it: `reading` sends one reader over
//! each area and follows it to its report, `report` measures the structures the Planner
//! names against the code, and `choice` puts the person's choice in force. It holds no table.

mod choice;
mod error;
mod prompt;
mod reading;
mod report;

use std::sync::Arc;

use code_record::CodeRecord;
use codebase::{Codebase, IndexState};
use core_db::{CommandContext, Storage, StorageError};
use core_grants::{Grant, GrantKind};
use core_harness::Harness;
use core_intake::{IntakeChoice, IntakeLeft, IntakeRecord, IntakeState, IntakeView, ReaderChoice};
use core_plans::Plans;
use core_projects::{ProjectId, Projects};
use core_runs::Runs;
use core_standards::Standards;
use core_threads::Threads;
use core_turns::Turns;

pub use choice::{IntakeChoose, IntakeChosen};
pub use error::ProjectIntakeError;
pub use reading::{IntakeNotice, IntakeStart};
pub use report::{CandidateInput, IntakeWrite};

type Result<T, E = ProjectIntakeError> = std::result::Result<T, E>;

/// Taking a project in. Cheap to clone: each service it calls is.
#[derive(Clone)]
pub struct Intake {
    storage: Arc<Storage>,
    record: IntakeRecord,
    code: Codebase,
    code_record: CodeRecord,
    standards: Standards,
    projects: Projects,
    threads: Arc<Threads>,
    harness: Arc<Harness>,
    turns: Turns,
    runs: Runs,
}

impl Intake {
    /// Each argument is one service Intake calls, built once in AppCore.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        storage: Arc<Storage>,
        code: Codebase,
        code_record: CodeRecord,
        standards: Standards,
        projects: Projects,
        threads: Arc<Threads>,
        harness: Arc<Harness>,
        turns: Turns,
        runs: Runs,
    ) -> Self {
        Self {
            record: IntakeRecord::new(storage.clone()),
            storage,
            code,
            code_record,
            standards,
            projects,
            threads,
            harness,
            turns,
            runs,
        }
    }

    /// Where the project stands. A project whose files nobody listed yet is listed now, as
    /// a sent message would have it listed.
    pub async fn view(&self, project: &ProjectId) -> Result<IntakeView> {
        let planned = self.planned(project).await?;
        let mut view = self.record.view(project, planned).await?;
        if self.projects.get(project).await?.assistant {
            view.state = IntakeState::Known;
            return Ok(view);
        }
        if view.state == IntakeState::Known && view.report.is_none() && !planned {
            match self.code.status(project).await?.state {
                IndexState::Inactive if view.size.files == 0 => {
                    self.code.touch(project).await;
                    view.state = IntakeState::Indexing;
                }
                IndexState::Indexing { .. } => view.state = IntakeState::Indexing,
                _ => {}
            }
        }
        let ordered = matches!(
            view.choice,
            Some(IntakeChoice::NewOnly | IntakeChoice::Reorder)
        );
        if ordered && matches!(view.state, IntakeState::Recording | IntakeState::Done) {
            let (placed, files) = self.code_record.placed(project).await?;
            view.left = (placed > 0).then_some(IntakeLeft {
                violations: self.code_record.violations(project).await?.count,
                placed,
                files,
            });
        }
        if view.reader.is_none() && view.state == IntakeState::Offered {
            view.reader = self.default_reader().await;
        }
        Ok(view)
    }

    async fn planned(&self, project: &ProjectId) -> Result<bool> {
        let read = self.storage.reader().acquire().await;
        let mut read = read.map_err(StorageError::from)?;
        Ok(Plans::planned_in(&mut read, project).await?)
    }

    /// The smallest model each harness names, on the first that answers: reading is wide,
    /// not deep, and costs the person's own limit.
    async fn default_reader(&self) -> Option<ReaderChoice> {
        for harness in shadows_agent::policy::EXECUTOR_HARNESSES {
            let Ok(catalog) = self.harness.catalog(harness).await else {
                continue;
            };
            let small = |id: &str| ["haiku", "mini", "nano"].iter().any(|n| id.contains(n));
            let named = (catalog.models.iter())
                .find(|m| small(&m.id.to_lowercase()) || small(&m.label.to_lowercase()));
            if let Some(model) = named.or(catalog.models.last()) {
                let efforts: Vec<&str> = (model.efforts.iter())
                    .filter(|effort| effort.enabled)
                    .map(|effort| effort.id.as_str())
                    .collect();
                let effort = efforts
                    .iter()
                    .find(|id| **id == "medium")
                    .or(efforts.first());
                return Some(ReaderChoice {
                    harness: harness.to_string(),
                    model: model.id.clone(),
                    effort: effort.map(|id| id.to_string()),
                });
            }
        }
        None
    }

    /// An agent's own command: a Planner and an external agent repeat a call by its state,
    /// which every method here checks, not by an id.
    fn command(grant: &Grant, kind: &str) -> CommandContext {
        let mut ctx = CommandContext::user(
            uuid::Uuid::new_v4().to_string(),
            kind,
            serde_json::json!({ "project": grant.project_id }),
        );
        (ctx.principal_kind, ctx.principal_id) = match (&grant.kind, &grant.thread_id) {
            (GrantKind::Thread, Some(thread)) => ("Thread".into(), thread.to_string()),
            _ => ("Grant".into(), grant.id.to_string()),
        };
        ctx
    }

    /// The caller must be an agent that plans: a Planner, or an external one.
    fn plans(grant: &Grant) -> Result<()> {
        match grant.kind {
            GrantKind::Thread | GrantKind::Project => Ok(()),
            _ => Err(core_grants::GrantsError::GrantScope.into()),
        }
    }
}
