//! Classify every proposal and decision revision, the Planner's and external agents', from one
//! project snapshot: each is an agent's and waits on the person until answered.
use crate::{
    AnsweredItem, AnsweredOutcome, DecisionState, Design, DesignError, ProjectId, ProposalStatus,
    Waiting, WaitingItem,
};
use core_standards::ExceptionState;
use std::collections::BTreeMap;

impl Design {
    pub async fn waiting(&self, project: &ProjectId) -> Result<Waiting, DesignError> {
        let rows = self.store.waiting(project).await?;
        let latest: BTreeMap<_, _> = rows
            .decisions
            .iter()
            .map(|decision| (decision.id.clone(), decision.version))
            .collect();
        let mut waiting = Waiting {
            items: Vec::new(),
            answered: Vec::new(),
        };
        for row in rows.vision {
            let outcome = proposal_outcome(row.status, row.outdated, row.withdrawn_at.is_some());
            waiting.push(WaitingItem::Vision(row), outcome);
        }
        for row in rows.map {
            let outcome = proposal_outcome(row.status, row.outdated, row.withdrawn_at.is_some());
            waiting.push(WaitingItem::Map(row), outcome);
        }
        for row in rows.roadmap {
            let outcome = proposal_outcome(row.status, row.outdated, row.withdrawn_at.is_some());
            waiting.push(WaitingItem::Roadmap(row), outcome);
        }
        for row in rows.decisions {
            let outcome = match row.state {
                _ if row.withdrawn_at.is_some() => Some(AnsweredOutcome::Withdrawn),
                DecisionState::Proposed if row.version == latest[&row.id] => None,
                DecisionState::Proposed | DecisionState::Superseded => {
                    Some(AnsweredOutcome::Superseded)
                }
                DecisionState::Accepted => Some(AnsweredOutcome::Approved),
                DecisionState::Declined => Some(AnsweredOutcome::Declined),
            };
            waiting.push(WaitingItem::Decision(row), outcome);
        }
        for row in rows.exceptions.into_iter().filter(|e| e.asked()) {
            let outcome = match row.state {
                ExceptionState::Asked => None,
                ExceptionState::Granted => Some(AnsweredOutcome::Approved),
                ExceptionState::Declined => Some(AnsweredOutcome::Declined),
                ExceptionState::Withdrawn => Some(AnsweredOutcome::Withdrawn),
            };
            waiting.push(WaitingItem::Exception(row), outcome);
        }
        waiting.items.sort_by(|a, b| a.order().cmp(&b.order()));
        waiting
            .answered
            .sort_by(|a, b| b.item.order().cmp(&a.item.order()));
        Ok(waiting)
    }
}

fn proposal_outcome(
    status: ProposalStatus,
    outdated: bool,
    withdrawn: bool,
) -> Option<AnsweredOutcome> {
    match status {
        _ if withdrawn => Some(AnsweredOutcome::Withdrawn),
        ProposalStatus::Pending if outdated => Some(AnsweredOutcome::Outdated),
        ProposalStatus::Pending => None,
        ProposalStatus::Approved => Some(AnsweredOutcome::Approved),
        ProposalStatus::Superseded => Some(AnsweredOutcome::Superseded),
        ProposalStatus::Declined => Some(AnsweredOutcome::Declined),
    }
}

impl Waiting {
    fn push(&mut self, item: WaitingItem, outcome: Option<AnsweredOutcome>) {
        match outcome {
            Some(outcome) => self.answered.push(AnsweredItem { item, outcome }),
            None => self.items.push(item),
        }
    }
}

impl WaitingItem {
    fn order(&self) -> (&str, &str, i64) {
        match self {
            Self::Vision(row) => (&row.created_at, &row.id, 0),
            Self::Map(row) => (&row.created_at, &row.id, 0),
            Self::Roadmap(row) => (&row.created_at, &row.id, 0),
            Self::Decision(row) => (&row.created_at, &row.id, row.version),
            Self::Exception(row) => (&row.created_at, &row.id, 0),
        }
    }
}
