//! One job: giving each fact its project, its list and its order.
use std::collections::{BTreeMap, HashMap, HashSet};

use core_db::Storage;
use core_design::WaitingItem;
use core_messages::{Message, Speaker};
use core_operations::{OperationRecord, StopCause};
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_runs::{AttemptState, StandingTask, TaskStanding};
use core_threads::{ThreadBrief, ThreadId, ThreadKind};
use core_workspaces::{Held, WorkOwner};

use super::read::{Facts, ProjectKey, Read, RunFacts, Talks, TurnFacts, WorkFacts};
use super::{
    ProjectStanding, Standing, StandingPart, StandingPlace, StandingStopped, StandingUnsettled,
    StandingWaiting, StandingWorking, StoppedCause, StoppedHow, UnreadPart, UnsettledKind,
    WaitingKind,
};

const MINUTE: i64 = 60;
const QUIET_AFTER: i64 = 5 * MINUTE;
/// A tool may run this long without a word before its agent counts as quiet.
const QUIET_TOOL_AFTER: i64 = 15 * MINUTE;
const STOPPED_SHOWN_FOR: i64 = 14 * 24 * 60 * MINUTE;
/// Characters kept of a message's first line.
const MESSAGE_TITLE: usize = 200;

const PLANNER: &str = "Planner";
const EXECUTOR: &str = "Executor";

pub(super) fn standing(facts: Facts) -> Standing {
    let mut placed = Placed {
        now: time::OffsetDateTime::now_utc().unix_timestamp(),
        rows: HashMap::new(),
        unread: BTreeMap::new(),
    };
    let order: Vec<ProjectId> = facts.projects.iter().map(|p| p.id.clone()).collect();
    for project in facts.projects {
        let row = ProjectStanding {
            project_id: project.id.clone(),
            title: project.name,
            assistant: project.assistant,
            waiting: Vec::new(),
            working: Vec::new(),
            stopped: Vec::new(),
            older_stopped: 0,
            unsettled: Vec::new(),
            unread: Vec::new(),
        };
        placed.rows.insert(project.id, row);
    }
    let permissions = placed.read(StandingPart::Permissions, facts.permissions);
    let questions = placed.read(StandingPart::Questions, facts.questions);
    let turns = placed.read(StandingPart::Turns, facts.turns);
    let runs = placed.read(StandingPart::Runs, facts.runs);
    let works = placed.read(StandingPart::Works, facts.works);
    let proposals = placed.read(StandingPart::Proposals, facts.proposals);
    let drafts = placed.read(StandingPart::Plans, facts.drafts);

    let in_a_turn = turns.as_ref().map(in_a_turn);
    let talks = facts.talks.as_ref().ok();
    if let Err(reason) = &facts.talks {
        // Without the conversations none of these has a project.
        for part in [
            StandingPart::Permissions,
            StandingPart::Questions,
            StandingPart::Turns,
        ] {
            placed.unread_everywhere(part, reason);
        }
    }
    if let Some(talks) = talks {
        let mut held: HashSet<ThreadId> = HashSet::new();
        if let Some((asked, busy)) = permissions {
            held.extend(asked.iter().map(|p| p.thread_id.clone()));
            let done = placed.permissions(talks, asked, &busy, in_a_turn.as_ref());
            placed.placed(StandingPart::Permissions, done);
        }
        if let Some(open) = questions {
            held.extend(open.iter().map(|q| q.thread_id.clone()));
            let done = placed.questions(talks, open);
            placed.placed(StandingPart::Questions, done);
        }
        if let Some(turns) = &turns {
            let done = placed.turns(talks, turns, &held);
            placed.placed(StandingPart::Turns, done);
        }
    }
    let mut told = HashSet::new();
    if let Some(works) = works {
        let done = placed.works(talks, works, &mut told);
        placed.placed(StandingPart::Works, done);
    }
    if let Some(runs) = runs {
        let done = placed.runs(runs, turns.as_ref(), &told);
        placed.placed(StandingPart::Runs, done);
    }
    if let Some(proposals) = proposals {
        for (project, items) in proposals {
            let done = items.and_then(|items| placed.proposals(&project, talks, items));
            placed.placed_in(&project, StandingPart::Proposals, done);
        }
    }
    if let Some(drafts) = drafts {
        for (project, ready) in drafts {
            let done =
                ready.and_then(|ready| placed.drafts(&project, talks, ready, in_a_turn.as_ref()));
            placed.placed_in(&project, StandingPart::Plans, done);
        }
    }
    // The groups are AYLUL's, and so is what of them could not be read.
    if let Some(aylul) = placed.rows.values_mut().find(|row| row.assistant)
        && let Err(reason) = facts.calls.and_then(|calls| aylul.calls(calls))
    {
        aylul.unread_part(StandingPart::Messages, reason);
    }
    placed.finish(order)
}

