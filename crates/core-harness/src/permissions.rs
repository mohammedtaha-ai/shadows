//! Person answers to the permission requests of live AYLUL and Planner sessions.
use crate::live::Live;
use crate::standing_permissions::SessionAnswer;
use crate::{Harness, HarnessError, PermissionAnswer, WaitingPermission};
use core_db::{CommandContext, Storage};
use core_threads::ThreadId;
use shadows_agent::acp::PermissionError;
use std::time::Duration;

impl Harness {
    /// Every request a live AYLUL or Planner session holds, oldest first; a
    /// Planner's is named `Planner`. An executor's session holds none.
    pub async fn waiting_permissions(&self) -> Vec<WaitingPermission> {
        let mut out = Vec::new();
        for (thread, slot) in self.sessions.slots().await {
            Self::add_held(&mut out, &thread, slot.lock().await.as_ref());
        }
        Self::oldest_first(out)
    }

    /// The same requests, read within `bound` over all the sessions, and the
    /// conversations whose session stayed busy (being opened or stopped) until then.
    pub async fn waiting_permissions_within(
        &self,
        bound: Duration,
    ) -> (Vec<WaitingPermission>, Vec<ThreadId>) {
        let until = tokio::time::Instant::now() + bound;
        let (mut out, mut unread) = (Vec::new(), Vec::new());
        for (thread, slot) in self.sessions.slots().await {
            match tokio::time::timeout_at(until, slot.lock()).await {
                Ok(live) => Self::add_held(&mut out, &thread, live.as_ref()),
                Err(_) => unread.push(thread),
            }
        }
        (Self::oldest_first(out), unread)
    }

    fn oldest_first(mut held: Vec<WaitingPermission>) -> Vec<WaitingPermission> {
        held.sort_by(|a, b| (&a.asked_at, &a.request_id).cmp(&(&b.asked_at, &b.request_id)));
        held
    }

    fn add_held(out: &mut Vec<WaitingPermission>, thread: &ThreadId, live: Option<&Live>) {
        let Some(item) = live.filter(|item| !item.opened.connection.is_closed()) else {
            return;
        };
        let agent = match &item.opened.aylul_usage {
            Some(usage) => usage.agent_slug.clone(),
            None => "Planner".to_string(),
        };
        for waiting in item.opened.connection.held_permissions() {
            let nanos = i128::try_from(waiting.asked_at)
                .unwrap_or(i128::MAX)
                .saturating_mul(1_000_000);
            let date = time::OffsetDateTime::from_unix_timestamp_nanos(nanos)
                .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
            out.push(WaitingPermission {
                project_id: item.project.clone(),
                thread_id: thread.clone(),
                agent: agent.clone(),
                request_id: waiting.request,
                title: waiting.title,
                options: waiting.options,
                details: waiting.details,
                asked_at: date
                    .format(time::macros::format_description!(
                        "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
                    ))
                    .expect("UTC timestamp formats"),
            });
        }
    }

    pub async fn answer_permission(
        &self,
        command_id: String,
        thread: &ThreadId,
        request: &str,
        option: &str,
    ) -> Result<PermissionAnswer, HarnessError> {
        let mut command = CommandContext::user(
            command_id,
            "thread.permission_answer",
            serde_json::json!({"thread_id":thread,"request_id":request,"option_id":option}),
        );
        command.agent = Some("human".into());
        if let Some(answer) = self.store.permission_replay(&command, thread).await? {
            return Ok(answer);
        }
        let slot = self
            .sessions
            .slots()
            .await
            .get(thread)
            .cloned()
            .ok_or(HarnessError::PermissionNotFound)?;
        let mut live = slot.lock().await;
        if let Some(answer) = self.store.permission_replay(&command, thread).await? {
            return Ok(answer);
        }
        let item = live.as_mut().ok_or(HarnessError::PermissionNotFound)?;
        let asked = item.opened.connection.held_permissions();
        let asked = asked.into_iter().find(|held| held.request == request);
        let prepared = item
            .opened
            .connection
            .prepare_permission_answer(request, option)
            .await
            .map_err(Self::permission_error)?;
        let answer = PermissionAnswer {
            thread_id: thread.clone(),
            request_id: request.into(),
            option_id: option.into(),
            kind: prepared.option().kind.clone(),
            answered_at: Storage::now(),
        };
        let lasts = prepared.option().kind == "allow_always";
        let kept = SessionAnswer::of(
            prepared.option(),
            &asked.map(|held| held.title).unwrap_or_default(),
            request,
        );
        if lasts {
            // The ages of the others are read before this one changes the file.
            let agent = item.opened.aylul_usage.is_some();
            (self.sessions.note_ages(agent, &item.project, &item.folder)).await;
        }
        let (answer, written) = self.store.record_permission_answer(command, answer).await?;
        if written {
            prepared.commit().map_err(Self::permission_error)?;
            item.answers.extend(kept);
        }
        Ok(answer)
    }

    fn permission_error(error: PermissionError) -> HarnessError {
        match error {
            PermissionError::Unknown => HarnessError::PermissionNotFound,
            PermissionError::Settled => HarnessError::PermissionSettled,
            PermissionError::OptionNotOffered => HarnessError::PermissionOptionNotOffered,
        }
    }
}
