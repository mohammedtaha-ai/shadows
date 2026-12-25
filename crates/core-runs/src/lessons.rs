//! One job: the lesson a task leaves when it stops on the cap.
//!
//! When a task's fourth addition is refused, Runs keeps a record of it: the
//! chain of attempts from its Start with each addition, the shell calls its
//! executor ran, the files its commits changed and, once the Planner writes
//! them, what stopped the work and what the plan should have said. The
//! project's records are read as its lessons, which the next draft is told of
//! and the person may correct or remove. An agent's text goes through the
//! redactor before it is stored, and every text before an agent is told it.
use std::collections::{BTreeSet, HashMap};

use crate::git::Git;
use crate::model::{Lesson, LessonAttempt, LessonCommand, TaskLesson};
use crate::store::lessons::KeptLesson;
use crate::{Attempt, AttemptOrigin, Runs, RunsError};
use core_db::{Actor, CommandContext, Storage};
use core_grants::Grant;
use core_plans::{Plan, TaskId, WorkflowId};
use core_projects::ProjectId;
use core_secrets::{Redactor, Secrets};
use core_threads::ThreadEntryKind;
use shadows_agent::events::{CallKind, ToolCallCard};

/// How many files a record keeps.
const FILES: usize = 20;
/// The longest words a person may put over a lesson, in characters.
const WORDS: usize = 2_000;

impl Runs {
    /// Records the lesson of `stopped`, the attempt the cap stopped. A
    /// failure is logged and never changes the cap's answer.
    pub(crate) async fn record_lesson(&self, plan: &Plan, stopped: &Attempt) {
        match self.keep_lesson(plan, stopped).await {
            Ok(true) => tracing::info!(task = stopped.task, "runs.lesson_recorded"),
            Ok(false) => tracing::info!(task = stopped.task, "runs.lesson_removed_before"),
            Err(error) => tracing::warn!(%error, "runs.lesson_failed"),
        }
    }

    async fn keep_lesson(&self, plan: &Plan, stopped: &Attempt) -> Result<bool, RunsError> {
        let lesson = self.lesson_of(plan, stopped).await?;
        let (store, project) = (&self.inner.store, &stopped.project_id);
        let lesson = lesson.without_secrets(&self.redactor(project).await?);
        let by = Actor::system();
        store.put_lesson(&stopped.id, project, &lesson, by).await
    }

    /// The record: the chain from the newest attempt down to the one a Start
    /// began, oldest first, and the thread's shell calls in order.
    async fn lesson_of(&self, plan: &Plan, stopped: &Attempt) -> Result<TaskLesson, RunsError> {
        let all = self
            .attempts(&stopped.workflow_id, stopped.version, stopped.task)
            .await?;
        let mut attempts = Vec::new();
        for attempt in all {
            let began = attempt.origin == AttemptOrigin::Start;
            attempts.push(LessonAttempt {
                number: attempt.number,
                addition: attempt.addition,
                commit: attempt.commit,
                report: attempt.report,
            });
            if began {
                break;
            }
        }
        attempts.reverse();
        let entries = self
            .inner
            .threads
            .entries(&stopped.thread_id)
            .await
            .map_err(|error| RunsError::Unavailable(error.to_string()))?;
        let commands = entries
            .into_iter()
            .filter(|entry| entry.kind == ThreadEntryKind::ToolCall)
            .filter_map(|entry| {
                let card: ToolCallCard = serde_json::from_value(entry.card?).ok()?;
                (card.kind == CallKind::Execute).then(|| LessonCommand {
                    command: entry.body,
                    status: serde_json::to_value(&card.status)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_default(),
                    error: card.error,
                })
            })
            .collect();
        let title = plan
            .tasks
            .iter()
            .find(|t| t.content.number == stopped.task)
            .map(|t| t.content.title.clone())
            .unwrap_or_default();
        let files = self.files_of(&stopped.project_id, &attempts).await;
        Ok(TaskLesson {
            workflow_id: stopped.workflow_id.clone(),
            version: stopped.version,
            task: stopped.task,
            title,
            attempts,
            commands,
            files,
            stopped_by: None,
            plan_should_have_said: None,
            recorded_at: Storage::now(),
        })
    }

    /// The project's files that the commits of `attempts` changed. A commit
    /// git cannot read adds none: the record is kept without it.
    async fn files_of(&self, project: &ProjectId, attempts: &[LessonAttempt]) -> Vec<String> {
        let Ok(folder) = self.folder(project).await else {
            return Vec::new();
        };
        let git = Git::at(&folder);
        let Some(prefix) = git.prefix().await else {
            return Vec::new();
        };
        let commits: BTreeSet<&str> = (attempts.iter())
            .filter_map(|attempt| attempt.commit.as_deref())
            .collect();
        let mut files = BTreeSet::new();
        for commit in commits {
            for change in git.changes(commit).await.unwrap_or_default() {
                files.extend(change.path.strip_prefix(&prefix).map(str::to_string));
            }
        }
        files.into_iter().take(FILES).collect()
    }

