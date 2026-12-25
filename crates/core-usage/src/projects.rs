//! Grouping the project turns by project, agent program and kind of session.
use super::model::{
    AgentUsage, ProjectSession, ProjectTurnRow, ProjectTurns, ProjectUsage, SessionUsage,
    TurnTotals,
};
use super::report::{Period, Spent, added, largest_first};
use core_db::StorageError;
use std::collections::BTreeMap;
use time::OffsetDateTime;

impl TurnTotals {
    fn add(&mut self, spent: Option<Spent>, on_subscription: bool) -> Result<(), StorageError> {
        self.turns = added(self.turns, 1)?;
        self.unreported = added(self.unreported, u64::from(spent.is_none()))?;
        self.on_subscription = added(self.on_subscription, u64::from(on_subscription))?;
        let spent = spent.unwrap_or_default();
        self.tokens_in = added(self.tokens_in, spent.input)?;
        self.tokens_out = added(self.tokens_out, spent.output)?;
        Ok(())
    }

    fn tokens(&self) -> (u64, u64) {
        (self.tokens_in, self.tokens_out)
    }
}

/// One project's turns, named as the latest of them does, by recorded time then operation id.
struct ProjectGroup {
    totals: TurnTotals,
    name: String,
    named_at: (OffsetDateTime, String),
}

/// The running groups of the project turns, fed one row at a time like `Accumulator`.
pub(super) struct ProjectAccumulator {
    period: Period,
    total: TurnTotals,
    projects: BTreeMap<String, ProjectGroup>,
    agents: BTreeMap<(String, String), TurnTotals>,
    sessions: BTreeMap<ProjectSession, TurnTotals>,
}

impl ProjectAccumulator {
    pub(super) fn new(period: Period) -> Self {
        Self {
            period,
            total: TurnTotals::default(),
            projects: BTreeMap::new(),
            agents: BTreeMap::new(),
            sessions: BTreeMap::new(),
        }
    }

    /// Adds one row when it lies exactly inside the period.
    pub(super) fn push(&mut self, row: ProjectTurnRow) -> Result<(), StorageError> {
        let Some(when) = self.period.when(&row.recorded_at)? else {
            return Ok(());
        };
        let spent = row.counts.spent()?;
        let session = ProjectSession::from_stored(&row.session)
            .ok_or_else(|| StorageError::Unavailable("unknown usage session".into()))?;
        let at = (when, row.operation_id);
        let project = (self.projects)
            .entry(row.project_id)
            .or_insert_with(|| ProjectGroup {
                totals: TurnTotals::default(),
                name: row.project_name.clone(),
                named_at: at.clone(),
            });
        if at > project.named_at {
            (project.name, project.named_at) = (row.project_name, at);
        }
        project.totals.add(spent, row.on_subscription)?;
        self.agents
            .entry((row.harness, row.model))
            .or_default()
            .add(spent, row.on_subscription)?;
        self.sessions
            .entry(session)
            .or_default()
            .add(spent, row.on_subscription)?;
        self.total.add(spent, row.on_subscription)
    }

    /// The groups, largest token total first, ties by key.
    pub(super) fn finish(self, since: String) -> ProjectTurns {
        let mut by_project: Vec<_> = self
            .projects
            .into_iter()
            .map(|(project_id, group)| ProjectUsage {
                project_id,
                name: group.name,
                totals: group.totals,
            })
            .collect();
        let mut by_agent: Vec<_> = self
            .agents
            .into_iter()
            .map(|((harness, model), totals)| AgentUsage {
                harness,
                model,
                totals,
            })
            .collect();
        let mut by_session: Vec<_> = self
            .sessions
            .into_iter()
            .map(|(session, totals)| SessionUsage { session, totals })
            .collect();
        largest_first(&mut by_project, |row| row.totals.tokens());
        largest_first(&mut by_agent, |row| row.totals.tokens());
        largest_first(&mut by_session, |row| row.totals.tokens());
        ProjectTurns {
            since,
            total: self.total,
            by_project,
            by_agent,
            by_session,
        }
    }
}
