//! One job: the readers. Each area is one reader's thread, a few at a time; a reader ends by
//! its report, by failing or by a stop, and its end starts the next. When none is left the
//! Planner's conversation is told once.

use std::time::Duration;

use codebase::IndexState;
use core_db::CommandContext;
use core_grants::{Grant, GrantKind};
use core_harness::BegunBy;
use core_intake::{AreaReport, Begin, Claimed, IntakeState, IntakeView, ReaderChoice, Settled};
use core_projects::ProjectId;
use core_threads::ThreadId;
use core_turns::{Notice, Operation, SendTurn};

use crate::{Intake, ProjectIntakeError, Result, prompt};

/// Readers at work together: more would meet the person's limit, not finish sooner.
const AT_ONCE: u32 = 3;
/// A turn's ending is announced; this only bounds an announcement that was missed.
const RECHECK: Duration = Duration::from_secs(2);
const REPORT_MAX: usize = 60_000;

/// Who reads, and which Planner's conversation hears of it.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct IntakeStart {
    /// The one it had, or the smallest model there is, when left out.
    #[serde(default)]
    pub reader: Option<ReaderChoice>,
    #[serde(default)]
    pub thread_id: Option<ThreadId>,
}

/// The card of a message Shadows sends the Planner about an intake.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(tag = "intake", rename_all = "snake_case")]
pub enum IntakeNotice {
    /// Nothing is left to read.
    Read { read: u32, failed: u32 },
    /// The person chose on the page.
    Chosen {
        choice: core_intake::IntakeChoice,
        #[schema(required)]
        structure: Option<String>,
    },
}

/// How a reader's work ended.
enum Ended {
    /// It reported, or the reason it did not.
    Itself(Option<String>),
    /// The account's limit cut it: every other reader would meet it too.
    Limit(String),
}

impl Intake {
    /// Starts the reading, or goes on with what is left of it, for the person.
    pub async fn start(
        &self,
        command_id: String,
        project: &ProjectId,
        start: IntakeStart,
    ) -> Result<IntakeView> {
        let params = serde_json::json!({ "project": project, "start": start });
        let ctx = CommandContext::user(command_id, "intake.start", params);
        self.start_with(ctx, project, start).await
    }

    /// The Planner's or an external agent's start, at the person's word. A Planner's own
    /// conversation is the one that is told.
    pub async fn start_for(
        &self,
        grant: &Grant,
        reader: Option<ReaderChoice>,
    ) -> Result<IntakeView> {
        Self::plans(grant)?;
        let start = IntakeStart {
            reader,
            thread_id: grant.thread_id.clone(),
        };
        let ctx = Self::command(grant, "intake.start");
        self.start_with(ctx, &grant.project_id, start).await
    }

    async fn start_with(
        &self,
        ctx: CommandContext,
        project: &ProjectId,
        start: IntakeStart,
    ) -> Result<IntakeView> {
        let before = self.view(project).await?;
        match self.code.status(project).await?.state {
            IndexState::Ready => {}
            IndexState::NoDirectory | IndexState::DirectoryMissing => {
                return Err(ProjectIntakeError::Invalid(
                    "the project's folder is not there".into(),
                ));
            }
            IndexState::Inactive | IndexState::Indexing { .. } => {
                self.code.touch(project).await;
                if before.areas.is_empty() {
                    return Err(ProjectIntakeError::Invalid(
                        "the project's files are still being listed: try again in a few seconds"
                            .into(),
                    ));
                }
            }
        }
        let reader = match start.reader.or(before.reader) {
            Some(reader) => reader,
            None => self.default_reader().await.ok_or_else(|| {
                ProjectIntakeError::NotOffered("no harness on this machine answers".into())
            })?,
        };
        let catalog = self.harness.catalog(&reader.harness).await?;
        if let Some(refused) = catalog.refusal(&reader.model, reader.effort.as_deref()) {
            return Err(ProjectIntakeError::NotOffered(refused));
        }
        let thread = match (start.thread_id, before.thread_id) {
            (Some(thread), _) => Some(self.planner(project, &thread).await?),
            (None, Some(kept)) => Some(kept),
            (None, None) => self.newest_planner(project).await?,
        };
        let planned = self.planned(project).await?;
        let begin = Begin { reader, thread };
        self.record.begin(ctx, project, begin, planned).await?;
        self.advance(project).await;
        self.view(project).await
    }