    /// The Planner writes what stopped the work and what the plan should have
    /// said into the task's latest record. Writing again replaces them.
    pub async fn write_lesson(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        task: u32,
        stopped_by: String,
        plan_should_have_said: String,
    ) -> Result<TaskLesson, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        let (stopped_by, said) = (stopped_by.trim(), plan_should_have_said.trim());
        if stopped_by.is_empty() || said.is_empty() {
            return Err(RunsError::EmptyLesson);
        }
        let (_, by) = Self::chooser_of(grant)?;
        let store = &self.inner.store;
        let (attempt, project, mut lesson) = store
            .latest_lesson(workflow, plan.version, task)
            .await?
            .ok_or(RunsError::NoLesson { task })?;
        lesson.stopped_by = Some(stopped_by.to_string());
        lesson.plan_should_have_said = Some(said.to_string());
        let lesson = lesson.without_secrets(&self.redactor(&project).await?);
        if !store.put_lesson(&attempt, &project, &lesson, by).await? {
            return Err(RunsError::NoLesson { task });
        }
        Ok(lesson)
    }

    /// What the project's stopped tasks taught it, the newest first, and which of their files
    /// changed since. No other project's.
    pub async fn lessons(&self, project: &ProjectId) -> Result<Vec<Lesson>, RunsError> {
        let kept = self.inner.store.lessons(project).await?;
        let notes: Vec<_> = (kept.iter())
            .map(|lesson| (lesson.record.recorded_at.as_str(), &lesson.record.files[..]))
            .collect();
        let changed = self.inner.code.changed_since(project, &notes).await;
        let mut titles: HashMap<WorkflowId, String> = HashMap::new();
        let mut lessons = Vec::with_capacity(kept.len());
        for (
            at,
            KeptLesson {
                ids,
                record,
                corrected,
            },
        ) in kept.into_iter().enumerate()
        {
            let workflow = &record.workflow_id;
            if !titles.contains_key(workflow) {
                let plan = self.inner.plans.get(workflow).await;
                let plan = plan.map_err(RunsError::from_plans)?;
                titles.insert(workflow.clone(), plan.title);
            }
            let known = !record.files.is_empty();
            let changed = changed.as_ref().filter(|_| known);
            lessons.push(Lesson {
                // `KeptLesson` holds no task without an id.
                task_id: ids[0].clone(),
                plan_title: titles[workflow].clone(),
                version: record.version,
                task: record.task,
                task_title: record.title,
                recorded_at: record.recorded_at,
                corrected,
                stopped_by: record.stopped_by,
                plan_should_have_said: record.plan_should_have_said,
                missing: (record.attempts.into_iter())
                    .filter_map(|attempt| attempt.addition)
                    .collect(),
                files: record.files,
                files_changed: changed.map(|changed| changed[at].clone()),
                workflow_id: record.workflow_id,
            });
        }
        Ok(lessons)
    }

    /// `lessons` as an agent of `project` is told of them. The person's words are kept as they
    /// wrote them, and an older lesson may hold a value saved since: secrets are taken out here,
    /// and what is stored stays.
    pub async fn lessons_told(&self, project: &ProjectId) -> Result<Vec<Lesson>, RunsError> {
        let hide = self.redactor(project).await?;
        let mut lessons = self.lessons(project).await?;
        for lesson in &mut lessons {
            let mut texts = vec![&mut lesson.plan_title, &mut lesson.task_title];
            texts.extend(
                lesson
                    .corrected
                    .as_mut()
                    .map(|corrected| &mut corrected.words),
            );
            texts.extend(lesson.stopped_by.as_mut());
            texts.extend(lesson.plan_should_have_said.as_mut());
            texts.extend(&mut lesson.missing);
            for text in texts {
                *text = hide.text(text);
            }
        }
        Ok(lessons)
    }

    /// For the words that agents of `project` write into what Runs keeps, or are told of it.
    pub(crate) async fn redactor(&self, project: &ProjectId) -> Result<Redactor, RunsError> {
        let given = [Secrets::project_scope(project.as_str())];
        Ok(self.inner.secrets.redactor(&given).await?)
    }

    /// The person puts their own `words` over the lesson of `task`, for every version of its
    /// plan. They stand over what the Planner writes later, until the person writes others, and
    /// are stored as they are: nothing of what the person wrote is altered.
    pub async fn correct_lesson(
        &self,
        command: String,
        project: &ProjectId,
        task: &TaskId,
        words: String,
    ) -> Result<Lesson, RunsError> {
        let words = words.trim();
        if words.is_empty() || words.chars().count() > WORDS {
            return Err(RunsError::LessonWords(WORDS));
        }
        let input = serde_json::json!({ "project": project, "task": task, "words": words });
        let command = CommandContext::user(command, "run.correct_lesson", input);
        let words = Some(words.to_owned());
        let store = &self.inner.store;
        store.say_of_lesson(command, project, task, words).await?;
        let mut lessons = self.lessons(project).await?.into_iter();
        lessons
            .find(|lesson| lesson.task_id == *task)
            .ok_or(RunsError::NotFound)
    }

    /// The person removes the lesson of `task` for good: a later stop of the task, in any
    /// version of its plan, leaves none again.
    pub async fn remove_lesson(
        &self,
        command: String,
        project: &ProjectId,
        task: &TaskId,
    ) -> Result<(), RunsError> {
        let input = serde_json::json!({ "project": project, "task": task });
        let command = CommandContext::user(command, "run.remove_lesson", input);
        let store = &self.inner.store;
        store.say_of_lesson(command, project, task, None).await
    }
}

impl TaskLesson {
    /// The record with every text somebody wrote through `hide`; its ids, commits and paths stay.
    pub(crate) fn without_secrets(mut self, hide: &Redactor) -> Self {
        let mut texts = vec![&mut self.title];
        for attempt in &mut self.attempts {
            texts.extend(attempt.addition.as_mut());
            texts.extend(attempt.report.as_mut());
        }
        for command in &mut self.commands {
            texts.push(&mut command.command);
            texts.extend(command.error.as_mut());
        }
        texts.extend(self.stopped_by.as_mut());
        texts.extend(self.plan_should_have_said.as_mut());
        for text in texts {
            *text = hide.text(text);
        }
        self
    }
}
