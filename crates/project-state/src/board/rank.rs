//! One job: the rule of the board: which fault is the worse, what held once, what was never
//! proved, and when an outcome is proven.
//!
//! The order is that of `BlockerKind`, and within one kind the order its owner gave. A count
//! never moves a fault: nine proven outcomes leave one failed check where it is. What could not
//! be read is never taken for good, and what is known to be bad is said beside it.
use std::collections::{BTreeMap, BTreeSet, HashSet};

use core_db::Storage;
use core_design::{Outcome, OutcomeId};
use core_plans::WorkflowId;
use core_runs::{Aged, DoneBy, ProofState, TaskProof};
use core_workspaces::Held;

use super::read::Read;
use super::{
    BlockerKind, BoardBlocker, BoardCheck, BoardPart, BoardTask, OutcomeStates, ProjectBoard,
    UnreadBoard, UnreadTask,
};
use crate::{
    ProjectStanding, StandingPlace, StandingWaiting, UnreadPart, UnsettledKind, WaitingKind,
};

/// At most this many tasks in a list; the rest are counted.
const LISTED: usize = 20;

/// What the owners answered of one project.
pub(super) struct Facts {
    pub read_at: i64,
    /// What the standing could not read for any project.
    pub unread: Vec<UnreadPart>,
    pub row: ProjectStanding,
    /// The elements a done task built and the code does not hold, by id and name.
    pub gaps: Vec<(String, String)>,
    /// The Active plans, in the plans' list order.
    pub plans: Vec<Plan>,
    pub roadmap: Read<Vec<Outcome>>,
}

pub(super) struct Plan {
    pub serves: Vec<OutcomeId>,
    /// The live version and its tasks; none for a plan nobody approved yet.
    pub approved: Option<(WorkflowId, i64, Vec<Task>)>,
}

pub(super) struct Task {
    pub number: u32,
    pub title: String,
    pub stands: Stands,
}

pub(super) enum Stands {
    Idle,
    Begun,
    Done {
        by: DoneBy,
        /// Its latest recheck did not pass.
        no_longer_holds: bool,
        proof: Read<TaskProof>,
    },
}

/// What stands behind a done task.
struct Behind {
    state: ProofState,
    /// The first of the acceptance lines that stand so.
    item: Option<String>,
    why: Vec<Aged>,
}

impl Behind {
    /// The least of what its acceptance lines have; a task without one has nothing proved.
    fn of(proof: &TaskProof) -> Self {
        // `max_by_key` keeps the last of equals.
        let worst = proof.items.iter().rev().max_by_key(|item| item.state);
        let state = worst.map_or(ProofState::NotChecked, |item| item.state);
        let aged = (proof.checks.iter()).filter(|check| check.state == ProofState::NeedsRecheck);
        let why: BTreeSet<Aged> = aged.flat_map(|check| check.why.iter().cloned()).collect();
        Self {
            state,
            item: worst.map(|item| item.text.clone()),
            why: match state {
                ProofState::NeedsRecheck => why.into_iter().collect(),
                _ => Vec::new(),
            },
        }
    }

    fn proven(&self) -> bool {
        matches!(self.state, ProofState::Proven | ProofState::ProvenEarlier)
    }
}