/// The conversations whose newest turn has not ended.
fn in_a_turn(turns: &TurnFacts) -> HashSet<ThreadId> {
    let open = turns.latest.iter().filter(|turn| turn.is_open());
    open.filter_map(thread_of).collect()
}

fn thread_of(turn: &OperationRecord) -> Option<ThreadId> {
    turn.thread_id.clone().map(ThreadId::from_recorded)
}

/// A stored time in Unix seconds.
fn seconds(stored: &str) -> Read<i64> {
    let nanos = Storage::instant(stored).map_err(|error| error.to_string())?;
    Ok(i64::try_from(nanos / 1_000_000_000).unwrap_or(i64::MAX))
}

/// The first line of a message that says anything, which names it in a list.
fn first_line(body: &str) -> String {
    let line = body.lines().map(str::trim).find(|line| !line.is_empty());
    let line = line.unwrap_or_default();
    match line.char_indices().nth(MESSAGE_TITLE) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_string(),
    }
}

/// What a conversation's agent is called.
fn agent_of(brief: Option<&ThreadBrief>) -> String {
    match brief {
        Some(ThreadBrief {
            profile: Some(slug),
            ..
        }) => slug.clone(),
        Some(ThreadBrief { designer: true, .. }) => "Designer".into(),
        Some(ThreadBrief {
            kind: ThreadKind::Executor,
            ..
        }) => EXECUTOR.into(),
        _ => PLANNER.into(),
    }
}

fn conversation(talks: Option<&Talks>, thread: &ThreadId) -> StandingPlace {
    StandingPlace {
        thread_id: Some(thread.clone()),
        group_id: talks.and_then(|talks| talks.groups.get(thread).cloned()),
        ..StandingPlace::default()
    }
}

/// Who asks for an approval and from where: a conversation, or an external agent's grant.
fn asker(talks: Option<&Talks>, thread: Option<&ThreadId>) -> (Option<String>, StandingPlace) {
    let Some(thread) = thread else {
        return (None, StandingPlace::default());
    };
    let brief = talks.and_then(|talks| talks.threads.get(thread));
    (Some(agent_of(brief)), conversation(talks, thread))
}

/// The sign a turn gave last, and whether it has gone quiet.
struct Sign {
    last: i64,
    doing: Option<String>,
    quiet: bool,
}

struct Placed {
    now: i64,
    rows: HashMap<ProjectId, ProjectStanding>,
    /// By part, so each is named once.
    unread: BTreeMap<StandingPart, UnreadPart>,
}

impl Placed {
    fn unread_everywhere(&mut self, part: StandingPart, reason: &str) {
        self.unread.entry(part).or_insert_with(|| UnreadPart {
            part,
            reason: reason.to_string(),
        });
    }

    fn read<T>(&mut self, part: StandingPart, read: Read<T>) -> Option<T> {
        read.map_err(|reason| self.unread_everywhere(part, &reason))
            .ok()
    }

    /// A part whose facts could not all be placed is not whole.
    fn placed(&mut self, part: StandingPart, done: Read<()>) {
        self.read(part, done);
    }

    fn placed_in(&mut self, project: &ProjectKey, part: StandingPart, done: Read<()>) {
        let Err(reason) = done else { return };
        let project = ProjectId::from_recorded(project.clone());
        if let Some(row) = self.rows.get_mut(&project) {
            row.unread_part(part, reason);
        }
    }

