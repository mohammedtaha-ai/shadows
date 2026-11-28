//! Checking a proposed roadmap against its action and the parts and outcomes it names.
use super::{
    hierarchy::{HierarchyRows, Tree},
    outcomes::OutcomesRows,
};
use crate::{Finding, MapRefusal, ProjectId, StorageError};
use crate::{Outcome, OutcomeId, ProposedOutcome, RoadmapAction, RoadmapPropose};
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, BTreeSet};

/// Shape rules that need no database: counts, names, keys, parents and parts per action.
impl RoadmapShapeRows {
    pub(super) fn validate(args: &mut RoadmapPropose) -> Result<(), MapRefusal> {
        let mut findings = Vec::new();
        let count_ok = match args.action {
            RoadmapAction::First => !args.outcomes.is_empty(),
            RoadmapAction::Add | RoadmapAction::Change => args.outcomes.len() == 1,
            RoadmapAction::Remove => args.outcomes.is_empty(),
        };
        if !count_ok {
            findings.push(Finding::new(
                "invalid_outcome_count",
                "outcomes",
                "first needs outcomes; add/change needs exactly one; remove needs none",
            ));
        }
        let names = matches!(args.action, RoadmapAction::Change | RoadmapAction::Remove);
        if names != args.outcome_id.is_some() {
            findings.push(Finding::new(
                "invalid_outcome_id",
                "outcome_id",
                "only a change or remove names outcome_id",
            ));
        }
        if args
            .outcome_id
            .as_ref()
            .is_some_and(|id| uuid::Uuid::parse_str(id.as_str()).is_err())
        {
            findings.push(Finding::new(
                "invalid_outcome_id",
                "outcome_id",
                "outcome_id must be a UUID",
            ));
        }
        let mut keys = BTreeSet::new();
        for (i, outcome) in args.outcomes.iter_mut().enumerate() {
            outcome.content.title = outcome.content.title.trim().to_owned();
            if outcome.content.title.is_empty() {
                findings.push(Finding::new(
                    "missing_title",
                    format!("outcomes[{i}].content.title"),
                    "an outcome needs a title",
                ));
            }
            if outcome.parts.is_empty() {
                findings.push(Finding::new(
                    "missing_parts",
                    format!("outcomes[{i}].parts"),
                    "an outcome references at least one part",
                ));
            }
            let slug = !outcome.key.is_empty()
                && outcome
                    .key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !slug || !keys.insert(outcome.key.clone()) {
                findings.push(Finding::new(
                    "invalid_outcome_key",
                    format!("outcomes[{i}].key"),
                    "outcome keys are unique slugs",
                ));
            }
            match args.action {
                RoadmapAction::First if outcome.parent.is_some() => {
                    findings.push(Finding::new(
                        "invalid_parent",
                        format!("outcomes[{i}].parent"),
                        "a first roadmap names parent_key only",
                    ));
                }
                RoadmapAction::Add if outcome.parent_key.is_some() => {
                    findings.push(Finding::new(
                        "invalid_parent",
                        format!("outcomes[{i}].parent_key"),
                        "an add names an existing parent, not parent_key",
                    ));
                }
                RoadmapAction::Change if outcome.parent_key.is_some() => {
                    findings.push(Finding::new(
                        "invalid_parent",
                        format!("outcomes[{i}].parent_key"),
                        "a change names its parent outcome, not parent_key",
                    ));
                }
                _ => {}
            }
        }
        if args.action == RoadmapAction::First {
            check_parent_keys(&args.outcomes, &mut findings);
        }
        MapRefusal::check(findings)
    }
}

/// Every parent_key names another outcome of the proposal, and no chain loops.
fn check_parent_keys(outcomes: &[ProposedOutcome], findings: &mut Vec<Finding>) {
    let parents: BTreeMap<_, _> = outcomes
        .iter()
        .map(|o| (o.key.as_str(), o.parent_key.as_deref()))
        .collect();
    for (i, outcome) in outcomes.iter().enumerate() {
        let path = format!("outcomes[{i}].parent_key");
        let mut visited = BTreeSet::from([outcome.key.as_str()]);
        let mut parent = outcome.parent_key.as_deref();
        while let Some(key) = parent {
            if !visited.insert(key) {
                findings.push(Finding::new(
                    "outcome_cycle",
                    path,
                    "outcome containment cycle",
                ));
                break;
            }
            let Some(next) = parents.get(key) else {
                findings.push(Finding::new(
                    "missing_parent",
                    path,
                    "parent_key names no outcome of this proposal",
                ));
                break;
            };
            parent = *next;
        }
    }
}