    /// The person's stop: what is read stays, and a later start goes on with the rest.
    pub async fn stop(&self, command_id: String, project: &ProjectId) -> Result<IntakeView> {
        let params = serde_json::json!({ "project": project });
        let ctx = CommandContext::user(command_id, "intake.stop", params);
        self.stop_with(ctx, project).await
    }

    pub async fn stop_for(&self, grant: &Grant) -> Result<IntakeView> {
        Self::plans(grant)?;
        self.stop_with(Self::command(grant, "intake.stop"), &grant.project_id)
            .await
    }

    async fn stop_with(&self, ctx: CommandContext, project: &ProjectId) -> Result<IntakeView> {
        let readers = self.record.stop(ctx, project).await?;
        self.close(readers).await;
        self.view(project).await
    }

    /// The person wants none of it: the project is planned as any other.
    pub async fn skip(&self, command_id: String, project: &ProjectId) -> Result<IntakeView> {
        let params = serde_json::json!({ "project": project });
        let ctx = CommandContext::user(command_id, "intake.skip", params);
        self.skip_with(ctx, project).await
    }

    pub async fn skip_for(&self, grant: &Grant) -> Result<IntakeView> {
        Self::plans(grant)?;
        self.skip_with(Self::command(grant, "intake.skip"), &grant.project_id)
            .await
    }

    async fn skip_with(&self, ctx: CommandContext, project: &ProjectId) -> Result<IntakeView> {
        let planned = self.planned(project).await?;
        let readers = self.record.skip(ctx, project, planned).await?;
        self.close(readers).await;
        self.view(project).await
    }

    /// Readings a stopped daemon left wait for the person to go on.
    pub async fn recover(&self) -> Result<u64> {
        Ok(self.record.recover().await?)
    }

    /// What the reader behind `grant` found. Refused with what to correct, it reports again.
    pub async fn area_report(&self, grant: &Grant, report: AreaReport) -> Result<()> {
        let (Some(thread), GrantKind::Reader) = (&grant.thread_id, grant.kind) else {
            return Err(core_grants::GrantsError::GrantScope.into());
        };
        let Some((project, _, _)) = self.record.reading(thread).await? else {
            return Err(ProjectIntakeError::Invalid(
                "this reading was stopped: end your turn".into(),
            ));
        };
        if report.purpose.trim().is_empty() {
            return Err(ProjectIntakeError::Invalid(
                "purpose: say in a few sentences what the area is for".into(),
            ));
        }
        let size = serde_json::to_string(&report).map_or(0, |text| text.len());
        if size > REPORT_MAX {
            return Err(ProjectIntakeError::Invalid(format!(
                "the report is {size} characters and may be {REPORT_MAX}: keep what matters"
            )));
        }
        let at = (report.flows.iter().flat_map(|flow| &flow.at))
            .chain(report.tables.iter().chain(&report.screens).map(|n| &n.at))
            .chain(report.risks.iter().flat_map(|risk| &risk.examples));
        self.check_places(&project, at).await?;
        Ok(self.record.keep_area_report(thread, &report).await?)
    }

