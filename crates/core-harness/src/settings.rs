//! One job: setting an open session's options.
//!
//! Every `session/set_config_option` Shadows sends goes through here: the
//! opening's remembered settings, the model, effort or mode
//! a person picks (and the picked model's remembered effort), and a turn's own
//! settings before its prompt. The harness answers
//! each with the complete set, which becomes the thread's latest offer
//! (`offers.rs`).

use super::store::Remembered;
use super::{LeaseError, OpenSession, Sessions};
use crate::HarnessError;
use core_threads::ThreadId;
use shadows_agent::{TurnSettings, choices::Offered, connection::ConnectionError};

/// Why the session's model or effort was not changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum SettingRefused {
    /// The session does not offer it: a model not in its list, or an effort
    /// the model it holds does not offer.
    #[error("the session does not offer this value")]
    NotOffered,
    /// The harness refused it, in its own words.
    #[error("{0}")]
    Harness(String),
    /// The session could not be taken: a turn holds it, or it closed.
    #[error(transparent)]
    Lease(#[from] LeaseError),
}

impl Sessions {
    pub(super) async fn set_mode(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        offered: Offered,
        mode: &str,
    ) -> Result<Offered, SettingRefused> {
        if !offered.offers_mode(mode) {
            return Err(SettingRefused::NotOffered);
        }
        if offered.current.mode == mode {
            return Ok(offered);
        }
        self.set_option(thread, opened, &offered.ids.mode, mode)
            .await
            .map_err(refused)
    }

    /// Sets the conversation's mode on an idle or opening session. A mode the
    /// harness refuses for the model the session holds (Claude Code's `auto` on a
    /// model without it) leaves the adapter's own mode, as a refused remembered
    /// model or effort does; a turn that asks for it is still refused at prepare.
    pub(super) async fn settle_mode(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        offered: Offered,
        mode: &str,
    ) -> Result<Offered, SettingRefused> {
        let current = offered.clone();
        match self.set_mode(thread, opened, offered, mode).await {
            Err(SettingRefused::Harness(message)) => {
                tracing::info!(mode, %message, "sessions.mode_refused: kept the adapter's");
                Ok(current)
            }
            other => other,
        }
    }

    /// Sets one of the session's options. The harness answers the complete
    /// set, which becomes the thread's latest offer and is published.
    pub async fn set_option(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        config_id: &str,
        value: &str,
    ) -> Result<Offered, ConnectionError> {
        let connection = opened.connection();
        let answer = tokio::time::timeout(
            self.config.setup_wait,
            connection.set_option(&opened.session_id, config_id, crate::model_name(value)),
        )
        .await
        .map_err(|_| {
            ConnectionError::Rpc("the harness did not answer the settings request".into())
        })??;
        Ok(self.offers.record(thread, &answer))
    }

    /// Sets the session to `model` as soon as a person picks it, so
    /// the efforts it answers are that model's before any turn; when it moves
    /// to the model, then to `effort`, that model's remembered effort, if it
    /// is still offered. The session is held the way a turn holds it,
    /// so neither a turn nor a `/context` read runs while it changes; it is
    /// given back whatever the outcome. Nothing durable is written: a turn
    /// records its own model.
    pub(crate) async fn change_model(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        model: &str,
        effort: Option<&str>,
    ) -> Result<Offered, SettingRefused> {
        self.settle_model(thread, opened, model, effort)
            .await
            .map(|(_, offered)| offered)
    }

    async fn settle_model(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        model: &str,
        effort: Option<&str>,
    ) -> Result<(OpenSession, Offered), SettingRefused> {
        let events = self.lease_events(thread, opened).await?;
        let changed = async {
            let offered = self.set_model(thread, opened, model, effort).await?;
            let current = self
                .open_selected(thread, false, Some((opened, &offered)))
                .await
                .map_err(|error| SettingRefused::Harness(error.to_string()))?;
            let offered = self.offered(thread).await.ok_or(LeaseError::Closed)?;
            Ok((current, offered))
        }
        .await;
        self.give_back_events(thread, opened, events).await;
        changed
    }