impl RoadmapShapeRows {
    pub(super) async fn approvable_in(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        action: RoadmapAction,
        outcome_id: Option<&OutcomeId>,
        outcomes: &[ProposedOutcome],
        planned: &BTreeSet<String>,
    ) -> Result<Vec<Finding>, StorageError> {
        let mut findings = Vec::new();
        match (action, outcome_id, outcomes) {
            (RoadmapAction::First, _, _) => check_parent_keys(outcomes, &mut findings),
            (RoadmapAction::Change, Some(id), [outcome]) => {
                let parent = outcome.parent.as_ref().map(OutcomeId::as_str);
                if HierarchyRows::would_cycle(conn, Tree::Outcomes, project, id.as_str(), parent)
                    .await?
                {
                    findings.push(Finding::new(
                        "outcome_cycle",
                        "outcomes[0].parent",
                        format!("moving outcome {id} here would create a containment cycle"),
                    ));
                }
            }
            (RoadmapAction::Remove, Some(id), _) => {
                let has_children: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM design_outcome
                                   WHERE project_id = ? AND parent_id = ?)",
                )
                .bind(project.as_str())
                .bind(id.as_str())
                .fetch_one(&mut *conn)
                .await?;
                if has_children {
                    findings.push(Finding::new(
                        "outcome_has_children",
                        "outcome_id",
                        format!("outcome {id} has children"),
                    ));
                }
                if planned.contains(id.as_str()) {
                    findings.push(Finding::new(
                        "outcome_has_plans",
                        "outcome_id",
                        format!("outcome {id} has plans"),
                    ));
                }
            }
            _ => {}
        }
        Ok(findings)
    }
}

/// A roadmap is proposed and approved only after the map is approved.
impl RoadmapShapeRows {
    pub(super) async fn require_map(
        conn: &mut SqliteConnection,
        project: &ProjectId,
    ) -> Result<(), crate::DesignError> {
        let map: Option<i64> =
            sqlx::query_scalar("SELECT map_revision FROM design_workspace WHERE project_id=?")
                .bind(project.as_str())
                .fetch_optional(&mut *conn)
                .await?;
        if map.unwrap_or(0) == 0 {
            return Err(crate::DesignError::StageBlocked(
                "map not approved: approve the map first".into(),
            ));
        }
        Ok(())
    }
}

/// Each referenced part's snapshot at proposal time; an unknown part refuses it.
impl RoadmapShapeRows {
    pub(super) async fn part_snapshots(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        args: &RoadmapPropose,
    ) -> Result<BTreeMap<String, String>, StorageError> {
        let mut snapshots = BTreeMap::new();
        for part in args.outcomes.iter().flat_map(|o| &o.parts) {
            let snapshot = RoadmapShapeRows::part_snapshot(conn, project, part.as_str())
                .await?
                .ok_or_else(|| {
                    StorageError::Constraint(format!(
                        "part {part} does not belong to project {project}"
                    ))
                })?;
            snapshots.insert(part.to_string(), snapshot);
        }
        Ok(snapshots)
    }
}

/// What a card depends on in a part: its content. Linking a plan or reordering
/// raises the part's revision but leaves this unchanged.
impl RoadmapShapeRows {
    pub(super) async fn part_snapshot(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        part: &str,
    ) -> Result<Option<String>, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT content_json FROM design_part WHERE project_id=? AND id=?")
                .bind(project.as_str())
                .bind(part)
                .fetch_optional(&mut *conn)
                .await?,
        )
    }
}

/// What a change or remove depends on in its outcome: its parent and content.
impl RoadmapShapeRows {
    pub(super) fn outcome_snapshot(outcome: &Outcome) -> Result<String, StorageError> {
        Ok(serde_json::to_string(&(&outcome.parent, &outcome.content))?)
    }
}

/// The outcome a change or remove names, and the existing parent an outcome names.
impl RoadmapShapeRows {
    pub(super) async fn existing(
        conn: &mut SqliteConnection,
        project: &ProjectId,
        args: &RoadmapPropose,
    ) -> Result<Option<Outcome>, StorageError> {
        let unknown = |id: &OutcomeId| {
            StorageError::Constraint(format!("outcome {id} does not belong to project {project}"))
        };
        if let Some(parent) = args.outcomes.iter().find_map(|o| o.parent.as_ref()) {
            OutcomesRows::load(conn, project, parent)
                .await
                .map_err(|_| unknown(parent))?;
        }
        let Some(id) = &args.outcome_id else {
            return Ok(None);
        };
        let outcome = OutcomesRows::load(conn, project, id)
            .await
            .map_err(|_| unknown(id))?;
        Ok(Some(outcome))
    }
}

pub(crate) struct RoadmapShapeRows;

#[cfg(feature = "test-support")]
impl crate::Design {
    pub fn validate_roadmap_for_test(args: &mut RoadmapPropose) -> Result<(), MapRefusal> {
        RoadmapShapeRows::validate(args)
    }
}