    /// Refuses places that name no file of the project: a model that misremembers a path
    /// would send the person to nothing.
    pub(crate) async fn check_places<'a>(
        &self,
        project: &ProjectId,
        at: impl Iterator<Item = &'a String>,
    ) -> Result<()> {
        let mut paths: Vec<String> = at.map(|place| file_of(place).to_string()).collect();
        paths.sort();
        paths.dedup();
        let Some(present) = self.code.files_present(project, &paths).await? else {
            return Ok(());
        };
        paths.retain(|path| !present.contains(path));
        if paths.is_empty() {
            return Ok(());
        }
        Err(ProjectIntakeError::Invalid(format!(
            "no file of the project: {}. Write each place as path or path:line, from the \
             project's folder",
            paths.join(", ")
        )))
    }

    async fn planner(&self, project: &ProjectId, thread: &ThreadId) -> Result<ThreadId> {
        let found = self.threads.get(thread).await.ok();
        match found {
            Some(found)
                if found.project_id == *project
                    && found.agent_role.as_deref() == Some("planner") =>
            {
                Ok(found.id)
            }
            _ => Err(ProjectIntakeError::Invalid(
                "thread_id: not a Planner's conversation of this project".into(),
            )),
        }
    }

    async fn newest_planner(&self, project: &ProjectId) -> Result<Option<ThreadId>> {
        let listed = self.threads.list(project).await;
        let listed = listed.map_err(|error| ProjectIntakeError::Invalid(error.to_string()))?;
        Ok((listed.into_iter())
            .find(|thread| thread.agent_role.as_deref() == Some("planner"))
            .map(|thread| thread.id))
    }

    /// Gives waiting areas to readers, as many as may run. A failure is logged: the areas
    /// wait, and a start goes on.
    async fn advance(&self, project: &ProjectId) {
        loop {
            match self.record.claim(project, AT_ONCE).await {
                Ok(Some(claimed)) => {
                    let (intake, project) = (self.clone(), project.clone());
                    tokio::spawn(async move { intake.read(project, claimed).await });
                }
                Ok(None) => return,
                Err(error) => {
                    tracing::error!(%project, %error, "intake.claim_failed");
                    return;
                }
            }
        }
    }

    /// One reader from its session to its end, then whoever is next. Boxed: `advance` starts
    /// it and it calls `advance`.
    fn read(
        &self,
        project: ProjectId,
        claimed: Claimed,
    ) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let hold = self.code.hold(&project).await;
            let ended = self.follow(&project, &claimed).await;
            drop(hold);
            self.close(vec![claimed.thread.clone()]).await;
            let settled = match ended {
                Ended::Limit(why) => {
                    match self.record.halt(&project, why).await {
                        Ok(readers) => self.close(readers).await,
                        Err(error) => tracing::error!(%project, %error, "intake.halt_failed"),
                    }
                    return;
                }
                Ended::Itself(reason) => {
                    (self.record.settle(&project, &claimed.thread, reason)).await
                }
            };
            match settled {
                Ok(Settled::More) => self.advance(&project).await,
                Ok(Settled::Last { told, thread }) => self.tell(&project, told, thread).await,
                Ok(Settled::Gone) => {}
                Err(error) => tracing::error!(%project, %error, "intake.settle_failed"),
            }
        })
    }

    async fn follow(&self, project: &ProjectId, claimed: &Claimed) -> Ended {
        let failed = |what: &str, error: String| Ended::Itself(Some(format!("{what}: {error}")));
        let first = match self.first_message(project, claimed).await {
            Ok(text) => text,
            Err(error) => return failed("its area could not be prepared", error.to_string()),
        };
        let (thread, reader) = (&claimed.thread, &claimed.reader);
        let opened = self
            .harness
            .open_reader(thread, reader.model.clone(), reader.effort.clone())
            .await;
        if let Err(error) = opened {
            return failed("its session did not open", error.to_string());
        }
        let asked = "You ended without your report. Call area_report now with what you found.";
        for (at, text) in [first, asked.to_string()].into_iter().enumerate() {
            // Stopped while the session opened, or between two turns.
            let still = self.record.reading(thread).await;
            if !matches!(still, Ok(Some(_))) {
                return Ended::Itself(None);
            }
            let ended = match self.turn(thread, reader, at, text).await {
                Ok(ended) => ended,
                Err(error) => return failed("its turn did not start", error),
            };
            if ended.limit.is_some() {
                let why = ended.failure_reason;
                return Ended::Limit(why.unwrap_or_else(|| "the usage limit is reached".into()));
            }
            if ended.status_kind != "Completed" {
                return Ended::Itself(Some(
                    (ended.failure_reason).unwrap_or_else(|| "its turn was stopped".into()),
                ));
            }
            match self.record.reported(thread).await {
                Ok(false) => continue,
                _ => return Ended::Itself(None),
            }
        }
        Ended::Itself(None)
    }

    async fn first_message(&self, project: &ProjectId, claimed: &Claimed) -> Result<String> {
        let defined = self.code.definitions(project).await?;
        let survey = self.code.survey(project).await?;
        let areas = self.view(project).await?.areas.len();
        let Claimed { number, area, .. } = claimed;
        Ok(prompt::area(*number, areas, area, &defined, &survey))
    }

    /// Sends one message to the reader and waits for its turn to end.
    async fn turn(
        &self,
        thread: &ThreadId,
        reader: &ReaderChoice,
        at: usize,
        prompt: String,
    ) -> Result<Operation, String> {
        let mode = shadows_agent::policy::reader_mode(&reader.harness).unwrap_or_default();
        let sent = SendTurn {
            command_id: format!("intake-{thread}-{at}"),
            prompt,
            attachments: vec![],
            model: reader.model.clone(),
            mode: mode.to_string(),
            effort: reader.effort.clone(),
            focus: None,
            plan: None,
            client_tab: None,
        };
        let operation = self
            .turns
            .send_with_default_effort(thread.clone(), sent, BegunBy::Person)
            .await
            .map_err(|error| error.to_string())?;
        let mut committed = self.storage.watch_committed();
        loop {
            // A failed read proves nothing about the turn: it is looked at again.
            let ended = self.turns.operations(thread).await.ok().and_then(|all| {
                all.into_iter()
                    .find(|op| op.id == operation && op.finished_at.is_some())
            });
            if let Some(ended) = ended {
                return Ok(ended);
            }
            if let Ok(Err(_)) = tokio::time::timeout(RECHECK, committed.changed()).await {
                tokio::time::sleep(RECHECK).await;
            }
        }
    }

    /// Ends the readers' turns and sessions; their grants go with them.
    async fn close(&self, threads: Vec<ThreadId>) {
        for thread in threads {
            if let Err(error) = self.turns.stop_running(&thread).await {
                tracing::warn!(%thread, %error, "intake.stop_failed");
            }
            if let Err(error) = self.harness.release_executor(&thread).await {
                tracing::warn!(%thread, %error, "intake.close_failed");
            }
        }
    }

    /// Wakes the Planner once with what was read. With no conversation to wake, or one that
    /// never ran, the next one to run hears it in its context.
    async fn tell(&self, project: &ProjectId, told: u32, thread: Option<ThreadId>) {
        let areas = match self.view(project).await {
            Ok(view) if view.state == IntakeState::Report => view.areas,
            Ok(_) => return,
            Err(error) => {
                tracing::warn!(%project, %error, "intake.tell_failed");
                return;
            }
        };
        let failed = (areas.iter())
            .filter(|area| area.state == core_intake::ReadingState::Failed)
            .count() as u32;
        let card = IntakeNotice::Read {
            read: areas.len() as u32 - failed,
            failed,
        };
        let id = format!("intake-{project}-{told}");
        self.message(thread, id, prompt::done(&areas), card).await;
    }

    pub(crate) async fn message(
        &self,
        thread: Option<ThreadId>,
        command_id: String,
        prompt: String,
        card: IntakeNotice,
    ) {
        let Some(thread) = thread else { return };
        let operations = self.turns.operations(&thread).await.unwrap_or_default();
        let last = (operations.into_iter())
            .filter_map(|op| op.invocation.map(|i| (op.created_at, i)))
            .max_by(|a, b| a.0.cmp(&b.0));
        let Some((_, last)) = last else {
            tracing::info!(%thread, "intake.planner_never_ran");
            return;
        };
        let turn = SendTurn {
            command_id,
            prompt,
            attachments: vec![],
            model: last.requested_model,
            mode: last.requested_mode,
            effort: last.requested_effort,
            focus: None,
            plan: None,
            client_tab: None,
        };
        let notice = Notice {
            executor: None,
            card: serde_json::to_value(card).unwrap_or_default(),
        };
        if let Err(error) = self.turns.queue_notice(thread, turn, notice).await {
            tracing::warn!(%error, "intake.message_not_queued");
        }
    }
}

/// The path of `path:line` or `path:line-line`.
fn file_of(place: &str) -> &str {
    match place.rsplit_once(':') {
        Some((path, line)) if line.starts_with(|c: char| c.is_ascii_digit()) => path,
        _ => place,
    }
}
