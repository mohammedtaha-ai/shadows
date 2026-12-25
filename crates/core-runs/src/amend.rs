//! One job: carrying an attempt on with what its judge still wants: the Planner's addition, or
//! the person's words on a finished work.
//!
//! An addition is a new attempt on the same executor thread: the committed
//! attempt waiting for the Planner's judgment is released into it, and its
//! turn runs through the same `run_turn` Start uses. The plan version never
//! changes. A task takes `ADDITIONS` additions after its Start; the next one
//! stops the task, which goes back to the person.
use crate::place::Place;
use crate::start::Asked;
use crate::store::Continued;
use crate::{Attempt, AttemptState, Runs, RunsError};
use core_db::CommandContext;
use core_grants::Grant;
use core_plans::WorkflowId;
use core_turns::BegunBy;

/// How many additions a task takes after its Start; the next one stops it.
pub(crate) const ADDITIONS: u32 = 3;

/// The turn an addition sends the executor.
const ADDITION: &str = "The Planner reviewed your commit {sha} for task {n} and asks for more:

{addition}

This addition is a new attempt with its own saved context: call task_brief first. Do it inside \
the task's writes, then commit again as before: {commit}";

/// The turn that sends a finished work back with the person's words.
const PERSONS_WORDS: &str = "The person read your finished work on task {n}, commit {sha}, and \
sends it back:

{words}

This is a new attempt with its own saved context: call task_brief first. They may have edited \
files in your folder since; their commits are on your branch and stay. Do what they ask inside \
the task's writes, then commit again as before: {commit}";

