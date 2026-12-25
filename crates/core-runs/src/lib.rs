//! One job: executor attempts at the tasks of an approved plan — their start,
//! stop, reported commit, release of scope and recovery. The `Runs` service.
//!
//! An attempt is one executor session on one task. It holds its scope, the
//! `writes` it may change, from Start until its task is judged (marked done)
//! or it is stopped, and for an attempt without a commit until its turn has
//! ended and its session is closed; Start refuses a task whose `writes` may meet a held scope.
//! `model` holds the types, `store` the SQL, `scope` the pattern matcher,
//! `ready` the rule for links, `ready_group` the tasks the Planner may start
//! together, `git` the git calls, `init` a folder's first
//! repository, `planner` the Planner's calls on its tasks, `notify` the
//! Planner's notice of an ended attempt, `amend` the Planner's addition,
//! `lessons` the record a task leaves when it stops on the cap, `brief` the
//! context each attempt was given, `question` an executor's question about
//! its own attempt, `conflict` an executor's contract conflict, `start`,
//! `stop`, `report`, `watch` and `recover` the transitions, `saved` the
//! files an attempt left in the project's folder when it ended without a commit, `place`
//! the folder an attempt works in and what is kept in one of its own, `diff` the
//! reading of a commit, `range` the reading of every commit since the start,
//! `test_file` which paths are tests, `no_test` the check that ran none.

mod accept;
mod amend;
mod author;
mod basis;
mod brief;
mod by_policy;
mod changes;
mod checks;
mod conflict;
mod diff;
mod error;
mod executor_choice;
mod git;
mod init;
mod lessons;
mod message;
mod model;
mod no_test;
mod notify;
mod place;
mod planner;
mod proof;
mod question;
mod range;
mod ready;
mod ready_group;
mod recheck;
mod recheck_live;
mod recover;
mod report;
mod saved;
mod scope;
mod shown;
mod split;
mod standing;
mod start;
mod stop;
mod store;
mod test_file;
mod transcript;
mod usage;
mod watch;
mod works;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub use accept::{Accepting, CombinedCheck, CombinedChecks, DespiteChecks};
pub use basis::{Aged, AgedKind, Basis, BesideFile, JudgedTest, TestWriter};
pub use brief::AttemptBrief;
pub use changes::{AttemptChanges, ChangeSource, ChangedPath};
pub use error::RunsError;
pub use model::FileChange;
pub use model::{
    AgentMessage, AgentMessageId, AgentMessageState, AgentReplyNotice, Attempt, AttemptFile,
    AttemptId, AttemptNotice, AttemptOrigin, AttemptState, CheckOutcome, CheckResult,
    ConflictDelivery, ConflictEvidence, ConflictInput, DoneMark, FileDiff, LessonAttempt,
    LessonCommand, LiveAttempt, Need, ProjectExecution, ReadyGroup, ReadyTask, RecheckFailure,
    RecheckNotice, RecoverReport, ReportedCheck, ReportedOutcome, ResultPhase, StartAnswer,
    TaskConflict, TaskLesson, TaskProgress, TaskRun,
};
pub use model::{Lesson, LessonWords};
pub use model::{AttemptChecks, Confirmation, ConfirmationState, ConfirmationWait, WaitKind};
pub use model::{AttemptRange, ChangedTest, CheckedCommit, DoneBy, RangeCommit, StandsOver};
pub use model::{AttemptUsage, PlanUsage, TaskUsage};
pub use model::{AuthorReport, AuthorWait, WaitOutcome};
pub use model::{Chooser, ExecutorChoice, ExecutorInput, ProjectRecheck};
pub use model::{ClashReason, SavedClash, SavedFile, SavedState, SavedWork};
pub use model::{ClosingCheck, ClosingRun};
pub use model::{HeldBy, HeldWhy};
pub use model::{LastRecheck, RecheckBegan, RecheckCounts, RecheckOutput, RecheckRow};
pub use proof::{CheckProof, ItemProof, ProofRun, ProofState, TaskProof};
pub use question::{PlannedScope, ProducerStatus, TaskAnswer, TaskQuestion};
pub use recheck_live::RecheckWatch;
pub use standing::{StandingAttempt, StandingResult, StandingTask, TaskStanding};

