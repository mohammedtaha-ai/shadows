//! Classify external proposals from one project snapshot.
use crate::{
    AnsweredItem, AnsweredOutcome, DecisionState, Design, DesignError, ProjectId, ProposalStatus,
    Waiting, WaitingItem,
};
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
        for row in rows.vision.into_iter().filter(|row| row.grant_id.is_some()) {
            let outcome = proposal_outcome(row.status, row.outdated);
            waiting.push(WaitingItem::Vision(row), outcome);
        }
        for row in rows.map.into_iter().filter(|row| row.grant_id.is_some()) {
            let outcome = proposal_outcome(row.status, row.outdated);
            waiting.push(WaitingItem::Map(row), outcome);
        }
        for row in rows
            .roadmap
            .into_iter()
            .filter(|row| row.grant_id.is_some())
        {
            let outcome = proposal_outcome(row.status, row.outdated);
            waiting.push(WaitingItem::Roadmap(row), outcome);
        }
        for row in rows
            .decisions
            .into_iter()
            .filter(|row| row.grant_id.is_some())
        {
            let outcome = match row.state {
                DecisionState::Proposed if row.version == latest[&row.id] => None,
                DecisionState::Proposed | DecisionState::Superseded => {
                    Some(AnsweredOutcome::Superseded)
                }
                DecisionState::Accepted => Some(AnsweredOutcome::Approved),
                DecisionState::Declined => Some(AnsweredOutcome::Declined),
            };
            waiting.push(WaitingItem::Decision(row), outcome);
        }
        waiting.items.sort_by(|a, b| a.order().cmp(&b.order()));
        waiting
            .answered
            .sort_by(|a, b| b.item.order().cmp(&a.item.order()));
        Ok(waiting)
    }
}

fn proposal_outcome(status: ProposalStatus, outdated: bool) -> Option<AnsweredOutcome> {
    match status {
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
        }
    }
}