    /// Sets the session to `effort` as soon as a person picks it,
    /// held as `change_model` holds it. Nothing durable is written.
    pub(crate) async fn change_effort(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        effort: &str,
    ) -> Result<Offered, SettingRefused> {
        let events = self.lease_events(thread, opened).await?;
        let changed = self.set_effort(thread, opened, effort).await;
        self.give_back_events(thread, opened, events).await;
        changed
    }

    async fn set_model(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        model: &str,
        effort: Option<&str>,
    ) -> Result<Offered, SettingRefused> {
        let offered = self.offered(thread).await.ok_or(LeaseError::Closed)?;
        if !offered.offers_model(model) {
            return Err(SettingRefused::NotOffered);
        }
        if offered.current.model == model {
            return Ok(offered);
        }
        let id = offered.ids.model.clone();
        let next = (self.set_option(thread, opened, &id, model).await).map_err(refused)?;
        (self.remembered_effort(thread, opened, next, effort).await).map_err(refused)
    }

    async fn set_effort(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        effort: &str,
    ) -> Result<Offered, SettingRefused> {
        let offered = self.offered(thread).await.ok_or(LeaseError::Closed)?;
        let Some(id) = offered
            .ids
            .effort
            .clone()
            .filter(|_| offered.offers_effort(effort))
        else {
            return Err(SettingRefused::NotOffered);
        };
        if offered.current.effort.as_deref() == Some(effort) {
            return Ok(offered);
        }
        (self.set_option(thread, opened, &id, effort).await).map_err(refused)
    }

    /// Sets the session to `effort`, the remembered effort of the model it
    /// holds, unless there is none, the model does not offer it or the harness
    /// refuses it: then the adapter's current effort stands.
    async fn remembered_effort(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        offered: Offered,
        effort: Option<&str>,
    ) -> Result<Offered, ConnectionError> {
        let (Some(effort), Some(id)) = (effort, offered.ids.effort.clone()) else {
            return Ok(offered);
        };
        if offered.current.effort.as_deref() == Some(effort) {
            return Ok(offered);
        }
        let offers = offered.offers_effort(effort);
        Ok((self
            .try_remembered(thread, opened, &id, effort, offers)
            .await?)
            .unwrap_or(offered))
    }

    /// Opening restores model and effort before applying the conversation's mode,
    /// because a model change may move the mode. The caller supplies the policy
    /// default when no remembered mode remains allowed.
    pub(super) async fn apply_opening_settings(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        mut offered: Offered,
        mode: &str,
        remembered: Remembered,
    ) -> Result<(), ConnectionError> {
        if let Some(model) = remembered.model
            && offered.current.model != model
        {
            let id = offered.ids.model.clone();
            let offers = offered.offers_model(&model);
            if let Some(next) = self
                .try_remembered(thread, opened, &id, &model, offers)
                .await?
            {
                offered = next;
            }
        }
        let effort = remembered
            .efforts
            .get(&offered.current.model)
            .map(String::as_str);
        offered = self
            .remembered_effort(thread, opened, offered, effort)
            .await?;
        self.settle_mode(thread, opened, offered, mode)
            .await
            .map_err(|error| ConnectionError::Rpc(error.to_string()))?;
        Ok(())
    }

