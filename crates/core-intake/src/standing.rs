//! One job: where a project stands on being known, from its record and the facts around it,
//! and what that means: the line a Planner hears, and whether new work may be planned.

use codebase::{CodeArea, CodeSize, Codebase};
use core_db::StorageError;
use core_design::Design;
use core_projects::ProjectId;
use sqlx::SqliteConnection;

use crate::{IntakeError, IntakeRecord, IntakeState, ReadingState};

/// Fewer files of a programming language than this are a scaffold or a first try.
const REAL_CODE: u32 = 10;
/// What one reader spends beside the code: its instructions, tools and report.
const TOKENS_PER_AREA: u64 = 45_000;
/// Measured with a small model over a real project; what a cache answers is counted a tenth.
const TOKENS_PER_BYTE: f64 = 0.8;

/// The state with what it was told from.
pub(crate) struct Standing {
    pub(crate) state: IntakeState,
    pub(crate) size: CodeSize,
}

impl IntakeState {
    /// Nothing is owed: new work may be planned.
    pub fn settled(self) -> bool {
        matches!(
            self,
            Self::Known | Self::Indexing | Self::Recording | Self::Done | Self::Skipped
        )
    }
}

pub(crate) fn estimate(areas: &[CodeArea]) -> u64 {
    let code: u64 = areas.iter().map(|area| area.bytes).sum();
    let tokens = areas.len() as u64 * TOKENS_PER_AREA + (code as f64 * TOKENS_PER_BYTE) as u64;
    tokens.div_ceil(10_000) * 10_000
}

impl IntakeRecord {
    /// `planned`: the project has a plan, which only Plans knows.
    pub(crate) async fn standing_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        planned: bool,
    ) -> Result<Standing, StorageError> {
        let size = Codebase::size_in(conn, project).await?;
        let (map, roadmap) = Design::approved_in(conn, project).await?;
        let row = Self::row_in(conn, project).await?;
        let state = match row {
            None if map > 0 || planned || size.code_files < REAL_CODE => IntakeState::Known,
            None => IntakeState::Offered,
            Some(row) if row.state == "skipped" => IntakeState::Skipped,
            Some(row) if row.choice.is_some() && roadmap > 0 => IntakeState::Done,
            Some(row) if row.choice.is_some() => IntakeState::Recording,
            Some(row) if row.report_json.is_some() => IntakeState::Choice,
            Some(row) if row.state == "stopped" => IntakeState::Stopped,
            Some(_) => {
                let areas = Self::areas_in(conn, project).await?;
                let open = |state| matches!(state, ReadingState::Waiting | ReadingState::Reading);
                if areas.iter().any(|area| open(area.state)) {
                    IntakeState::Reading
                } else {
                    IntakeState::Report
                }
            }
        };
        Ok(Standing { state, size })
    }

    /// Refuses new plans while the project's own code is not known.
    pub async fn require_known_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        planned: bool,
    ) -> Result<(), IntakeError> {
        let standing = Self::standing_in(conn, project, planned).await?;
        if standing.state.settled() {
            return Ok(());
        }
        let what = match standing.state {
            IntakeState::Offered => {
                "this project has code Shadows did not build and nobody has read it. Offer the \
                 person to take it in: intake_run with action start"
            }
            IntakeState::Reading => "readers are still going over this project's code",
            IntakeState::Stopped => {
                "the reading of this project's code is stopped: intake_run with action start goes \
                 on with what is left"
            }
            IntakeState::Report => {
                "this project's code was read and has no report yet: intake_get, then \
                 intake_report"
            }
            _ => {
                "the person has not said yet what happens with this project's structure: ask, \
                 then intake_choose"
            }
        };
        Err(IntakeError::NotYet(format!(
            "{what}. Nothing new is planned before that, unless the person wants none of it: \
             intake_run with action skip"
        )))
    }

    /// What a Planner hears of it each turn; None when there is nothing to say. While it is
    /// not `settled` it stands in place of the stage, which would send it to design first.
    pub async fn line_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        planned: bool,
    ) -> Result<Option<(IntakeState, String)>, StorageError> {
        let Standing { state, size } = Self::standing_in(conn, project, planned).await?;
        let line = match state {
            IntakeState::Known
            | IntakeState::Indexing
            | IntakeState::Done
            | IntakeState::Skipped => return Ok(None),
            IntakeState::Offered => {
                let areas = Codebase::areas_in(conn, project).await?;
                format!(
                    "This project holds code Shadows does not know: {}. Offer once to take it in \
                     before anything is planned: {} readers go over it and change nothing, for \
                     about {}k tokens of the person's limit. guide intake says how.",
                    counted(&size),
                    areas.len(),
                    estimate(&areas) / 1000,
                )
            }
            IntakeState::Reading | IntakeState::Stopped => {
                let areas = Self::areas_in(conn, project).await?;
                let read = areas
                    .iter()
                    .filter(|a| a.state == ReadingState::Read)
                    .count();
                let row = Self::row_in(conn, project).await?;
                match (state, row.and_then(|row| row.why)) {
                    (IntakeState::Reading, _) => format!(
                        "Readers are going over the project's code: {read} of {} areas are in. \
                         You are told when all are.",
                        areas.len()
                    ),
                    (_, why) => format!(
                        "The reading of the project's code is stopped at {read} of {} areas ({}). \
                         intake_run with action start goes on with the rest, when the person \
                         wants it.",
                        areas.len(),
                        why.unwrap_or_else(|| "by the person".into()),
                    ),
                }
            }
            IntakeState::Report => {
                "The project's code is read. Read the areas with intake_get and \
                 write the report with intake_report; guide intake says how."
                    .into()
            }
            IntakeState::Choice => {
                "The person has your report of their project and has not chosen \
                 yet: keep its structure, a structure for new work only, or put all of it in \
                 order. When they say it, intake_choose."
                    .into()
            }
            IntakeState::Recording => "The project was taken in. Record what was read (vision, \
                 map, technologies, tables, screens, flows, decisions, environment, and what \
                 already works as finished outcomes); guide intake says how."
                .into(),
        };
        Ok(Some((state, format!("[Shadows] {line}"))))
    }
}

/// `64 files (php 40, typescript 12, tsx 8)`.
fn counted(size: &CodeSize) -> String {
    let shown: Vec<String> = (size.languages.iter().take(4))
        .map(|l| format!("{} {}", l.language, l.files))
        .collect();
    format!("{} files ({})", size.files, shown.join(", "))
}