impl ProjectBoard {
    pub(super) fn of(facts: Facts) -> Self {
        let mut unread = BTreeMap::new();
        let row = facts.row;
        for UnreadPart { part, reason } in facts.unread.iter().chain(&row.unread) {
            let part = BoardPart::from(*part);
            unread.entry(part).or_insert_with(|| reason.clone());
        }
        // The rows of the standing come first: they name the attempt a task is read at.
        let mut blockers = Self::standing(&row);
        blockers.extend(facts.gaps.into_iter().map(|(id, title)| BoardBlocker {
            kind: BlockerKind::Gap,
            title,
            at: StandingPlace {
                item_id: Some(id),
                ..StandingPlace::default()
            },
        }));
        let (mut held_once, mut never) = (Vec::new(), Vec::new());
        let (mut unread_tasks, mut tasks_unread) = (Vec::new(), 0);
        for (workflow, version, tasks) in facts.plans.iter().filter_map(|p| p.approved.as_ref()) {
            for task in tasks {
                let Stands::Done {
                    by,
                    no_longer_holds,
                    proof,
                } = &task.stands
                else {
                    continue;
                };
                let at = StandingPlace {
                    workflow_id: Some(workflow.clone()),
                    version: Some(*version),
                    task: Some(task.number),
                    ..StandingPlace::default()
                };
                if let Err(reason) = proof {
                    tasks_unread += 1;
                    if unread_tasks.len() < LISTED {
                        unread_tasks.push(UnreadTask {
                            title: task.title.clone(),
                            at: at.clone(),
                        });
                    }
                    let named = unread.entry(BoardPart::Proofs);
                    named.or_insert_with(|| reason.clone());
                }
                let behind = proof.as_ref().ok().map(Behind::of);
                let Some((kind, state)) = Self::fault(*by, *no_longer_holds, behind.as_ref())
                else {
                    continue;
                };
                if let Some(kind) = kind {
                    blockers.push(BoardBlocker {
                        kind,
                        title: task.title.clone(),
                        at: at.clone(),
                    });
                }
                let (item, why) = behind.map_or((None, Vec::new()), |b| (b.item, b.why));
                let list = match *no_longer_holds || state == ProofState::NeedsRecheck {
                    true => &mut held_once,
                    false => &mut never,
                };
                let check = proof
                    .as_ref()
                    .ok()
                    .and_then(|proof| Self::judged(proof, state));
                list.push(BoardTask {
                    title: task.title.clone(),
                    state,
                    check,
                    item,
                    why_more: count(why.len().saturating_sub(1)),
                    why: why.into_iter().next(),
                    done_by: *by,
                    at,
                });
            }
        }
        // Stable: within a kind each owner's own order stays.
        blockers.sort_by_key(|blocker| blocker.kind);
        let mut told = HashSet::new();
        // A task is in the way once, by the worst that is said of it.
        blockers.retain(|blocker| match (&blocker.at.workflow_id, blocker.at.task) {
            (Some(workflow), Some(task)) => told.insert((workflow.clone(), task)),
            _ => true,
        });
        let others = count(blockers.len().saturating_sub(1));
        let linked_outcomes = if unread.is_empty() && tasks_unread == 0 {
            facts
                .roadmap
                .iter()
                .flatten()
                .filter_map(|o| linked(o, &facts.plans))
                .take(20)
                .collect()
        } else {
            Vec::new()
        };
        let outcomes = match facts.roadmap {
            Ok(roadmap) => Some(OutcomeStates::of(&roadmap, &facts.plans)),
            Err(reason) => {
                unread.insert(BoardPart::Outcomes, reason);
                None
            }
        };
        let (no_longer_holds, no_longer_holds_more) = Self::listed(held_once);
        let (never_proved, never_proved_more) = Self::listed(never);
        Self {
            read_at: facts.read_at,
            unread: (unread.into_iter())
                .map(|(part, reason)| UnreadBoard { part, reason })
                .collect(),
            tasks_unread,
            unread_tasks,
            worst: blockers.into_iter().next(),
            others,
            no_longer_holds,
            no_longer_holds_more,
            never_proved,
            never_proved_more,
            outcomes,
            linked_outcomes,
        }
    }

    /// The run that left a task in `state`, the newest when several did.
    fn judged(proof: &TaskProof, state: ProofState) -> Option<BoardCheck> {
        let so = proof.checks.iter().filter(|check| check.state == state);
        so.filter_map(|check| {
            Some(BoardCheck {
                id: check.id.clone(),
                ran: check.ran?,
                at: check.at.clone()?,
                commit: check.commit.clone(),
            })
        })
        .max_by_key(|check| Storage::instant(&check.at).ok())
    }

    /// What is wrong with a done task, and whether that stands in the way; none when it is
    /// proved, or when nobody could read whether it is.
    fn fault(
        by: DoneBy,
        no_longer_holds: bool,
        behind: Option<&Behind>,
    ) -> Option<(Option<BlockerKind>, ProofState)> {
        if no_longer_holds {
            return Some((Some(BlockerKind::NoLongerHolds), ProofState::Failed));
        }
        let state = behind?.state;
        let kind = match state {
            ProofState::Proven | ProofState::ProvenEarlier => return None,
            ProofState::Failed => Some(BlockerKind::DoneNotPassed),
            ProofState::NeedsRecheck => Some(BlockerKind::NeedsRecheck),
            // The person's own word is a decision, and it is listed as one.
            ProofState::NotChecked | ProofState::CouldNotRun | ProofState::ProvedNothing => {
                (by != DoneBy::Person).then_some(BlockerKind::NotProved)
            }
        };
        Some((kind, state))
    }