use code_record::CodeRecord;
use codebase::Codebase;
use core_db::{CommandContext, Storage};
use core_harness::Harness;
use core_plans::{Plans, PlansError, WorkflowId};
use core_projects::{ProjectId, Projects, ProjectsError};
use core_threads::{ThreadId, Threads};
use core_turns::Turns;
use core_workspaces::Workspaces;
use store::RunsStore;
use store::rechecks::DoneTasks;

/// A committed attempt's commit, its saved contract and its `contract` verdict.
type AttemptRecord = (
    Option<String>,
    Option<core_plans::TaskContract>,
    Option<code_record::Verdict>,
);

/// What every executor is first asked to do. It names only the task number:
/// `task_brief` answers the context saved for the executor's own attempt. It
/// says how the work ends, because the executor makes its own commit.
const FIRST_PROMPT: &str = "Do task {n}. Read it first: call task_brief, which answers the task \
    and the context saved for this attempt. When its contract names symbols, Shadows checks \
    by name that each one exists in its file after your commit: keep the names as written. \
    {commit} If nothing needs to change, commit nothing and end with a last message saying why.";

/// How an executor commits in a folder other executors may share, as its
/// first turn and every addition say it: Git's own `--only` commit of its
/// exact paths, which leaves what others staged in the index and out of the
/// commit. The report's scope check stays the final guard.
const COMMIT: &str = "Other executors may work in the same folder at once. Run only the checks \
    your task says you may run alongside them; a shared build, test or database it does not \
    give you is reported as not run, never as passed. When the work is done, commit only your \
    own files inside the task's writes (never a binary or an installer): first stage each new \
    file by its exact path with `git --literal-pathspecs add -- <path>`, then run \
    `git --literal-pathspecs commit --only -m \"<message>\" -- <path>...` naming every path you \
    changed exactly, both names of a rename and the name of a deleted file; never a pattern, a \
    folder or `.`. Leave what others staged alone. If Git says an index or ref lock already \
    exists, retry the same command after 1, 2 and 4 seconds; never delete the lock or reset the \
    index. If permission to create a lock is denied, or Git otherwise denies a write, request \
    the harness's configured approval for the exact failed Git command and paths if available. \
    Proceed only if the approved command succeeds. If you cannot commit, leave your changes in \
    place and end with a final message: give the failed Git step, the obstruction and the \
    approval outcome if known. Say when the cause is unclear. After a successful commit, leave \
    nothing uncommitted inside the task's writes; then call task_report with the commit's sha, \
    an honest report of what you did, ran and found, and not_verified, a list of what you did \
    not verify, empty when nothing.";

struct Inner {
    /// One lock per executor thread: a question's send, a release and a
    /// return's start never interleave on it.
    messaging: tokio::sync::Mutex<std::collections::HashMap<ThreadId, Arc<tokio::sync::Mutex<()>>>>,
    /// The Planner's turn that asked each question not yet sent, by question id; never
    /// stored: after a restart the question acts for no one's turn.
    askers: Mutex<std::collections::HashMap<String, core_operations::OperationId>>,
    /// Fires after each new `run_author_report` row commits, for an external author's wait.
    author_reports: tokio::sync::Notify,
    /// One lock per project: Shadows runs one check at a time there.
    checking: tokio::sync::Mutex<std::collections::HashMap<ProjectId, Arc<tokio::sync::Mutex<()>>>>,
    /// Where each confirmation in progress stands, by attempt; never stored.
    confirming: Mutex<std::collections::HashMap<AttemptId, checks::Live>>,
    /// Who holds each project's checking lock now; never stored.
    check_holders: Mutex<std::collections::HashMap<ProjectId, checks::Holder>>,
    /// The running recheck batches' live output, by batch id; never stored.
    live_rechecks: recheck_live::LiveRechecks,
    /// Held while an accept decides whether its checks run, so that two presses start one run.
    accepting: tokio::sync::Mutex<()>,
    /// Bounds concurrent transcript scans, even when a caller cancels a read.
    transcript_reads: Arc<tokio::sync::Semaphore>,
    store: RunsStore,
    plans: Plans,
    harness: Arc<Harness>,
    turns: Turns,
    /// Answers whether an executor thread has a turn open, for the quiet wait.
    operations: core_operations::Operations,
    projects: Projects,
    /// Read for the commands an executor ran, in a lessons record.
    threads: Arc<Threads>,
    /// Lists a project's files, so a first commit leaves out secrets and
    /// dependencies.
    code: Codebase,
    /// Compares an attempt's code with its contract: the `contract` check.
    code_record: CodeRecord,
    /// The variables and secrets a check runs with.
    environment: project_environment::Environment,
    /// Hides every saved value in a report or a lesson before it is stored.
    secrets: Arc<core_secrets::Secrets>,
    /// The folder and branch each work has of its own, and the mode it starts in.
    workspaces: Workspaces,
    /// Replaces the first prompt, so a test can script the fake adapter.
    prompt: Mutex<Option<String>>,
}