impl Runs {
    /// Sends the executor of task `task` the Planner's `addition`: the
    /// committed attempt waiting for judgment carries on as a new attempt in
    /// the same session. The fourth addition after a Start stops the task.
    pub async fn amend(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        addition: String,
    ) -> Result<Attempt, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let addition = addition.trim().to_string();
        if addition.is_empty() {
            return Err(RunsError::EmptyAddition);
        }
        let asked_by = self.asked_by(grant).await?;
        let begun_by = self.inner.turns.begun_by(asked_by.as_ref()).await?;
        let thread = self
            .attempts(workflow, plan.version, task)
            .await?
            .into_iter()
            .next()
            .map(|a| a.thread_id);
        let lock = match &thread {
            Some(thread) => Some(self.message_lock(thread).await),
            None => None,
        };
        let held = match &lock {
            Some(lock) => Some(lock.lock().await),
            None => None,
        };
        if self
            .inner
            .store
            .pending_for_task(workflow, plan.version, task)
            .await?
        {
            return Err(RunsError::AgentAnswering { task });
        }
        let (awaiting, _) = self
            .inner
            .store
            .awaiting(workflow, plan.version, task)
            .await?
            .ok_or(RunsError::NotAwaiting { task })?;
        let spent = self
            .inner
            .store
            .additions_since_start(workflow, plan.version, task)
            .await?;
        if spent >= ADDITIONS {
            drop(held);
            let stopped = self.stop(&awaiting).await?;
            tracing::info!(%workflow, task, "runs.additions_spent");
            self.record_lesson(&plan, &stopped).await;
            return Err(RunsError::AdditionsSpent { task });
        }
        let previous = self.inner.store.get(&awaiting).await?;
        let start_head = self.head_after(&previous).await?;
        let next = self
            .inner
            .store
            .continue_attempt(
                &awaiting,
                Continued {
                    origin: crate::AttemptOrigin::Planner,
                    command_id: format!("amend-{}", crate::AttemptId::generate()),
                    fingerprint: None,
                    addition: addition.clone(),
                    start_head,
                },
            )
            .await?;
        let prompt = ADDITION
            .replace("{commit}", Self::how_to_commit(&previous))
            .replace("{sha}", previous.commit.as_deref().unwrap_or_default())
            .replace("{n}", &core_plans::TaskLabel(task).to_string())
            .replace("{addition}", &addition);
        drop(held);
        self.run_turn(next, prompt, begun_by).await
    }

    /// The fingerprint of the person's `words` on a finished work, however it goes on.
    pub(crate) fn sent_back(workflow: &WorkflowId, version: i64, task: u32, words: &str) -> String {
        let input = serde_json::json!({
            "workflow": workflow, "version": version, "task": task, "words": words,
        });
        CommandContext::fingerprint("run.send_back", &input)
    }

    /// Takes the done mark off `task`, when it has one, for the person's `command`.
    async fn not_done(
        &self,
        command: &str,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
    ) -> Result<(), RunsError> {
        let mark = self.inner.store.mark(workflow, version, task).await?;
        if mark.is_some_and(|mark| mark.done) {
            let person = (crate::DoneBy::Person, core_db::Actor::user("local"));
            let undone = format!("{command}:undone");
            self.mark(undone, workflow, version, task, false, None, person)
                .await?;
        }
        Ok(())
    }

    /// Sends a finished work back to its agent with the person's `words`: a new attempt in the
    /// same session and folder, whose result waits no more until the next one. The person's own
    /// word is no Planner's addition, so the count of those begins anew after it. When its last
    /// attempt ended without a commit, it goes to a new session in the same folder.
    pub async fn send_back(
        &self,
        command: String,
        workflow: &WorkflowId,
        version: i64,
        task: u32,
        words: String,
    ) -> Result<Attempt, RunsError> {
        let words = words.trim().to_string();
        if words.is_empty() {
            return Err(RunsError::EmptyAddition);
        }
        let fingerprint = Self::sent_back(workflow, version, task, &words);
        let store = &self.inner.store;
        if let Some(first) = store
            .replay(&command, &fingerprint, workflow, version, task)
            .await?
        {
            return Ok(first);
        }
        let newest = self.attempts(workflow, version, task).await?;
        let previous = newest.into_iter().next().ok_or(RunsError::NotFound)?;
        let Some(work) = previous.workspace_id.clone() else {
            return Err(RunsError::NotAwaiting { task });
        };
        if previous.state == AttemptState::Running {
            return Err(RunsError::NotAwaiting { task });
        }
        if previous.state != AttemptState::Committed {
            // What refuses is asked before anything changes.
            self.checks(workflow, version, task, false).await?;
            self.not_done(&command, workflow, version, task).await?;
            let asked = Asked {
                without_saved: false,
                words: Some(words),
            };
            return self
                .start_with(command, workflow, version, task, asked, BegunBy::Person)
                .await;
        }
        let lock = self.message_lock(&previous.thread_id).await;
        let held = lock.lock().await;
        if store.pending_for_task(workflow, version, task).await? {
            return Err(RunsError::AgentAnswering { task });
        }
        // What refuses is asked before the result stops waiting.
        store.may_go_on(&previous.id).await?;
        self.folder_of(&previous).await?;
        // The result first: one nobody stands behind must not enter the person's branch, and a
        // task still marked done sends it again.
        let works = &self.inner.workspaces;
        let work = works.send_back(format!("{command}:work"), &work).await?;
        self.not_done(&command, workflow, version, task).await?;
        let next = Continued {
            origin: crate::AttemptOrigin::Start,
            command_id: command,
            fingerprint: Some(fingerprint),
            addition: words.clone(),
            start_head: self.head_after(&previous).await?,
        };
        let next = store.continue_attempt(&previous.id, next).await?;
        let mut prompt = PERSONS_WORDS
            .replace("{commit}", Self::how_to_commit(&previous))
            .replace("{sha}", previous.commit.as_deref().unwrap_or_default())
            .replace("{n}", &core_plans::TaskLabel(task).to_string())
            .replace("{words}", &words);
        if let Some(both) = work.brought_in.as_ref().and_then(Place::both_versions) {
            prompt.push_str("\n\n");
            prompt.push_str(&both);
        }
        drop(held);
        self.run_turn(next, prompt, BegunBy::Person).await
    }
}