    /// Sets one remembered value, or skips it with a line saying why: it is
    /// not on offer, or the harness refused it (an account that cannot use the
    /// model). Only a connection failure is an error.
    async fn try_remembered(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        config_id: &str,
        value: &str,
        offered: bool,
    ) -> Result<Option<Offered>, ConnectionError> {
        if !offered {
            tracing::info!(config_id, value, "sessions.remembered_not_offered: dropped");
            return Ok(None);
        }
        match self.set_option(thread, opened, config_id, value).await {
            Ok(next) => Ok(Some(next)),
            Err(ConnectionError::Rpc(message)) => {
                tracing::info!(config_id, value, %message, "sessions.remembered_refused: dropped");
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Before the prompt, the session is set to the turn's model,
    /// effort and mode, one call per value that differs from what the session
    /// holds. `Err` names the setting the harness refused, in its words;
    /// nothing has been sent to the model.
    pub(crate) async fn prepare_turn(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        settings: &TurnSettings,
    ) -> Result<(), String> {
        let mut offered = self
            .offered(thread)
            .await
            .ok_or("the harness session closed before the turn")?;
        let refused = |what: &str, value: &str, e: ConnectionError| format!("{what} {value}: {e}");
        offered = self
            .model_for_turn(thread, opened, offered, &settings.model)
            .await
            .map_err(|e| refused("model", &settings.model, e))?;
        if let Some(effort) = &settings.effort
            && offered.current.effort.as_ref() != Some(effort)
        {
            let id = offered
                .ids
                .effort
                .clone()
                .ok_or_else(|| format!("effort {effort}: the model offers no effort"))?;
            offered = self
                .set_option(thread, opened, &id, effort)
                .await
                .map_err(|e| refused("effort", effort, e))?;
        }
        self.set_mode(thread, opened, offered, &settings.mode)
            .await
            .map_err(|e| format!("mode {}: {e}", settings.mode))?;
        Ok(())
    }
}

/// A refused `set_option` while a person changes a setting: the harness's own
/// words, or the session gone.
fn refused(error: ConnectionError) -> SettingRefused {
    match error {
        ConnectionError::Rpc(message) | ConnectionError::UsageLimit(message) => {
            SettingRefused::Harness(message)
        }
        // Only a resume answers it; a setting on a gone session is a closed one.
        ConnectionError::Closed | ConnectionError::SessionNotFound(_) => {
            SettingRefused::Lease(LeaseError::Closed)
        }
        ConnectionError::Protocol(message) => SettingRefused::Harness(message.into()),
    }
}

impl Sessions {
    async fn model_for_turn(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        offered: Offered,
        model: &str,
    ) -> Result<Offered, ConnectionError> {
        if offered.current.model == model {
            return Ok(offered);
        }
        self.set_option(thread, opened, &offered.ids.model, model)
            .await
    }
}
impl super::Harness {
    /// The session's offer for `model`, with the model it held when this set
    /// another. Efforts belong to a model, so a turn naming another model than
    /// the session holds sets it first: the only session change made
    /// before the transaction, since it records nothing. The harness refusing
    /// it is `SettingNotOffered` in its words.
    pub async fn offer_for_model(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        model: &str,
    ) -> Result<(OpenSession, Offered, Option<String>), HarnessError> {
        let closed = || HarnessError::HarnessStartFailed("the harness session closed".into());
        // A model of another provider on a CLI that cannot reach one is refused below.
        let opened = &if opened.runs(model) || !opened.can_move() {
            opened.clone()
        } else {
            self.sessions.open_on(thread, model, false).await?
        };
        self.sessions.settle_move(thread, opened).await?;
        let offered = self.sessions.offered(thread).await.ok_or_else(closed)?;
        if offered.current.model == model || !offered.offers_model(model) {
            return Ok((opened.clone(), offered, None));
        }
        let previous = offered.current.model.clone();
        match self
            .sessions
            .settle_model(thread, opened, model, None)
            .await
        {
            Ok((current, next)) => Ok((current, next, Some(previous))),
            Err(error) => Err(super::refusal("model", model, error)),
        }
    }

    /// Sets back the model `offer_for_model` replaced. The turn's refusal is
    /// the answer either way, so a harness that will not take the model back
    /// is logged, not returned.
    pub async fn set_model_back(
        &self,
        thread: &ThreadId,
        opened: &OpenSession,
        _offered: &Offered,
        previous: &str,
    ) {
        if let Err(e) = self
            .sessions
            .settle_model(thread, opened, previous, None)
            .await
        {
            tracing::warn!(
                thread_id = %thread,
                model = previous,
                error = %e,
                "turn.model_not_set_back"
            );
        }
    }
}