    /// What the standing says is in the way: every row but a result its Planner still judges.
    fn standing(row: &ProjectStanding) -> Vec<BoardBlocker> {
        let blocker = |kind, title: &String, at: &StandingPlace| BoardBlocker {
            kind,
            title: title.clone(),
            at: at.clone(),
        };
        let unsettled = row.unsettled.iter().filter_map(|row| {
            let kind = match row.kind {
                UnsettledKind::NoLongerHolds => BlockerKind::NoLongerHolds,
                UnsettledKind::ChecksNotPassed => BlockerKind::ResultNotPassed,
                UnsettledKind::ToJudge => return None,
            };
            Some(blocker(kind, &row.title, &row.at))
        });
        let waiting =
            (row.waiting.iter()).map(|row| blocker(Self::waits(row), &row.title, &row.at));
        let stopped =
            (row.stopped.iter()).map(|row| blocker(BlockerKind::Stopped, &row.title, &row.at));
        unsettled.chain(waiting).chain(stopped).collect()
    }

    fn waits(row: &StandingWaiting) -> BlockerKind {
        match row.kind {
            WaitingKind::Permission => BlockerKind::Permission,
            WaitingKind::Question => BlockerKind::Question,
            WaitingKind::Message => BlockerKind::Message,
            WaitingKind::Vision => BlockerKind::Vision,
            WaitingKind::Map => BlockerKind::Map,
            WaitingKind::Roadmap => BlockerKind::Roadmap,
            WaitingKind::Decision => BlockerKind::Decision,
            WaitingKind::Plan => BlockerKind::Plan,
            WaitingKind::Conflict => BlockerKind::Conflict,
            WaitingKind::HandedBack => BlockerKind::HandedBack,
            WaitingKind::Result => match &row.held {
                Some(Held::ChecksNotPassed {
                    checks,
                    not_run,
                    proved_nothing,
                }) => match (checks.iter())
                    .all(|check| not_run.contains(check) || proved_nothing.contains(check))
                {
                    true => BlockerKind::NotProved,
                    false => BlockerKind::ResultNotPassed,
                },
                Some(Held::NoChecks) => BlockerKind::NotProved,
                _ => BlockerKind::Result,
            },
        }
    }

    /// The first `LISTED`, the worst first, and how many were left out.
    fn listed(mut tasks: Vec<BoardTask>) -> (Vec<BoardTask>, u32) {
        tasks.sort_by_key(|task| std::cmp::Reverse(task.state));
        let more = count(tasks.len().saturating_sub(LISTED));
        tasks.truncate(LISTED);
        (tasks, more)
    }
}

/// A plan serving several outcomes cannot tell us which line belongs to which one.
/// Only current proof for every task qualifies. Never guess from similar wording.
fn linked(outcome: &Outcome, plans: &[Plan]) -> Option<super::LinkedOutcome> {
    let lines = &outcome.content.acceptance;
    if lines.is_empty() || lines.iter().any(|line| line.trim().is_empty()) {
        return None;
    }
    let mut proven = HashSet::new();
    for plan in plans.iter().filter(|p| p.serves.contains(&outcome.id)) {
        let (_, _, tasks) = plan.approved.as_ref()?;
        if plan.serves.len() != 1 || tasks.is_empty() {
            return None;
        }
        for task in tasks {
            let Stands::Done {
                no_longer_holds: false,
                proof: Ok(proof),
                ..
            } = &task.stands
            else {
                return None;
            };
            if proof.items.is_empty() {
                return None;
            }
            for item in &proof.items {
                if item.state != ProofState::Proven
                    || !proof
                        .checks
                        .iter()
                        .any(|c| c.state == ProofState::Proven && item.checks.contains(&c.id))
                {
                    return None;
                }
                proven.insert(item.text.as_str());
            }
        }
    }
    lines
        .iter()
        .all(|line| proven.remove(line.as_str()))
        .then(|| super::LinkedOutcome {
            outcome_id: outcome.id.as_str().to_owned(),
            title: outcome.content.title.clone(),
            lines: count(lines.len()),
        })
}

