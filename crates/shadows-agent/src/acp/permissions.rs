//! In-flight permission requests and their single-settlement lifecycle: an ACP
//! adapter's and a Codex app-server's are held alike until the person answers.
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use super::Connection;
use crate::events::{HarnessEvent, PermissionDetails, PermissionOption};
use agent_client_protocol::v1::Responder;
use agent_client_protocol::v1::schema::{
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionPolicy {
    Refuse,
    Ask,
}

#[derive(Debug, Clone)]
pub struct WaitingPermission {
    pub request: String,
    pub session: String,
    pub title: String,
    pub options: Vec<PermissionOption>,
    pub details: PermissionDetails,
    pub asked_at: u128,
}

#[derive(Debug, thiserror::Error)]
pub enum PermissionError {
    #[error("permission request is unknown")]
    Unknown,
    #[error("permission request is settled")]
    Settled,
    #[error("permission option was not offered")]
    OptionNotOffered,
}

/// How a held request is answered back to its program: the chosen option, or
/// `None` when it is refused unanswered.
pub(crate) type Respond = Box<dyn FnOnce(Option<&PermissionOption>) + Send>;

struct Held {
    waiting: WaitingPermission,
    respond: Respond,
}
#[derive(Default)]
struct State {
    waiting: HashMap<String, Held>,
    settled: HashSet<String>,
    /// What the calls that have not ended told of themselves, by their id: a request names its
    /// call and repeats little of it.
    calls: HashMap<String, PermissionDetails>,
}
#[derive(Clone)]
pub(crate) struct Permissions {
    state: Arc<Mutex<State>>,
    pub(crate) settlement: Arc<tokio::sync::Mutex<()>>,
    events: Arc<dyn Fn(HarnessEvent) + Send + Sync>,
}
impl Permissions {
    pub(crate) fn new(events: impl Fn(HarnessEvent) + Send + Sync + 'static) -> Self {
        Self {
            state: Arc::default(),
            settlement: Arc::default(),
            events: Arc::new(events),
        }
    }
    /// Keeps what a reported call tells of itself until it ends.
    pub(crate) fn saw(&self, event: &HarnessEvent) {
        let HarnessEvent::ToolCall {
            id,
            status,
            tool,
            facts,
            ..
        } = event
        else {
            return;
        };
        let calls = &mut self.state.lock().unwrap().calls;
        if matches!(status.as_deref(), Some("completed" | "failed" | "stopped")) {
            calls.remove(id);
            return;
        }
        let places = facts.locations.iter().flatten();
        let told = PermissionDetails {
            tool: tool.clone(),
            kind: facts.kind.clone(),
            targets: places.map(|place| place.path.clone()).collect(),
            ..Default::default()
        };
        let told = told.with_call(calls.get(id));
        calls.insert(id.clone(), told);
    }

    pub(super) fn hold(
        &self,
        request: RequestPermissionRequest,
        responder: Responder<RequestPermissionResponse>,
    ) {
        let details = PermissionDetails::of_request(&request);
        let call = request.tool_call.tool_call_id.to_string();
        let options = request
            .options
            .into_iter()
            .map(PermissionOption::from)
            .collect();
        let respond: Respond = Box::new(move |choice| {
            let outcome = match choice {
                Some(choice) => RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                    choice.option_id.clone(),
                )),
                None => RequestPermissionOutcome::Cancelled,
            };
            let _ = responder.respond(RequestPermissionResponse::new(outcome));
        });
        self.hold_with(
            request.session_id.to_string(),
            request.tool_call.fields.title.unwrap_or_default(),
            options,
            (&call, details),
            respond,
        );
    }

    /// Holds one request for the person and tells the turn it waits. `about` is the id of the
    /// call it stands for and what the request itself tells of it.
    pub(crate) fn hold_with(
        &self,
        session: String,
        title: String,
        options: Vec<PermissionOption>,
        about: (&str, PermissionDetails),
        respond: Respond,
    ) {
        let mut state = self.state.lock().unwrap();
        let waiting = WaitingPermission {
            request: uuid::Uuid::new_v4().to_string(),
            session,
            title,
            options,
            details: about.1.with_call(state.calls.get(about.0)),
            asked_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
        };
        let event = HarnessEvent::PermissionAsked {
            request: waiting.request.clone(),
            title: waiting.title.clone(),
            options: waiting.options.clone(),
            asked_at: waiting.asked_at,
        };
        state
            .waiting
            .insert(waiting.request.clone(), Held { waiting, respond });
        (self.events)(event);
    }
    fn answer(&self, request: &str, option: &str) -> Result<(), PermissionError> {
        let mut state = self.state.lock().unwrap();
        let held = state.waiting.get(request).ok_or_else(|| {
            if state.settled.contains(request) {
                PermissionError::Settled
            } else {
                PermissionError::Unknown
            }
        })?;
        let choice = held
            .waiting
            .options
            .iter()
            .find(|o| o.option_id == option)
            .ok_or(PermissionError::OptionNotOffered)?;
        let choice = choice.clone();
        let held = state.waiting.remove(request).unwrap();
        state.settled.insert(request.to_owned());
        (self.events)(HarnessEvent::PermissionAnswered {
            request: request.into(),
            option: option.into(),
            kind: choice.kind.clone(),
            name: choice.name.clone(),
        });
        (held.respond)(Some(&choice));
        Ok(())
    }
    pub(crate) fn refuse_session(&self, session: &str, reason: &str) {
        self.refuse_matching(reason, |w| w.session == session);
    }
    pub(crate) fn refuse_matching(
        &self,
        reason: &str,
        matches: impl Fn(&WaitingPermission) -> bool,
    ) {
        let mut state = self.state.lock().unwrap();
        let mut ids: Vec<_> = state
            .waiting
            .iter()
            .filter(|(_, h)| matches(&h.waiting))
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        for id in ids {
            let held = state.waiting.remove(&id).unwrap();
            state.settled.insert(id.clone());
            (self.events)(HarnessEvent::PermissionRefused {
                title: held.waiting.title,
                request: Some(id),
                reason: Some(reason.into()),
            });
            (held.respond)(None);
        }
    }
}
impl Permissions {
    pub(crate) fn held(&self) -> Vec<WaitingPermission> {
        self.state
            .lock()
            .unwrap()
            .waiting
            .values()
            .map(|h| h.waiting.clone())
            .collect()
    }