/// Attempts at tasks. Cheap to clone: the clones share one state.
#[derive(Clone)]
pub struct Runs {
    inner: Arc<Inner>,
}

impl Runs {
    /// Each argument is one service Runs calls, built once in AppCore.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        storage: Arc<Storage>,
        plans: Plans,
        harness: Arc<Harness>,
        turns: Turns,
        operations: core_operations::Operations,
        projects: Projects,
        threads: Arc<Threads>,
        code: Codebase,
        code_record: CodeRecord,
        environment: project_environment::Environment,
        secrets: Arc<core_secrets::Secrets>,
        workspaces: Workspaces,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                messaging: tokio::sync::Mutex::new(std::collections::HashMap::new()),
                askers: Mutex::new(std::collections::HashMap::new()),
                checking: tokio::sync::Mutex::new(std::collections::HashMap::new()),
                confirming: Mutex::new(std::collections::HashMap::new()),
                check_holders: Mutex::new(std::collections::HashMap::new()),
                author_reports: tokio::sync::Notify::new(),
                live_rechecks: recheck_live::LiveRechecks::default(),
                accepting: tokio::sync::Mutex::new(()),
                transcript_reads: Arc::new(tokio::sync::Semaphore::new(2)),
                store: RunsStore::with_storage(storage),
                plans,
                harness,
                turns,
                operations,
                projects,
                threads,
                code,
                code_record,
                environment,
                secrets,
                workspaces,
                prompt: Mutex::new(None),
            }),
        }
    }

    /// The task as its page reads it: whether it was marked done, its latest
    /// attempt, the tasks it needs, Start's answer and its saved executor choice.
    pub async fn task(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<TaskRun, RunsError> {
        let plan = self.plan(workflow, version).await?;
        if !plan.tasks.iter().any(|t| t.content.number == task) {
            return Err(RunsError::NotFound);
        }
        let latest = self
            .attempts(workflow, version, task)
            .await?
            .into_iter()
            .next();
        let mut read = self.inner.store.snapshot().await?;
        let at = RunsStore::progress_in(&mut read, workflow, version)
            .await?
            .remove(&task)
            .unwrap_or_default();
        drop(read);
        let mark = at.mark;
        let author_waiting = self.author_waiting(latest.as_ref()).await?;
        let confirmation = match &latest {
            Some(attempt) if attempt.state == AttemptState::Committed => {
                Some(self.attempt_checks_of(attempt).await?.confirmation)
            }
            _ => None,
        };
        Ok(TaskRun {
            task,
            done: mark.as_ref().is_some_and(|m| m.done),
            done_by: mark.as_ref().filter(|m| m.done).map(|m| m.by),
            stands_over: mark.as_ref().filter(|m| m.done).map(|m| m.stands_over),
            done_reason: mark.as_ref().and_then(|m| m.reason.clone()),
            done_at: mark.and_then(|m| m.done_at),
            no_longer_holds: at.no_longer_holds,
            latest,
            needs: self.needs(&plan, task).await?,
            start: self.start_answer(&plan, task).await?,
            executor: self.inner.store.executor_choice(workflow, task).await?,
            author_waiting,
            confirmation,
            closing: self.closing_run(&plan, task).await?,
        })
    }

    /// One `TaskProgress` per task of the version, in task order: its done
    /// mark and its latest attempt's state. NotFound, as `task` answers, for
    /// a version that is not the plan's.
    pub async fn progress(
        &self,
        workflow: &WorkflowId,
        version: i64,
    ) -> Result<Vec<TaskProgress>, RunsError> {
        let plan = self.plan(workflow, version).await?;
        let mut read = self.inner.store.snapshot().await?;
        let numbers = plan.tasks.iter().map(|t| t.content.number);
        Self::progress_in(&mut read, workflow, version, numbers).await
    }

    /// `progress` of the tasks numbered `tasks`, as `tx` sees their marks and attempts.
    pub async fn progress_in(
        tx: &mut core_db::Tx,
        workflow: &WorkflowId,
        version: i64,
        tasks: impl Iterator<Item = u32>,
    ) -> Result<Vec<TaskProgress>, RunsError> {
        let mut found = RunsStore::progress_in(tx, workflow, version).await?;
        Ok(tasks
            .map(|task| {
                let at = found.remove(&task).unwrap_or_default();
                let done = at.mark.as_ref().filter(|mark| mark.done);
                TaskProgress {
                    task,
                    done: done.is_some(),
                    done_at: done.and_then(|mark| mark.done_at.clone()),
                    done_by: done.map(|mark| mark.by),
                    stands_over: done.map(|mark| mark.stands_over),
                    no_longer_holds: at.no_longer_holds,
                    state: at.state,
                }
            })
            .collect())
    }

    /// The Planner invocation that determines where notices are delivered.
    async fn last_invocation(&self, thread: &ThreadId) -> Option<core_turns::InvocationView> {
        match self.inner.turns.operations(thread).await {
            Ok(operations) => operations
                .into_iter()
                .filter_map(|op| op.invocation.map(|i| (op.created_at, i)))
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, invocation)| invocation),
            Err(error) => {
                tracing::warn!(%thread, %error, "runs.planner_unread");
                None
            }
        }
    }

    /// All running attempts and the 20 most recent ended attempts in this project.
    pub async fn project_executions(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<ProjectExecution>, RunsError> {
        self.inner
            .projects
            .get(project)
            .await
            .map_err(|error| match error {
                ProjectsError::Storage(error) => RunsError::Storage(error),
                other => RunsError::Unavailable(other.to_string()),
            })?;
        let mut rows = self.inner.store.project_executions(project).await?;
        let mut plans = std::collections::HashMap::new();
        for row in &mut rows {
            let plan = match plans.entry(row.workflow_id.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let plan = match self.read_plan(&row.workflow_id).await {
                        Ok(plan) => Some(plan),
                        Err(RunsError::NotFound) => None,
                        Err(error) => return Err(error),
                    };
                    entry.insert(plan)
                }
            };
            if let Some(plan) = plan.as_ref().filter(|plan| plan.project_id == *project) {
                row.plan_title = Some(plan.title.clone());
                row.task_title = plan
                    .tasks
                    .iter()
                    .find(|task| task.content.number == row.task)
                    .map(|task| task.content.title.clone());
            }
        }
        Ok(rows)
    }

    /// A task's attempts, newest first.
    pub async fn attempts(
        &self,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<Vec<Attempt>, RunsError> {
        self.inner.store.attempts(workflow, version, task).await
    }

    /// One attempt as it stands.
    pub async fn attempt(&self, id: &AttemptId) -> Result<Attempt, RunsError> {
        self.inner.store.get(id).await
    }

    /// A person's mark that the task is done (or not), which `needs` links
    /// wait for.
    pub async fn mark_done(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        done: bool,
        reason: Option<String>,
    ) -> Result<TaskRun, RunsError> {
        let maker = (DoneBy::Person, core_db::Actor::user("local"));
        self.mark(command, workflow, version, task, done, reason, maker)
            .await
    }

    /// `mark_done` by whoever `maker` names, whom the mark, its command and its event keep.
    #[allow(clippy::too_many_arguments)]
    async fn mark(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        done: bool,
        reason: Option<String>,
        (by, actor): (DoneBy, core_db::Actor),
    ) -> Result<TaskRun, RunsError> {
        let plan = self.plan(workflow, version).await?;
        if !plan.tasks.iter().any(|t| t.content.number == task) {
            return Err(RunsError::NotFound);
        }
        let reason = reason
            .map(|r| r.trim().to_string())
            .filter(|r| !r.is_empty());
        // A mark without a reason fingerprints with no `reason` key, as marks
        // recorded before reasons existed did, so their replays still answer.
        let mut input = serde_json::json!({
            "workflow": workflow, "version": version, "task": task, "done": done,
        });
        if let Some(reason) = &reason {
            input["reason"] = serde_json::json!(reason);
        }
        let command = CommandContext {
            principal_kind: actor.kind,
            principal_id: actor.id,
            ..CommandContext::user(command, "run.mark_done", input)
        };
        let facts = if done {
            let plans = self.inner.plans.list(&plan.project_id, true).await;
            let plans = plans.map_err(|e| RunsError::Unavailable(e.to_string()))?;
            store::marks::DoneFacts {
                by,
                record: self.done_record(&plan, task).await?,
                tasks: DoneTasks {
                    plans: plans.into_iter().map(|listing| listing.plan_id).collect(),
                    outside: self.not_in_project(&plan.project_id).await?,
                },
            }
        } else {
            // Before the mark: a result nobody stands behind must not enter the person's branch,
            // and one that was taken back too early is sent again by the mark it still has.
            self.take_back_result(&command.command_id, &plan, task)
                .await?;
            store::marks::DoneFacts {
                by,
                record: None,
                tasks: DoneTasks {
                    plans: vec![],
                    outside: vec![],
                },
            }
        };
        let marked = self
            .inner
            .store
            .put_mark(command, plan, task, done, reason, facts)
            .await?;
        // Only the attempt the mark judged, and only while that mark stands:
        // a replay never frees work admitted after it.
        if let Some((attempt, thread)) = marked.judged {
            self.release_after_mark(&attempt, &thread).await;
        }
        if done {
            self.work_accepted(workflow, version, task).await;
            self.part_done(workflow, version, task).await;
        }
        if let Some(batch) = marked.recheck {
            let runs = self.clone();
            tokio::spawn(async move {
                runs.recheck_done(batch).await;
            });
        }
        self.task(workflow, version, task).await
    }

    /// What a done mark records of its task: the latest committed attempt's
    /// contract (the one its check verified), commit and verdict. With no
    /// committed attempt in this version, the attempt the task was carried
    /// from (`carried_attempt`) gives them when its contract is the frozen
    /// one unchanged; otherwise the frozen version's contract, unchecked.
    /// None when the task has no contract.
    async fn done_record(
        &self,
        plan: &core_plans::Plan,
        task: u32,
    ) -> Result<Option<code_record::DoneRecord>, RunsError> {
        let latest = self
            .inner
            .store
            .latest_committed(&plan.id, plan.version, task)
            .await?;
        let frozen = plan
            .tasks
            .iter()
            .find(|t| t.content.number == task)
            .and_then(|t| t.content.contract.clone());
        let (attempt, commit, contract, verdict) = match latest {
            Some(id) => {
                let (commit, contract, verdict) = self.attempt_record(&id).await?;
                (Some(id.as_str().to_string()), commit, contract, verdict)
            }
            None => match self.inner.store.carried_attempt(plan, task).await? {
                Some(id) => {
                    let (commit, contract, verdict) = self.attempt_record(&id).await?;
                    // A verdict holds only for the contract it checked.
                    if contract.is_some() && contract == frozen {
                        (Some(id.as_str().to_string()), commit, contract, verdict)
                    } else {
                        (None, None, frozen, None)
                    }
                }
                None => (None, None, frozen, None),
            },
        };
        Ok(contract.map(|contract| code_record::DoneRecord {
            project: plan.project_id.clone(),
            workflow: plan.id.clone(),
            version: plan.version,
            task,
            attempt,
            commit,
            contract,
            verdict,
        }))
    }

    /// A committed attempt's commit, the contract its saved context gave it
    /// and its `contract` check's verdict.
    async fn attempt_record(&self, id: &AttemptId) -> Result<AttemptRecord, RunsError> {
        let commit = self.attempt(id).await?.commit;
        let contract = self
            .inner
            .store
            .context(id)
            .await?
            .and_then(|(context, _)| context.task.contract);
        let verdict = self
            .inner
            .code_record
            .verdict(id.as_str())
            .await
            .map_err(|e| RunsError::Unavailable(e.to_string()))?;
        Ok((commit, contract, verdict))
    }

    /// The plan version `workflow`.
    async fn read_plan(&self, workflow: &WorkflowId) -> Result<core_plans::Plan, RunsError> {
        self.inner
            .plans
            .get(workflow)
            .await
            .map_err(|error| match error {
                PlansError::Storage(core_db::StorageError::NotFound(_)) => RunsError::NotFound,
                other => RunsError::Unavailable(other.to_string()),
            })
    }

    /// The plan version `workflow`, which must be version `version`.
    async fn plan(
        &self,
        workflow: &WorkflowId,
        version: i64,
    ) -> Result<core_plans::Plan, RunsError> {
        let plan = self.read_plan(workflow).await?;
        if plan.version != version {
            return Err(RunsError::NotFound);
        }
        Ok(plan)
    }

    /// Takes out of the reports and lessons stored already what `report` and the lessons hide
    /// before they store: a row may be older than that rule, or than the value's being saved as
    /// a secret. Safe to repeat; answers how many texts it changed.
    pub async fn hide_kept_secrets(&self) -> Result<u64, RunsError> {
        let hide = self.inner.secrets.redactor().await?;
        self.inner.store.hide_kept(&hide).await
    }

    /// The folder `project` works in.
    pub(crate) async fn folder(&self, project: &ProjectId) -> Result<PathBuf, RunsError> {
        let project = self
            .inner
            .projects
            .get(project)
            .await
            .map_err(|error| RunsError::Unavailable(error.to_string()))?;
        project
            .directory
            .map(PathBuf::from)
            .ok_or(RunsError::NotGit)
    }

    /// Scripts the first prompt of later attempts.
    #[cfg(feature = "test-support")]
    pub fn set_first_prompt_for_tests(&self, prompt: &str) {
        *self
            .inner
            .prompt
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(prompt.to_string());
    }

    /// `left` are changed files in the task's writes that no save holds, there since attempt
    /// `left_by` ended and perhaps the person's; `earlier` is what became of the saved ones.
    /// `told` is what the turn must know of its folder, a paragraph each.
    fn first_prompt(
        &self,
        attempt: &Attempt,
        earlier: &saved::Earlier,
        left: &[String],
        left_by: Option<u32>,
        told: &[String],
    ) -> String {
        self.inner
            .prompt
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .unwrap_or_else(|| {
                let mut prompt = FIRST_PROMPT
                    .replace("{n}", &core_plans::TaskLabel(attempt.task).to_string())
                    .replace("{commit}", Self::how_to_commit(attempt));
                for note in told {
                    prompt = format!("{prompt}\n{note}");
                }
                if let saved::Earlier::Skipped(save) = earlier {
                    prompt = format!("{prompt}\n{}", Self::told_of_skipped(save));
                }
                if let saved::Earlier::Back { number, paths } = earlier {
                    prompt = format!(
                        "{prompt}\nAttempt {number} of this task ended without a commit and left \
                         these files uncommitted inside your writes: {}. Read them first; keep \
                         what is right, fix or remove the rest, then commit only this task's work.",
                        paths.join(", ")
                    );
                }
                match left_by.filter(|_| !left.is_empty()) {
                    Some(number) => format!(
                        "{prompt}\nThese files inside your writes also hold uncommitted changes \
                         since attempt {number} of this task ended: {}. They may be the person's \
                         own work. Read them first and build on them; never undo or remove one, \
                         and name in your report each one you commit.",
                        left.join(", ")
                    ),
                    None => prompt,
                }
            })
    }
}
