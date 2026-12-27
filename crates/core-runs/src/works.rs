//! One job: the person's word on a work whose agent may still be at it.
//!
//! The agent is stopped first, so that it writes nothing more into what the person refused,
//! deleted or took over; what it left is in the work's folder by then.
use core_plans::WorkflowId;
use core_projects::ProjectId;
use core_threads::ThreadId;
use core_turns::StopOutcome;
use core_workspaces::{
    Deleted, Preparing, Readied, WorkOwner, Workspace, WorkspaceId, WorkspacesError,
};

use crate::{Attempt, Runs, RunsError};

impl Runs {
    /// The conversation whose agent works in `work`, with the task's newest attempt; none for a
    /// task nobody started.
    async fn agent_of(
        &self,
        work: &Workspace,
    ) -> Result<Option<(ThreadId, Option<Attempt>)>, RunsError> {
        match &work.owner {
            WorkOwner::Thread { thread_id } => {
                Ok(Some((ThreadId::from_recorded(thread_id.clone()), None)))
            }
            WorkOwner::Task {
                workflow_id,
                version,
                task,
            } => {
                let workflow = WorkflowId::from_recorded(workflow_id.clone());
                let newest = self.attempts(&workflow, *version, *task).await?;
                let newest = newest.into_iter().next();
                Ok(newest.map(|newest| (newest.thread_id.clone(), Some(newest))))
            }
        }
    }

    /// Stops whatever works in `work` now, an attempt or an answer about it. A work that ended,
    /// or that nobody is at, is fine.
    async fn still(&self, work: &Workspace) -> Result<(), RunsError> {
        if !work.state.live() {
            return Ok(());
        }
        self.stop_work(&work.owner).await?;
        let Some((thread, attempt)) = self.agent_of(work).await? else {
            return Ok(());
        };
        match self.inner.turns.stop_running(&thread).await? {
            StopOutcome::NotLive => {}
            StopOutcome::TerminationFailed => {
                let why = "the session could not be terminated".to_string();
                return Err(RunsError::Unavailable(why));
            }
            StopOutcome::Cancelled | StopOutcome::ResolvedByTurn => {
                if let Some(attempt) = attempt {
                    self.keep_left(&attempt).await;
                }
            }
        }
        Ok(())
    }

    /// The person's no to a work, and with `include_dependents` to those that stand on it.
    /// Refused before anything is stopped when it has such and they are not included.
    pub async fn reject_work(
        &self,
        command: String,
        id: &WorkspaceId,
        include_dependents: bool,
    ) -> Result<Vec<WorkspaceId>, RunsError> {
        let works = &self.inner.workspaces;
        let above = works.live_above(id).await?;
        if above.is_empty() || include_dependents {
            self.still(&works.get(id).await?).await?;
            for work in &above {
                self.still(work).await?;
            }
        }
        Ok(works.reject(command, id, include_dependents).await?)
    }

    /// Removes a work's folder and branch. The agent stays stopped when the delete is then
    /// refused, for the files Git does not keep or a program that holds the folder.
    pub async fn delete_work(
        &self,
        command: String,
        id: &WorkspaceId,
        loss_review: Option<String>,
    ) -> Result<Deleted, RunsError> {
        let works = &self.inner.workspaces;
        self.still(&works.get(id).await?).await?;
        Ok(works.delete(command, id, loss_review).await?)
    }

    /// Leaves a work to the person: its agent is stopped, and the answer says where its folder
    /// is. What they write there is theirs, and its next agent is told of it.
    pub async fn take_over(
        &self,
        command: String,
        id: &WorkspaceId,
    ) -> Result<Workspace, RunsError> {
        let works = &self.inner.workspaces;
        if !works.taken_over(command.clone(), id).await? {
            self.still(&works.get(id).await?).await?;
        }
        Ok(works.take_over(command, id).await?)
    }

    /// Whether an agent works in `work` now, on the task or on a question about it.
    async fn at_work(&self, work: &Workspace) -> Result<bool, RunsError> {
        match self.agent_of(work).await? {
            Some((thread, _)) => Ok(self.inner.operations.thread_is_busy(&thread).await?),
            None => Ok(false),
        }
    }

    /// Combines finished works with the person's branch, aside. Refused while an agent is at one
    /// of them: what it has not finished would be taken up as the person's own edits.
    pub async fn prepare_works(
        &self,
        project: &ProjectId,
        ids: &[WorkspaceId],
    ) -> Result<Preparing, RunsError> {
        let works = &self.inner.workspaces;
        let mut busy = Vec::new();
        // One that cannot be taken is refused by `prepare`, in its own words.
        for work in works.taken_with(ids).await.unwrap_or_default() {
            if self.at_work(&work).await? {
                busy.push(work.id);
            }
        }
        if !busy.is_empty() {
            return Err(WorkspacesError::AgentAtWork { works: busy }.into());
        }
        Ok(works.prepare(project, ids).await?)
    }

    /// The person's word that a work they took over is ready: its result is what its branch
    /// holds then. It marks no task done and proves nothing: the checks run on it when it is
    /// accepted, as on any result.
    pub async fn ready_work(
        &self,
        command: String,
        id: &WorkspaceId,
        words: String,
    ) -> Result<Readied, RunsError> {
        let works = &self.inner.workspaces;
        if let Some(before) = works.made_ready(command.clone(), id, &words).await? {
            return Ok(before);
        }
        if self.at_work(&works.get(id).await?).await? {
            let works = vec![id.clone()];
            return Err(WorkspacesError::AgentAtWork { works }.into());
        }
        Ok(works.make_ready(command, id, &words).await?)
    }

    /// Sends the result in a folder back to its agent with the person's words. A
    /// conversation's own work goes on with the next message in it, so it is refused here.
    pub async fn send_back_work(
        &self,
        command: String,
        id: &WorkspaceId,
        words: String,
    ) -> Result<Workspace, RunsError> {
        let works = &self.inner.workspaces;
        let work = works.get(id).await?;
        let WorkOwner::Task {
            workflow_id,
            version,
            task,
        } = &work.owner
        else {
            let why = "a conversation's work goes on with your next message in it";
            return Err(WorkspacesError::Invalid(why.into()).into());
        };
        // The task may have a newer folder: the words are about this one.
        if !work.state.live() {
            return Err(WorkspacesError::WrongState {
                found: work.state,
                wanted: "sent back",
            }
            .into());
        }
        let workflow = WorkflowId::from_recorded(workflow_id.clone());
        self.send_back(command, &workflow, *version, *task, words)
            .await?;
        Ok(works.get(id).await?)
    }
}
