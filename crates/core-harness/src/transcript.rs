//! Reading a thread session's CLI transcript.
use std::path::{Path, PathBuf};

use core_db::StorageError;
use core_threads::{ThreadId, Threads};
use shadows_agent::{ToolCallDetail, Transcript, policy};

use crate::sessions::Sessions;
use crate::{Harness, HarnessError};

impl Harness {
    /// A CLI transcript in the session's launch environment. Codex discovery
    /// uses disk I/O, so callers do this on a blocking worker.
    pub fn transcript(&self, harness: &str, cwd: &Path, session: &str) -> Option<Transcript> {
        self.sessions.transcript(harness, cwd, session)
    }

    /// The input and output the thread's CLI recorded for `call`. `None` when
    /// the thread has no session yet, its transcript is gone, or it holds no
    /// such call: the detail is the CLI's, and Shadows keeps no copy.
    pub async fn tool_call(
        &self,
        thread: &ThreadId,
        call: &str,
    ) -> Result<Option<ToolCallDetail>, HarnessError> {
        let mut conn = self
            .store
            .storage
            .reader()
            .begin()
            .await
            .map_err(StorageError::from)?;
        let context = Threads::turn_context_in(&mut conn, thread).await?;
        drop(conn);
        let session = match context.harness_session_id {
            Some(session) => Some(session),
            None => self.live_session_id(thread).await,
        };
        let (Some(session), Some(cwd)) = (session, context.project_directory) else {
            return Ok(None);
        };
        let permit = self
            .transcript_reads
            .clone()
            .acquire_owned()
            .await
            .expect("transcript semaphore stays open");
        let sessions = self.sessions.clone();
        let harness = context.harness;
        let call = call.to_owned();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            sessions
                .transcript(&harness, &cwd, &session)
                .and_then(|file| file.tool_call(&call))
        })
        .await
        .map_err(|_| HarnessError::HarnessUnavailable("the transcript read did not finish".into()))
    }
}

impl Sessions {
    fn transcript(&self, harness: &str, cwd: &Path, session: &str) -> Option<Transcript> {
        match harness {
            policy::CLAUDE_CODE => {
                if let Some(theirs) = self.provider_transcript(cwd, session) {
                    return Some(theirs);
                }
                let spec = self.adapter.process_spec(cwd);
                let home_var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
                let config = spec
                    .env
                    .iter()
                    .rev()
                    .find(|(name, _)| name == "CLAUDE_CONFIG_DIR")
                    .map(|(_, value)| PathBuf::from(value))
                    .or_else(|| {
                        std::env::var_os(home_var).map(|home| PathBuf::from(home).join(".claude"))
                    })?;
                Some(Transcript::claude(&config, cwd, session))
            }
            policy::CODEX => self.config.codex.as_ref()?.transcript(session),
            _ => None,
        }
    }
}
