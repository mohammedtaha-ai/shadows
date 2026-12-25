//! One job: the person's word on a work whose agent may still be at it.
//!
//! The agent is stopped first, so that it writes nothing more into what the person refused,
//! deleted or took over; what it left is in the work's folder by then.
use core_threads::ThreadId;
use core_turns::StopOutcome;
use core_workspaces::{Deleted, WorkOwner, Workspace, WorkspaceId, WorkspacesError};

use crate::{Runs, RunsError};

impl Runs {
    /// Stops whatever works in `work` now. A work that ended, or that nobody is at, is fine.
    async fn still(&self, work: &Workspace) -> Result<(), RunsError> {
        if !work.state.live() {
            return Ok(());
        }
        let WorkOwner::Thread { thread_id } = &work.owner else {
            return self.stop_work(&work.owner).await;
        };
        let thread = ThreadId::from_recorded(thread_id.clone());
        match self.inner.turns.stop_running(&thread).await? {
            StopOutcome::TerminationFailed => {
                let why = "the session could not be terminated".to_string();
                Err(RunsError::Unavailable(why))
            }
            _ => Ok(()),
        }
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
        accept_not_kept: bool,
    ) -> Result<Deleted, RunsError> {
        let works = &self.inner.workspaces;
        self.still(&works.get(id).await?).await?;
        Ok(works.delete(command, id, accept_not_kept).await?)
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
        let workflow = core_plans::WorkflowId::from_recorded(workflow_id.clone());
        self.send_back(command, &workflow, *version, *task, words)
            .await?;
        Ok(works.get(id).await?)
    }
}