    fn permissions(
        &mut self,
        talks: &Talks,
        asked: Vec<core_harness::WaitingPermission>,
        busy: &[ThreadId],
        in_a_turn: Option<&HashSet<ThreadId>>,
    ) -> Read<()> {
        for thread in busy {
            // A session being opened holds its slot before its turn can ask for anything.
            if in_a_turn.is_some_and(|open| !open.contains(thread)) {
                continue;
            }
            let project = talks.threads.get(thread).map(|brief| &brief.project_id);
            if let Some(row) = project.and_then(|id| self.rows.get_mut(id)) {
                let reason = "a conversation's session was busy".to_string();
                row.unread_part(StandingPart::Permissions, reason);
            }
        }
        for permission in asked {
            let Some(brief) = talks.threads.get(&permission.thread_id) else {
                continue;
            };
            let Some(row) = self.rows.get_mut(&brief.project_id) else {
                continue;
            };
            row.waiting.push(StandingWaiting {
                kind: WaitingKind::Permission,
                title: permission.title,
                agent: Some(agent_of(Some(brief))),
                since: seconds(&permission.asked_at)?,
                blocks_agent: WaitingKind::Permission.blocks_agent(),
                held: None,
                wrote_outside: Vec::new(),
                at: StandingPlace {
                    request_id: Some(permission.request_id),
                    ..conversation(Some(talks), &permission.thread_id)
                },
            });
        }
        Ok(())
    }

    fn questions(&mut self, talks: &Talks, open: Vec<core_turns::OpenQuestion>) -> Read<()> {
        for question in open {
            // A removed conversation has no brief, and nothing in it waits.
            let Some(brief) = talks.threads.get(&question.thread_id) else {
                continue;
            };
            let Some(row) = self.rows.get_mut(&brief.project_id) else {
                continue;
            };
            row.waiting.push(StandingWaiting {
                kind: WaitingKind::Question,
                title: question.question,
                agent: Some(agent_of(Some(brief))),
                since: seconds(&question.asked_at)?,
                blocks_agent: WaitingKind::Question.blocks_agent(),
                held: None,
                wrote_outside: Vec::new(),
                at: StandingPlace {
                    item_id: Some(question.id.as_str().to_string()),
                    ..conversation(Some(talks), &question.thread_id)
                },
            });
        }
        Ok(())
    }

    /// The conversations at work or stopped. An executor's thread is its task's row, and one
    /// in `held` waits for the person already.
    fn turns(&mut self, talks: &Talks, turns: &TurnFacts, held: &HashSet<ThreadId>) -> Read<()> {
        for turn in &turns.latest {
            let Some(thread) = thread_of(turn) else {
                continue;
            };
            let Some(brief) = talks.threads.get(&thread) else {
                continue;
            };
            if brief.kind == ThreadKind::Executor {
                continue;
            }
            let working = turn.is_open() && !held.contains(&thread);
            let cause = turn.stop_cause();
            if !working && cause.is_none() {
                continue;
            }
            let now = self.now;
            let Some(row) = self.rows.get_mut(&brief.project_id) else {
                continue;
            };
            let at = conversation(Some(talks), &thread);
            if working {
                let started_at = seconds(turn.started_at.as_ref().unwrap_or(&turn.created_at))?;
                let sign = Sign::of(now, started_at, &thread, Some(turns))?;
                row.working.push(StandingWorking {
                    at,
                    title: brief.title.clone(),
                    agent: agent_of(Some(brief)),
                    started_at,
                    last_sign_at: sign.last,
                    doing: sign.doing,
                    queued: turns.queued.get(&thread).copied().unwrap_or(0),
                    quiet: sign.quiet,
                });
            } else if let Some(cause) = cause {
                let reason = turn.failure_reason.as_ref();
                row.stopped_at(
                    now,
                    StandingStopped {
                        at,
                        title: brief.title.clone(),
                        agent: agent_of(Some(brief)),
                        how: if turn.status_kind == "Failed" && cause != StopCause::Restart {
                            StoppedHow::Failed
                        } else {
                            StoppedHow::Interrupted
                        },
                        cause: cause.into(),
                        reason: reason.or(turn.interrupt_reason.as_ref()).cloned(),
                        resets_at: turn.limit.as_ref().and_then(|limit| limit.resets_at),
                        wrote_outside: Vec::new(),
                        ended_at: seconds(turn.finished_at.as_ref().unwrap_or(&turn.created_at))?,
                    },
                );
            }
        }
        Ok(())
    }