    /// Pins the request's option; `closed` is whether its program is gone.
    pub(crate) async fn prepare(
        &self,
        request: &str,
        option: &str,
        closed: bool,
    ) -> Result<PreparedPermissionAnswer, PermissionError> {
        let guard = self.settlement.clone().lock_owned().await;
        let state = self.state.lock().unwrap();
        let held = state.waiting.get(request).ok_or_else(|| {
            if state.settled.contains(request) {
                PermissionError::Settled
            } else {
                PermissionError::Unknown
            }
        })?;
        if closed {
            return Err(PermissionError::Settled);
        }
        let choice = held
            .waiting
            .options
            .iter()
            .find(|choice| choice.option_id == option)
            .cloned()
            .ok_or(PermissionError::OptionNotOffered)?;
        Ok(PreparedPermissionAnswer {
            permissions: self.clone(),
            request: request.into(),
            choice,
            _guard: guard,
        })
    }

    pub(crate) async fn refuse_all(&self, reason: &str) {
        let _guard = self.settlement.lock().await;
        self.refuse_matching(reason, |_| true);
    }
}

impl Connection {
    pub fn held_permissions(&self) -> Vec<WaitingPermission> {
        self.permissions.held()
    }
    pub async fn prepare_permission_answer(
        &self,
        request: &str,
        option: &str,
    ) -> Result<PreparedPermissionAnswer, PermissionError> {
        self.permissions
            .prepare(request, option, self.is_closed())
            .await
    }
    pub async fn answer_permission(
        &self,
        request: &str,
        option: &str,
    ) -> Result<(), PermissionError> {
        self.prepare_permission_answer(request, option)
            .await?
            .commit()
    }
    pub async fn refuse_held(&self, reason: &str) {
        self.permissions.refuse_all(reason).await;
    }
}

/// Pins an offered option while its owner durably records the person's command.
/// Dropping it without commit leaves the request waiting.
pub struct PreparedPermissionAnswer {
    permissions: Permissions,
    request: String,
    choice: PermissionOption,
    _guard: tokio::sync::OwnedMutexGuard<()>,
}

impl PreparedPermissionAnswer {
    pub fn option(&self) -> &PermissionOption {
        &self.choice
    }

    pub fn commit(self) -> Result<(), PermissionError> {
        self.permissions
            .answer(&self.request, &self.choice.option_id)
    }
}
