//! One job: keeping, of what was recorded since a person's last look, what is still so.
use std::collections::HashMap;

use core_db::StorageError;
use core_design::{DecisionRecord, DecisionState};
use core_events::StoredEvent;
use core_projects::ProjectId;
use core_runs::{StandingTask, StandsOver, TaskStanding};
use core_turns::OpenQuestion;
use serde_json::Value;

use super::read::Live;
use super::{ChangeKind, RecentChange, RecentChanges};
use crate::StandingPlace;

/// The events a change is told from.
pub(super) const KINDS: &[&str] = &[
    "TaskProgressChanged",
    "WorkflowFrozen",
    "DecisionAccepted",
    "PersonQuestionChanged",
];

/// The newest events read of one project; past them only that there is more is said.
pub(super) const EVENTS_MAX: i64 = 5_000;

const ITEMS_MAX: usize = 30;

/// A thing as a change tells it.
struct Named {
    title: String,
    at: StandingPlace,
    /// What a done task's mark stands over.
    stands_over: Option<StandsOver>,
}

impl Named {
    fn new(title: &str, at: StandingPlace) -> Self {
        Self {
            title: title.to_owned(),
            at,
            stands_over: None,
        }
    }
}

/// What is so of a project now, each thing by what its event says of it.
#[derive(Default)]
pub(super) struct Now {
    /// Done tasks by number and the moment they were marked.
    done: HashMap<(u32, String), Named>,
    /// Stopped tasks by their attempt and the moment it ended.
    stopped: HashMap<(String, String), Named>,
    /// The approved versions work goes by, by their id.
    approved: HashMap<String, Named>,
    /// Accepted decisions by id and version.
    decisions: HashMap<(String, i64), Named>,
    /// Open questions by id.
    questions: HashMap<String, Named>,
}

impl Now {
    /// `stopped` and `questions` are every project's: the events say which are `project`'s.
    pub(super) fn of(
        project: &ProjectId,
        live: &[Live],
        stopped: &[StandingTask],
        questions: &[OpenQuestion],
    ) -> Self {
        let mut now = Self::default();
        for version in live {
            let at = StandingPlace {
                workflow_id: Some(version.plan.workflow_id.clone()),
                version: Some(version.plan.version),
                ..StandingPlace::default()
            };
            for (title, task) in &version.tasks {
                // One that failed its latest recheck is not done for a person who was away.
                let done_at = task.done_at.clone().filter(|_| !task.no_longer_holds);
                let Some(done_at) = done_at else { continue };
                let at = StandingPlace {
                    task: Some(task.task),
                    ..at.clone()
                };
                let done = Named {
                    stands_over: task.stands_over,
                    ..Named::new(title, at)
                };
                now.done.insert((task.task, done_at), done);
            }
            let id = version.plan.workflow_id.as_str().to_owned();
            now.approved.insert(id, Named::new(&version.title, at));
        }
        for task in stopped.iter().filter(|task| task.project_id == *project) {
            let (TaskStanding::Stopped { .. }, Some(attempt)) = (&task.standing, &task.attempt)
            else {
                continue;
            };
            let at = StandingPlace {
                thread_id: Some(attempt.thread_id.clone()),
                workflow_id: Some(task.workflow_id.clone()),
                version: Some(task.version),
                task: Some(task.task),
                attempt_id: Some(attempt.id.clone()),
                ..StandingPlace::default()
            };
            let ended = (attempt.id.as_str().to_owned(), task.since.clone());
            now.stopped.insert(ended, Named::new(&task.title, at));
        }
        for asked in questions {
            let at = StandingPlace {
                thread_id: Some(asked.thread_id.clone()),
                item_id: Some(asked.id.as_str().to_owned()),
                ..StandingPlace::default()
            };
            let id = asked.id.as_str().to_owned();
            now.questions.insert(id, Named::new(&asked.question, at));
        }
        now
    }

    pub(super) fn with_decisions(mut self, decisions: Vec<DecisionRecord>) -> Self {
        for decision in decisions {
            if decision.state != DecisionState::Accepted {
                continue;
            }
            let at = StandingPlace {
                thread_id: decision.thread_id,
                version: Some(decision.version),
                item_id: Some(decision.id.clone()),
                ..StandingPlace::default()
            };
            let accepted = (decision.id, decision.version);
            self.decisions
                .insert(accepted, Named::new(&decision.title, at));
        }
        self
    }

    /// `events` come newest first. A thing is taken out once told, so it is told once, by the
    /// newest event that says it.
    pub(super) fn changes(mut self, events: &[StoredEvent]) -> Result<RecentChanges, StorageError> {
        let mut items = Vec::new();
        for event in events {
            if let Some((kind, named)) = self.told_by(event)? {
                let when = super::seconds(&event.created_at)?;
                items.push(RecentChange {
                    kind,
                    title: named.title,
                    when,
                    stands_over: named.stands_over,
                    at: named.at,
                });
            }
        }
        let cut = items.len().saturating_sub(ITEMS_MAX);
        items.truncate(ITEMS_MAX);
        let read = i64::try_from(events.len()).unwrap_or(i64::MAX);
        let unseen = usize::from(read >= EVENTS_MAX);
        Ok(RecentChanges {
            items,
            more: u32::try_from(cut.max(unseen)).unwrap_or(u32::MAX),
        })
    }

    fn told_by(
        &mut self,
        event: &StoredEvent,
    ) -> Result<Option<(ChangeKind, Named)>, StorageError> {
        let said: Value = serde_json::from_str(&event.payload_json)?;
        let text = |key: &str| said[key].as_str().unwrap_or_default().to_owned();
        let at = event.created_at.clone();
        Ok(match event.kind.as_str() {
            // A mark's event names no attempt, and an attempt's says nothing of the mark.
            "TaskProgressChanged" if said["attempt_id"].is_null() => {
                let task = said["task"].as_u64().and_then(|n| u32::try_from(n).ok());
                let done = task.and_then(|task| self.done.remove(&(task, at)));
                done.map(|named| (ChangeKind::TaskDone, named))
            }
            "TaskProgressChanged" => {
                let stopped = self.stopped.remove(&(text("attempt_id"), at));
                stopped.map(|named| (ChangeKind::TaskStopped, named))
            }
            "WorkflowFrozen" => {
                let approved = self.approved.remove(&text("workflow_id"));
                approved.map(|named| (ChangeKind::PlanApproved, named))
            }
            "DecisionAccepted" => {
                let version = said["version"].as_i64().unwrap_or_default();
                let accepted = self.decisions.remove(&(text("decision_id"), version));
                accepted.map(|named| (ChangeKind::DecisionAccepted, named))
            }
            "PersonQuestionChanged" if said["state"] == "asked" => {
                let asked = self.questions.remove(&text("question_id"));
                asked.map(|named| (ChangeKind::QuestionAsked, named))
            }
            _ => None,
        })
    }
}