    /// The works with a folder of their own that wait for the person; `told` takes their tasks.
    fn works(
        &mut self,
        talks: Option<&Talks>,
        works: WorkFacts,
        told: &mut HashSet<(WorkflowId, u32)>,
    ) -> Read<()> {
        for work in works.waiting {
            let Some(row) = self.rows.get_mut(&work.project_id) else {
                continue;
            };
            let mut since = work.updated_at;
            let mut wrote_outside = Vec::new();
            let (title, agent, needed, place) = match work.owner {
                WorkOwner::Task {
                    workflow_id,
                    version,
                    task,
                } => {
                    let key = (WorkflowId::from_recorded(workflow_id), task);
                    let Some(result) = works.results.get(&key) else {
                        return Err(format!("{} has no result to show", work.branch));
                    };
                    let mut place = StandingPlace {
                        workflow_id: Some(key.0.clone()),
                        version: Some(version),
                        task: Some(task),
                        ..StandingPlace::default()
                    };
                    if let Some((attempt, ended)) = &result.attempt {
                        place.thread_id = Some(attempt.thread_id.clone());
                        place.attempt_id = Some(attempt.id.clone());
                        since = ended.clone().unwrap_or(since);
                    }
                    wrote_outside = result.wrote_outside.clone();
                    told.insert(key);
                    let agent = Some(EXECUTOR.to_string());
                    (result.title.clone(), agent, result.needed, place)
                }
                WorkOwner::Thread { thread_id } => {
                    let thread = ThreadId::from_recorded(thread_id);
                    let brief = talks.and_then(|talks| talks.threads.get(&thread));
                    let title = brief.map_or(work.branch, |brief| brief.title.clone());
                    let (agent, place) = asker(talks, Some(&thread));
                    (title, agent, false, place)
                }
            };
            // The person's own result names no agent.
            let agent = match work.made_ready {
                Some(ready) => {
                    since = ready.at;
                    None
                }
                None => agent,
            };
            row.waiting.push(StandingWaiting {
                kind: WaitingKind::Result,
                title,
                agent,
                since: seconds(&since)?,
                blocks_agent: needed,
                held: work.reason,
                wrote_outside,
                at: StandingPlace {
                    work_id: Some(work.id),
                    ..place
                },
            });
        }
        Ok(())
    }