impl OutcomeStates {
    fn of(roadmap: &[Outcome], plans: &[Plan]) -> Self {
        let holders: HashSet<&OutcomeId> = roadmap.iter().flat_map(|o| &o.parent).collect();
        let mut states = Self::default();
        for outcome in roadmap {
            let serving: Vec<&Plan> = (plans.iter())
                .filter(|plan| plan.serves.contains(&outcome.id))
                .collect();
            if serving.is_empty() && holders.contains(&outcome.id) {
                continue;
            }
            *states.stands(&serving) += 1;
        }
        states
    }

    /// The count an outcome belongs to by the plans that serve it.
    fn stands(&mut self, plans: &[&Plan]) -> &mut u32 {
        let (mut begun, mut open, mut unproved, mut unread) = (false, false, false, false);
        for plan in plans {
            let Some((_, _, tasks)) = &plan.approved else {
                open = true;
                continue;
            };
            for task in tasks {
                match &task.stands {
                    Stands::Idle => open = true,
                    Stands::Begun => (begun, open) = (true, true),
                    Stands::Done {
                        no_longer_holds,
                        proof,
                        ..
                    } => {
                        begun = true;
                        match proof {
                            _ if *no_longer_holds => unproved = true,
                            Ok(proof) => unproved |= !Behind::of(proof).proven(),
                            Err(_) => unread = true,
                        }
                    }
                }
            }
        }
        match () {
            () if !begun => &mut self.not_begun,
            () if open => &mut self.at_work,
            () if unproved => &mut self.done_not_proved,
            () if unread => &mut self.unread,
            () => &mut self.proven,
        }
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use core_design::OutcomeContent;
    use core_projects::ProjectId;
    use core_runs::{AgedKind, CheckProof, ItemProof, ProofRun};

    use super::*;
    use crate::{StandingPart, StandingUnsettled};

    fn task(number: u32, stands: Stands) -> Task {
        Task {
            number,
            title: format!("Task {number}"),
            stands,
        }
    }

    /// Marked done by the Planner, with one acceptance line and one check in `state`.
    fn done(state: ProofState) -> Stands {
        let why = Aged {
            kind: AgedKind::Dependency,
            path: Some("package.json".into()),
        };
        Stands::Done {
            by: DoneBy::Planner,
            no_longer_holds: false,
            proof: Ok(TaskProof {
                items: vec![ItemProof {
                    item: 1,
                    text: "A retry makes one order".into(),
                    state,
                    checks: vec!["c1".into()],
                }],
                checks: vec![CheckProof {
                    id: "c1".into(),
                    state,
                    ran: None,
                    witness: None,
                    outcome: None,
                    commit: None,
                    at: None,
                    why: vec![why],
                    others_changed: 0,
                }],
            }),
        }
    }

    fn by_person(stands: Stands) -> Stands {
        let Stands::Done { proof, .. } = stands else {
            unreachable!()
        };
        Stands::Done {
            by: DoneBy::Person,
            no_longer_holds: false,
            proof,
        }
    }

    /// The plan `name`, approved, that serves the outcome of its own name.
    fn plan(name: &str, tasks: Vec<Task>) -> Plan {
        Plan {
            serves: vec![OutcomeId::from_recorded(name.into())],
            approved: Some((WorkflowId::from_recorded(name.into()), 1, tasks)),
        }
    }

    fn outcome(id: &str, parent: Option<&str>) -> Outcome {
        Outcome {
            id: OutcomeId::from_recorded(id.into()),
            revision: 1,
            parent: parent.map(|id| OutcomeId::from_recorded(id.into())),
            ordinal: 1,
            content: OutcomeContent {
                title: id.into(),
                intended_result: String::new(),
                acceptance: Vec::new(),
            },
        }
    }

    /// A project where nothing waits, with an outcome for every plan.
    fn facts(plans: Vec<Plan>) -> Facts {
        let served = plans.iter().flat_map(|plan| &plan.serves);
        Facts {
            read_at: 0,
            unread: Vec::new(),
            row: ProjectStanding {
                project_id: ProjectId::from_recorded("shop".into()),
                title: "Shop".into(),
                assistant: false,
                waiting: Vec::new(),
                working: Vec::new(),
                stopped: Vec::new(),
                older_stopped: 0,
                unsettled: Vec::new(),
                unread: Vec::new(),
            },
            gaps: Vec::new(),
            roadmap: Ok(served.map(|id| outcome(id.as_str(), None)).collect()),
            plans,
        }
    }

    fn waits(kind: WaitingKind, held: Option<Held>) -> StandingWaiting {
        StandingWaiting {
            kind,
            title: format!("{kind:?}"),
            agent: None,
            since: 0,
            blocks_agent: true,
            held,
            wrote_outside: Vec::new(),
            at: StandingPlace::default(),
        }
    }

    fn not_passed(checks: &[&str], proved_nothing: &[&str]) -> Option<Held> {
        let named = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        Some(Held::ChecksNotPassed {
            checks: named(checks),
            not_run: Vec::new(),
            proved_nothing: named(proved_nothing),
        })
    }

    /// Each thing in the way, taken away one after the other from the worst down.
    fn in_order(mut facts: impl FnMut(usize) -> Facts) -> Vec<BlockerKind> {
        let board = |facts| ProjectBoard::of(facts).worst.map(|worst| worst.kind);
        (0..).map_while(|left| board(facts(left))).collect()
    }

    #[test]
    fn only_current_checks_for_every_exact_outcome_line_qualify() {
        let scored = |state, lines: &[&str]| {
            let mut input = facts(vec![plan("orders", vec![task(1, done(state))])]);
            input.roadmap.as_mut().unwrap()[0].content.acceptance =
                lines.iter().map(|s| s.to_string()).collect();
            ProjectBoard::of(input).linked_outcomes
        };
        let line = "A retry makes one order";
        assert_eq!(scored(ProofState::Proven, &[line])[0].lines, 1);
        assert!(scored(ProofState::Proven, &[]).is_empty());
        assert!(scored(ProofState::Proven, &[line, "refund"]).is_empty());
        assert!(scored(ProofState::Proven, &[line, line]).is_empty());
        assert!(scored(ProofState::ProvenEarlier, &[line]).is_empty());
        assert!(scored(ProofState::Failed, &[line]).is_empty());
    }

    #[test]
    fn nine_proven_outcomes_leave_one_failed_check_on_top() {
        let mut plans: Vec<Plan> = (1..10)
            .map(|n| {
                plan(
                    &format!("good {n}"),
                    vec![task(1, done(ProofState::Proven))],
                )
            })
            .collect();
        let bad = vec![
            task(1, done(ProofState::Proven)),
            task(2, done(ProofState::Failed)),
        ];
        plans.push(plan("bad", bad));
        let mut facts = facts(plans);
        facts.row.waiting = vec![waits(WaitingKind::Question, None)];
        let board = ProjectBoard::of(facts);
        let worst = board.worst.unwrap();
        assert_eq!(worst.kind, BlockerKind::DoneNotPassed);
        assert_eq!((worst.title.as_str(), worst.at.task), ("Task 2", Some(2)));
        assert_eq!(board.others, 1);
        let counted = OutcomeStates {
            proven: 9,
            done_not_proved: 1,
            ..OutcomeStates::default()
        };
        assert_eq!(board.outcomes, Some(counted));
        assert_eq!(
            board.never_proved[0].item.as_deref(),
            Some("A retry makes one order")
        );
    }

    #[test]
    fn what_is_wrong_comes_before_what_nothing_proves_and_that_before_what_waits() {
        use WaitingKind::*;
        let all = || {
            vec![
                waits(Plan, None),
                waits(Question, None),
                waits(Result, None),
                waits(Result, not_passed(&["c1", "c2"], &["c2"])),
                waits(Result, not_passed(&["c1"], &["c1"])),
                waits(Conflict, None),
            ]
        };
        // The place of each in `all`, from the worst.
        let worst_first = [3, 4, 5, 1, 2, 0];
        let order = in_order(|left| {
            let tasks = vec![task(1, done(ProofState::NeedsRecheck))];
            let mut facts = facts(match left > worst_first.len() {
                true => Vec::new(),
                false => vec![plan("one", tasks)],
            });
            let gone = &worst_first[..left.min(worst_first.len())];
            facts.row.waiting = (all().into_iter().enumerate())
                .filter(|(place, _)| !gone.contains(place))
                .map(|(_, row)| row)
                .collect();
            facts
        });
        assert_eq!(
            order,
            [
                BlockerKind::ResultNotPassed,
                BlockerKind::NotProved,
                BlockerKind::Conflict,
                BlockerKind::Question,
                BlockerKind::Result,
                BlockerKind::Plan,
                BlockerKind::NeedsRecheck,
            ]
        );
    }

    #[test]
    fn what_was_not_read_is_named_and_never_taken_for_good() {
        let late = Stands::Done {
            by: DoneBy::Planner,
            no_longer_holds: false,
            proof: Err("it took longer than 2 seconds".into()),
        };
        let mut facts = facts(vec![
            plan("unknown", vec![task(1, late)]),
            plan("known", vec![task(1, done(ProofState::Proven))]),
        ]);
        facts.unread = vec![UnreadPart {
            part: StandingPart::Works,
            reason: "gone".into(),
        }];
        facts.row.unread = vec![UnreadPart {
            part: StandingPart::Plans,
            reason: "locked".into(),
        }];
        let board = ProjectBoard::of(facts);
        let parts: Vec<BoardPart> = board.unread.iter().map(|unread| unread.part).collect();
        assert_eq!(
            parts,
            [BoardPart::Proofs, BoardPart::Works, BoardPart::Plans]
        );
        assert_eq!((board.worst, board.tasks_unread), (None, 1));
        let named = &board.unread_tasks[0];
        assert_eq!((named.title.as_str(), named.at.task), ("Task 1", Some(1)));
        assert_eq!(board.unread_tasks.len(), 1);
        let counted = OutcomeStates {
            proven: 1,
            unread: 1,
            ..OutcomeStates::default()
        };
        assert_eq!(board.outcomes, Some(counted));
    }

    #[test]
    fn a_judgment_names_the_run_it_rests_on_and_when_that_ended() {
        let mut failed = done(ProofState::Failed);
        let Stands::Done {
            proof: Ok(proof), ..
        } = &mut failed
        else {
            unreachable!()
        };
        let ran = |id: &str, state, run, at: &str| CheckProof {
            id: id.into(),
            state,
            ran: Some(run),
            at: Some(at.into()),
            commit: Some("abc".into()),
            ..proof.checks[0].clone()
        };
        proof.checks = vec![
            ran(
                "old",
                ProofState::Failed,
                ProofRun::Attempt,
                "2026-12-01T10:00:00Z",
            ),
            ran(
                "new",
                ProofState::Failed,
                ProofRun::Recheck,
                "2026-12-03T10:00:00Z",
            ),
            ran(
                "good",
                ProofState::Proven,
                ProofRun::Recheck,
                "2026-12-04T10:00:00Z",
            ),
        ];
        let never_ran = task(2, done(ProofState::NotChecked));
        let board = ProjectBoard::of(facts(vec![plan("one", vec![task(1, failed), never_ran])]));
        let judged = |row: usize| board.never_proved[row].check.as_ref();
        let said = judged(0).map(|check| (check.id.as_str(), check.ran, check.at.as_str()));
        assert_eq!(
            said,
            Some(("new", ProofRun::Recheck, "2026-12-03T10:00:00Z"))
        );
        assert_eq!(judged(1), None);
    }

    #[test]
    fn a_roadmap_that_was_not_read_has_no_counts() {
        let mut facts = facts(Vec::new());
        facts.roadmap = Err("locked".into());
        let board = ProjectBoard::of(facts);
        assert_eq!(board.outcomes, None);
        assert_eq!(board.unread[0].part, BoardPart::Outcomes);
    }

    #[test]
    fn what_held_once_is_told_apart_from_what_was_never_proved() {
        let broken = Stands::Done {
            by: DoneBy::Person,
            no_longer_holds: true,
            proof: Err("late".into()),
        };
        let board = ProjectBoard::of(facts(vec![plan(
            "one",
            vec![
                task(1, done(ProofState::NeedsRecheck)),
                task(2, done(ProofState::ProvedNothing)),
                task(3, broken),
                task(4, done(ProofState::Failed)),
                task(5, done(ProofState::ProvenEarlier)),
            ],
        )]));
        let of = |tasks: &[BoardTask]| -> Vec<(Option<u32>, ProofState)> {
            tasks.iter().map(|t| (t.at.task, t.state)).collect()
        };
        assert_eq!(
            of(&board.no_longer_holds),
            [
                (Some(3), ProofState::Failed),
                (Some(1), ProofState::NeedsRecheck)
            ]
        );
        let why = board.no_longer_holds[1].why.as_ref().unwrap();
        assert_eq!(why.path.as_deref(), Some("package.json"));
        assert_eq!(
            of(&board.never_proved),
            [
                (Some(4), ProofState::Failed),
                (Some(2), ProofState::ProvedNothing)
            ]
        );
        assert_eq!(board.never_proved[1].why, None);
        assert_eq!(board.worst.unwrap().kind, BlockerKind::NoLongerHolds);
    }

    #[test]
    fn the_persons_own_mark_is_listed_and_is_in_the_way_only_over_a_failed_check() {
        let marked = |state| {
            let tasks = vec![task(1, by_person(done(state)))];
            ProjectBoard::of(facts(vec![plan("one", tasks)]))
        };
        let board = marked(ProofState::NotChecked);
        assert_eq!(board.worst, None);
        assert_eq!(board.never_proved[0].done_by, DoneBy::Person);
        assert_eq!(board.outcomes.unwrap().done_not_proved, 1);
        let board = marked(ProofState::Failed);
        assert_eq!(board.worst.unwrap().kind, BlockerKind::DoneNotPassed);
    }

    #[test]
    fn a_task_is_in_the_way_once_by_the_worst_that_is_said_of_it() {
        let at = StandingPlace {
            workflow_id: Some(WorkflowId::from_recorded("one".into())),
            version: Some(1),
            task: Some(1),
            ..StandingPlace::default()
        };
        let mut facts = facts(vec![plan("one", vec![task(1, done(ProofState::Failed))])]);
        facts.row.unsettled = vec![StandingUnsettled {
            kind: UnsettledKind::NoLongerHolds,
            title: "Task 1".into(),
            agent: None,
            since: 0,
            wrote_outside: Vec::new(),
            at,
        }];
        let board = ProjectBoard::of(facts);
        assert_eq!(board.worst.unwrap().kind, BlockerKind::NoLongerHolds);
        assert_eq!(board.others, 0);
    }

    #[test]
    fn an_outcome_stands_where_all_the_plans_that_serve_it_leave_it() {
        let two = |name: &str, first, second| plan(name, vec![task(1, first), task(2, second)]);
        let mut facts = facts(vec![
            two("begun", done(ProofState::Proven), Stands::Idle),
            two("running", Stands::Begun, Stands::Idle),
            two("waiting", Stands::Idle, Stands::Idle),
            two("known bad", done(ProofState::ProvedNothing), late()),
            two(
                "whole",
                done(ProofState::Proven),
                done(ProofState::ProvenEarlier),
            ),
        ]);
        // More was planned for it, and nobody approved that yet.
        let draft = |id: &str| Plan {
            serves: vec![OutcomeId::from_recorded(id.into())],
            approved: None,
        };
        facts.plans.push(draft("whole"));
        facts.plans.push(draft("only drafted"));
        let roadmap = facts.roadmap.as_mut().unwrap();
        roadmap.push(outcome("only drafted", None));
        // One that only holds others is counted through them.
        roadmap.push(outcome("holder", None));
        roadmap.push(outcome("held", Some("holder")));
        let counted = OutcomeStates {
            proven: 0,
            done_not_proved: 1,
            at_work: 3,
            not_begun: 3,
            unread: 0,
        };
        assert_eq!(ProjectBoard::of(facts).outcomes, Some(counted));

        fn late() -> Stands {
            Stands::Done {
                by: DoneBy::Planner,
                no_longer_holds: false,
                proof: Err("late".into()),
            }
        }
    }
}
