//! Reading an attempt's executor transcript.
use std::path::Path;

use shadows_agent::{ToolCallDetail, Transcript};

use crate::{Attempt, AttemptId, Runs, RunsError};

impl Runs {
    /// The input and output the attempt's executor CLI recorded for `call`.
    /// `None` when the attempt has no session or folder, its transcript is
    /// gone, or it holds no such call.
    pub async fn tool_call(
        &self,
        attempt: &AttemptId,
        call: &str,
    ) -> Result<Option<ToolCallDetail>, RunsError> {
        let attempt = self.inner.store.get(attempt).await?;
        let cwd = match self.folder(&attempt.project_id).await {
            Ok(path) => path,
            Err(RunsError::NotGit) => return Ok(None),
            Err(error) => return Err(error),
        };
        let call = call.to_owned();
        let detail = self
            .read_transcript(&attempt, &cwd, move |file| file.tool_call(&call))
            .await?;
        Ok(detail.flatten())
    }

    /// Runs `read` over the executor's transcript on a bounded blocking
    /// worker; `None` when the thread has no session or no transcript.
    pub(crate) async fn read_transcript<T: Send + 'static>(
        &self,
        attempt: &Attempt,
        cwd: &Path,
        read: impl FnOnce(&Transcript) -> T + Send + 'static,
    ) -> Result<Option<T>, RunsError> {
        let recorded = self
            .inner
            .threads
            .harness_session_id(&attempt.thread_id)
            .await
            .map_err(|error| RunsError::Unavailable(error.to_string()))?;
        let session = match recorded {
            Some(id) => Some(id),
            None => {
                let live = self.inner.harness.live_session_id(&attempt.thread_id).await;
                if live.is_some() {
                    live
                } else {
                    // The first turn can record the id and close the slot between the reads.
                    self.inner
                        .threads
                        .harness_session_id(&attempt.thread_id)
                        .await
                        .map_err(|error| RunsError::Unavailable(error.to_string()))?
                }
            }
        };
        let Some(session) = session else {
            return Ok(None);
        };
        let permit = self
            .inner
            .transcript_reads
            .clone()
            .acquire_owned()
            .await
            .expect("transcript semaphore stays open");
        let harness = self.inner.harness.clone();
        let kind = attempt.harness.clone();
        // An executor in a worktree wrote it under that folder, which may be gone since.
        let cwd = match self.inner.store.thread_folder(&attempt.thread_id).await? {
            Some(folder) => folder,
            None => cwd.to_owned(),
        };
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            harness
                .transcript(&kind, &cwd, &session)
                .map(|file| read(&file))
        })
        .await
        .map_err(|_| RunsError::Unavailable("the transcript read did not finish".into()))
    }
}