    /// The tasks; one in `told` whose attempt ended is spoken for by its work.
    fn runs(
        &mut self,
        runs: RunFacts,
        turns: Option<&TurnFacts>,
        told: &HashSet<(WorkflowId, u32)>,
    ) -> Read<()> {
        let now = self.now;
        for task in runs.tasks {
            let told = told.contains(&(task.workflow_id.clone(), task.task));
            let Some(row) = self.rows.get_mut(&task.project_id) else {
                continue;
            };
            let since = seconds(&task.since)?;
            let at = StandingPlace {
                thread_id: task.attempt.as_ref().map(|a| a.thread_id.clone()),
                workflow_id: Some(task.workflow_id.clone()),
                version: Some(task.version),
                task: Some(task.task),
                attempt_id: task.attempt.as_ref().map(|a| a.id.clone()),
                ..StandingPlace::default()
            };
            let kind = match &task.standing {
                TaskStanding::Working => {
                    let Some(attempt) = &task.attempt else {
                        continue;
                    };
                    let sign = Sign::of(now, since, &attempt.thread_id, turns)?;
                    let queued = turns.and_then(|turns| turns.queued.get(&attempt.thread_id));
                    row.working.push(StandingWorking {
                        at,
                        title: task.title,
                        agent: EXECUTOR.into(),
                        started_at: since,
                        last_sign_at: sign.last,
                        doing: sign.doing,
                        queued: queued.copied().unwrap_or(0),
                        quiet: sign.quiet,
                    });
                    continue;
                }
                // The person finished what the agent of it had not.
                TaskStanding::Stopped { .. } if told => continue,
                TaskStanding::Stopped { state, reason } => {
                    let turn = task.attempt.as_ref().and_then(|a| a.operation_id.as_ref());
                    let turn = turn.and_then(|id| runs.turns.get(id));
                    let Some(cause) = attempt_cause(*state, reason.as_deref(), turn) else {
                        continue;
                    };
                    row.stopped_at(
                        now,
                        StandingStopped {
                            at,
                            how: if *state == AttemptState::Failed && cause != StoppedCause::Restart
                            {
                                StoppedHow::Failed
                            } else {
                                StoppedHow::Interrupted
                            },
                            cause,
                            reason: reason.clone(),
                            resets_at: turn.and_then(|t| t.limit.as_ref()?.resets_at),
                            wrote_outside: task.wrote_outside,
                            title: task.title,
                            agent: EXECUTOR.into(),
                            ended_at: since,
                        },
                    );
                    continue;
                }
                TaskStanding::Result { .. }
                | TaskStanding::ToJudge
                | TaskStanding::ChecksNotPassed
                    if told =>
                {
                    continue;
                }
                TaskStanding::Result { failed, needed } => {
                    let (failed, needed) = (failed.clone(), *needed);
                    // Where the person reads it, before the work itself waits for them.
                    let work = task.attempt.as_ref().and_then(|a| a.workspace_id.clone());
                    row.waiting.push(StandingWaiting {
                        kind: WaitingKind::Result,
                        title: task.title,
                        agent: Some(EXECUTOR.into()),
                        since,
                        blocks_agent: needed,
                        held: (!failed.is_empty()).then_some(Held::ChecksNotPassed {
                            checks: failed,
                            not_run: vec![],
                            proved_nothing: vec![],
                        }),
                        wrote_outside: task.wrote_outside,
                        at: StandingPlace {
                            work_id: work,
                            ..at
                        },
                    });
                    continue;
                }
                TaskStanding::Conflict => Ok(WaitingKind::Conflict),
                TaskStanding::HandedBack => Ok(WaitingKind::HandedBack),
                TaskStanding::ToJudge => Err(UnsettledKind::ToJudge),
                TaskStanding::ChecksNotPassed => Err(UnsettledKind::ChecksNotPassed),
                TaskStanding::NoLongerHolds => Err(UnsettledKind::NoLongerHolds),
            };
            row.ended(kind, task, since, at);
        }
        Ok(())
    }

    fn proposals(
        &mut self,
        project: &ProjectKey,
        talks: Option<&Talks>,
        items: Vec<WaitingItem>,
    ) -> Read<()> {
        let Some(row) = self
            .rows
            .get_mut(&ProjectId::from_recorded(project.clone()))
        else {
            return Ok(());
        };
        for item in items {
            let (kind, title, version) = match &item {
                WaitingItem::Vision(p) => {
                    let title = p.text.as_ref().or(p.old_text.as_ref());
                    (WaitingKind::Vision, title, None)
                }
                WaitingItem::Map(p) => {
                    let first = p.parts.first().map(|part| &part.content.title);
                    let title = first.or(p.old.as_ref().map(|old| &old.title));
                    (WaitingKind::Map, title, None)
                }
                WaitingItem::Roadmap(p) => {
                    let first = p.outcomes.first().map(|outcome| &outcome.content.title);
                    let title = first.or(p.old.as_ref().map(|old| &old.title));
                    (WaitingKind::Roadmap, title, None)
                }
                WaitingItem::Decision(d) => {
                    (WaitingKind::Decision, Some(&d.title), Some(d.version))
                }
            };
            let (id, thread, since) = match &item {
                WaitingItem::Vision(p) => (&p.id, &p.thread_id, &p.created_at),
                WaitingItem::Map(p) => (&p.id, &p.thread_id, &p.created_at),
                WaitingItem::Roadmap(p) => (&p.id, &p.thread_id, &p.created_at),
                WaitingItem::Decision(d) => (&d.id, &d.thread_id, &d.created_at),
            };
            let (agent, place) = asker(talks, thread.as_ref());
            row.waiting.push(StandingWaiting {
                kind,
                title: title.cloned().unwrap_or_default(),
                agent,
                since: seconds(since)?,
                blocks_agent: kind.blocks_agent(),
                held: None,
                wrote_outside: Vec::new(),
                at: StandingPlace {
                    version,
                    item_id: Some(id.clone()),
                    ..place
                },
            });
        }
        Ok(())
    }

