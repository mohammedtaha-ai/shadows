//! One job: the passes sessions on a saved provider call their provider with.
//!
//! A session's environment names Shadows as its API and holds a pass that is good for this
//! session, while it is open, on this machine. The provider's key never enters a session.
use crate::{Harness, HarnessError};
use core_providers::{RelayAnswer, RelayRequest};
use core_threads::ThreadId;
use std::collections::HashMap;
use std::sync::Mutex;

/// Where the adapter serves the relay, beside `/mcp`.
pub const RELAY_PATH: &str = "/provider";

/// What a pass opens.
struct Pass {
    thread: ThreadId,
    provider: String,
}

#[derive(Default)]
pub(crate) struct Passes(Mutex<HashMap<String, Pass>>);

impl Passes {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Pass>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The thread's one pass; an earlier one stops working.
    pub(crate) fn issue(&self, thread: &ThreadId, provider: &str) -> String {
        let pass = format!(
            "shadows-{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let mut live = self.lock();
        live.retain(|_, held| held.thread != *thread);
        live.insert(
            pass.clone(),
            Pass {
                thread: thread.clone(),
                provider: provider.to_owned(),
            },
        );
        pass
    }

    pub(crate) fn revoke(&self, thread: &ThreadId) {
        self.lock().retain(|_, held| held.thread != *thread);
    }

    fn provider(&self, pass: &str) -> Option<String> {
        self.lock().get(pass).map(|held| held.provider.clone())
    }
}

impl Harness {
    /// Sends one request of an open session to the provider its pass names. `None` when no
    /// open session holds `pass`.
    pub async fn relay(
        &self,
        pass: &str,
        request: RelayRequest,
    ) -> Option<Result<RelayAnswer, HarnessError>> {
        let provider = self.sessions.passes.provider(pass)?;
        let answer = self
            .sessions
            .owners
            .providers
            .relay(&provider, request)
            .await;
        Some(answer.map_err(Into::into))
    }
}