    /// The drafts whose author is not writing. When the turns could not be read, a draft that
    /// may still be written is shown rather than hidden.
    fn drafts(
        &mut self,
        project: &ProjectKey,
        talks: Option<&Talks>,
        ready: Vec<core_plans::LatestDraft>,
        in_a_turn: Option<&HashSet<ThreadId>>,
    ) -> Read<()> {
        let Some(row) = self
            .rows
            .get_mut(&ProjectId::from_recorded(project.clone()))
        else {
            return Ok(());
        };
        for draft in ready {
            let written = in_a_turn.zip(draft.thread_id.as_ref());
            if written.is_some_and(|(open, author)| open.contains(author)) {
                continue;
            }
            let (agent, place) = asker(talks, draft.thread_id.as_ref());
            row.waiting.push(StandingWaiting {
                kind: WaitingKind::Plan,
                title: draft.title,
                agent,
                since: seconds(&draft.updated_at)?,
                blocks_agent: WaitingKind::Plan.blocks_agent(),
                held: None,
                wrote_outside: Vec::new(),
                at: StandingPlace {
                    workflow_id: Some(draft.workflow_id),
                    version: Some(draft.version),
                    ..place
                },
            });
        }
        Ok(())
    }

    fn finish(mut self, order: Vec<ProjectId>) -> Standing {
        let projects = order.iter().filter_map(|id| self.rows.remove(id));
        let projects = projects.map(ProjectStanding::ordered).collect();
        Standing {
            read_at: self.now,
            projects,
            unread: self.unread.into_values().collect(),
        }
    }
}

/// Why an attempt stopped; `None` when the person stopped its turn.
fn attempt_cause(
    state: AttemptState,
    reason: Option<&str>,
    turn: Option<&OperationRecord>,
) -> Option<StoppedCause> {
    if state == AttemptState::Interrupted {
        return Some(StoppedCause::Restart);
    }
    match turn {
        Some(turn) if turn.status_kind == "Completed" => Some(StoppedCause::NoCommit),
        Some(turn) => turn.stop_cause().map(StoppedCause::from),
        None => Some(StopCause::told_by(reason.unwrap_or_default()).into()),
    }
}

impl From<StopCause> for StoppedCause {
    fn from(cause: StopCause) -> Self {
        match cause {
            StopCause::SignIn => Self::SignIn,
            StopCause::Limit => Self::Limit,
            StopCause::Restart => Self::Restart,
            StopCause::Other => Self::Other,
        }
    }
}

impl Sign {
    /// What was last heard of `thread`, at work since `started`: its agent's last report, or
    /// the end of its last turn while Shadows checks what it left. With the turns unread
    /// nothing says it is quiet.
    fn of(now: i64, started: i64, thread: &ThreadId, turns: Option<&TurnFacts>) -> Read<Self> {
        let Some(turns) = turns else {
            return Ok(Self {
                last: started,
                doing: None,
                quiet: false,
            });
        };
        let sign = turns.signs.get(thread);
        let turn = (turns.latest.iter()).find(|t| t.thread_id.as_deref() == Some(thread.as_str()));
        let ended = turn.and_then(|turn| turn.finished_at.as_deref());
        let ended = ended.map(seconds).transpose()?;
        let last = started
            .max(sign.map_or(started, |sign| sign.heard_at))
            .max(ended.unwrap_or(started));
        let tool = sign.and_then(|sign| sign.tool.as_ref());
        let tool_since = tool.map(|tool| seconds(&tool.started_at)).transpose()?;
        Ok(Self {
            last,
            doing: tool.map(|tool| tool.title.clone()),
            quiet: now - last >= QUIET_AFTER
                && tool_since.is_none_or(|since| now - since >= QUIET_TOOL_AFTER),
        })
    }
}

impl ProjectStanding {
    fn unread_part(&mut self, part: StandingPart, reason: String) {
        if !self.unread.iter().any(|unread| unread.part == part) {
            self.unread.push(UnreadPart { part, reason });
        }
    }

    /// What was written to the person in the groups. Its writer goes on without an answer.
    fn calls(&mut self, calls: Vec<Message>) -> Read<()> {
        for call in calls {
            self.waiting.push(StandingWaiting {
                kind: WaitingKind::Message,
                title: first_line(&call.body),
                agent: match call.speaker {
                    Speaker::Agent { name, .. } => Some(name),
                    Speaker::Person | Speaker::Shadows => None,
                },
                since: seconds(&call.created_at)?,
                blocks_agent: WaitingKind::Message.blocks_agent(),
                held: None,
                wrote_outside: Vec::new(),
                at: StandingPlace {
                    group_id: Some(call.group_id),
                    item_id: Some(call.id.as_str().to_string()),
                    ..StandingPlace::default()
                },
            });
        }
        Ok(())
    }

    fn stopped_at(&mut self, now: i64, stopped: StandingStopped) {
        if now - stopped.ended_at > STOPPED_SHOWN_FOR {
            self.older_stopped += 1;
        } else {
            self.stopped.push(stopped);
        }
    }

    /// A task whose work ended: the person's to answer, or not settled yet.
    fn ended(
        &mut self,
        kind: Result<WaitingKind, UnsettledKind>,
        task: StandingTask,
        since: i64,
        at: StandingPlace,
    ) {
        let agent = task.attempt.is_some().then(|| EXECUTOR.to_string());
        match kind {
            Ok(kind) => self.waiting.push(StandingWaiting {
                kind,
                title: task.title,
                agent,
                since,
                blocks_agent: kind.blocks_agent(),
                held: None,
                wrote_outside: task.wrote_outside,
                at,
            }),
            Err(kind) => self.unsettled.push(StandingUnsettled {
                kind,
                title: task.title,
                agent,
                since,
                wrote_outside: task.wrote_outside,
                at,
            }),
        }
    }

    fn ordered(mut self) -> Self {
        self.waiting.sort_by(|a, b| {
            let key = |row: &StandingWaiting| (!row.blocks_agent, row.since);
            key(a).cmp(&key(b)).then_with(|| a.at.id().cmp(&b.at.id()))
        });
        self.working
            .sort_by(|a, b| (a.started_at, a.at.id()).cmp(&(b.started_at, b.at.id())));
        self.stopped
            .sort_by(|a, b| (a.ended_at, a.at.id()).cmp(&(b.ended_at, b.at.id())));
        self.unsettled
            .sort_by(|a, b| (a.since, a.at.id()).cmp(&(b.since, b.at.id())));
        self.unread.sort_by_key(|unread| unread.part);
        self
    }
}

impl WaitingKind {
    /// Whether the row's own agent stands still; a `Result` says of each work whether another
    /// task waits for it.
    fn blocks_agent(self) -> bool {
        matches!(self, Self::Permission | Self::Question | Self::Conflict)
    }
}

impl StandingPlace {
    /// What orders two rows of one second.
    fn id(&self) -> impl Ord + '_ {
        (
            self.item_id.as_deref(),
            self.request_id.as_deref(),
            self.workflow_id.as_ref().map(|id| id.as_str()),
            self.task,
            self.thread_id.as_ref().map(|id| id.as_str()),
        )
    }
}
