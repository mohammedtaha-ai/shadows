//! One job: a conversation's own work — where its Planner writes instead of the person's files,
//! and what waits there for the person once a turn is over.
//!
//! The session stays in the project's folder and reads there; only its writing moves. Nothing of
//! it reaches the person's files before they take it in, as with any other work.

use core_db::Storage;
use core_harness::Harness;
use core_projects::ProjectId;
use core_threads::{ThreadId, ThreadKind, TurnContext};
use core_workspaces::{
    DirectGrant, DirectRequest, Effective, Facts, FileChange, Held, Judgment, Mode, ModeScope,
    Opened, SetFor, Stricter, WorkOwner, Workspace, WorkspaceChanges, WorkspaceState, Workspaces,
    WorkspacesError,
};

use crate::changes::TOLD;
use crate::handles::Noted;
use crate::model::{OperationId, QuestionId};
use crate::store::{Apart, Given, LastLeft, Left, NoCopy, TurnsStore, Unexplained};
use crate::weight::{Source, Weighed};
use crate::{Turns, TurnsError};

/// How long a permission for one time holds when no turn comes to end it.
const ONCE_AT_MOST: time::Duration = time::Duration::days(1);
/// How many ignored files and folders an agent is told are not in the copy.
const IGNORED_TOLD: usize = 5;

/// Where a noted change is to be written.
pub(crate) enum Place {
    /// The project's folder, by a permission of the person.
    Project,
    /// A copy, and why there when the person had let the agent write in their files.
    Own(Box<Opened>, Option<Apart>),
    /// Nowhere before the person has answered.
    Nowhere(NoCopy),
}

/// One conversation's own work, as its turns reach it.
#[derive(Clone)]
pub struct OwnWork {
    works: Workspaces,
    store: TurnsStore,
    project: ProjectId,
    thread: ThreadId,
    harness: String,
    /// The permissions of the person that end with this turn.
    once: Vec<Given>,
    /// What the turn tells its agent of the work.
    pub(crate) tells: Option<String>,
}

impl Turns {
    fn own_work(&self, thread: &ThreadId, context: &TurnContext) -> OwnWork {
        OwnWork {
            works: self.workspaces.clone(),
            store: self.store.clone(),
            project: context.project_id.clone(),
            thread: thread.clone(),
            harness: context.harness.clone(),
            once: Vec::new(),
            tells: None,
        }
    }

    /// Whether its agent writes apart from the person: one that changes no files itself has
    /// nothing to write, and one with a folder of its own to run in is apart already.
    fn has_own_work(context: &TurnContext) -> bool {
        context.kind == ThreadKind::Planning
            && context.harness != shadows_agent::policy::AYLUL
            && !context.apart
            && context.design_origin.is_none()
    }

    /// The own work a Planner's turn begins with: what the person wrote there by hand is
    /// theirs, and the agent is told where its change stands. Asked once the turn holds the
    /// session, so that no other turn writes there.
    pub(crate) async fn begin_own_work(
        &self,
        thread: &ThreadId,
        context: &TurnContext,
    ) -> Option<OwnWork> {
        if !Self::has_own_work(context) {
            return None;
        }
        let mut own = self.own_work(thread, context);
        // The turn is worth more than the words about an earlier change.
        if let Err(error) = own.begin().await {
            tracing::error!(%error, thread_id = %thread, "planner.own_work_unread");
        }
        Some(own)
    }

    /// Where `thread`'s Planner is to write `paths`, with the work open when it is there.
    pub(crate) async fn place_for(
        &self,
        thread: &ThreadId,
        context: &TurnContext,
        paths: &[String],
    ) -> Result<Place, TurnsError> {
        if !Self::has_own_work(context) {
            return Ok(Place::Project);
        }
        let running = self.handles.noted_for(thread).await.is_some();
        self.own_work(thread, context).place(paths, running).await
    }

    /// The person's click that lets the agent write in their files this once: a permission for
    /// the paths the question named, which the turn that hears the answer ends.
    pub(crate) async fn allow_once(
        &self,
        thread: &ThreadId,
        question: &QuestionId,
    ) -> Result<(), TurnsError> {
        let Some(asked) = self.store.allowed(question).await? else {
            return Ok(());
        };
        let own = self.own_work(thread, &self.store.context(thread).await?);
        let set = own.mode().await?;
        // What the person set for this conversation alone comes back after it.
        let mode = match (set.from, &set.stricter_because) {
            (SetFor::Work, Some(Stricter::Policy { .. })) => Some(Mode::Autonomous),
            (SetFor::Work, Some(Stricter::UnreadableSetting)) => Some(Mode::Isolated),
            (SetFor::Work, None) if set.mode != Mode::Direct => Some(set.mode),
            _ => None,
        };
        let before = set.grant.map(|grant| DirectRequest {
            project_id: grant.project_id,
            owner: grant.owner,
            agent: grant.agent,
            paths: grant.paths,
            ends_at: grant.ends_at,
        });
        let end = time::OffsetDateTime::now_utc() + ONCE_AT_MOST;
        let request = DirectRequest {
            project_id: own.project.clone(),
            owner: own.owner(),
            agent: Harness::label(&own.harness).into(),
            paths: asked.paths.iter().map(|path| literal(path)).collect(),
            ends_at: Some(Storage::format_time(end)),
        };
        let command = format!("once-{question}");
        let grant = self.workspaces.grant_direct(command, request).await?.id;
        let given = Given {
            grant,
            before,
            mode,
        };
        self.store.record_given(thread, question, given).await
    }

    /// The turns a stopped daemon left: what lies in their conversations' own works is the
    /// agent's, and waits for the person as after any turn. Run at every start, once the works
    /// are settled.
    pub async fn settle_interrupted(&self, operations: &[OperationId]) {
        for operation in operations {
            if let Err(error) = self.settle_interrupted_one(operation).await {
                tracing::warn!(%operation, %error, "recovery.own_work_left");
            }
        }
    }

    async fn settle_interrupted_one(&self, operation: &OperationId) -> Result<(), TurnsError> {
        let Some(thread) = self.store.get_operation(operation).await?.thread_id else {
            return Ok(());
        };
        let thread = ThreadId::from_recorded(thread);
        let context = self.store.context(&thread).await?;
        if Self::has_own_work(&context) {
            let mut own = self.own_work(&thread, &context);
            own.once = own.still_given().await?;
            own.settle(operation, &Noted::default()).await;
        }
        Ok(())
    }
}

/// `path` as a pattern that names it alone: a page's folder may be called `[id]`.
fn literal(path: &str) -> String {
    let one = |letter: char| match letter {
        '*' | '?' | '[' | ']' | '{' | '}' => format!("[{letter}]"),
        letter => letter.to_string(),
    };
    path.chars().map(one).collect()
}

impl OwnWork {
    pub(crate) fn owner_of(thread: &ThreadId) -> WorkOwner {
        WorkOwner::Thread {
            thread_id: thread.as_str().to_string(),
        }
    }

    fn owner(&self) -> WorkOwner {
        Self::owner_of(&self.thread)
    }

    /// The names a permission of the person may give this agent: the page sends the one it shows.
    fn names(&self) -> [&str; 3] {
        [&self.harness, Harness::label(&self.harness), "Planner"]
    }

    async fn mode(&self) -> Result<Effective, TurnsError> {
        let (owner, names) = (self.owner(), self.names());
        let work = Some((&owner, &names[..]));
        Ok(self.works.mode_for(&self.project, None, work).await?)
    }

    /// Whether a permission of the person covers every one of `paths`. A mode has one only where
    /// it is Direct and the permission holds now.
    fn admits(permission: Option<&DirectGrant>, paths: &[String]) -> bool {
        permission.is_some_and(|grant| paths.iter().all(|path| grant.admits(path)))
    }

    /// The work that still goes on.
    async fn live(&self) -> Result<Option<Workspace>, TurnsError> {
        let found = self.works.find(&self.owner()).await?;
        Ok(found.filter(|work| work.state.live()))
    }

    async fn begin(&mut self) -> Result<(), TurnsError> {
        self.once = self.still_given().await?;
        let Some(work) = self.works.find(&self.owner()).await? else {
            return Ok(());
        };
        let taken_over = work.taken_over_at.is_some();
        if !taken_over && matches!(work.state, WorkspaceState::Open | WorkspaceState::Ready) {
            self.works.keep_person_work(&work.id).await?;
        }
        let last = self.store.last_left(&self.thread).await?;
        let last = last.filter(|last| *last.work() == work.id);
        self.tells = Self::told(&work, last.as_ref());
        Ok(())
    }

    /// Where the agent's change stands, as its next turn says it. What became of a change that
    /// is over is said once.
    fn told(work: &Workspace, last: Option<&LastLeft>) -> Option<String> {
        let files = last.map(|last| last.files(TOLD));
        let files = files.as_deref().unwrap_or("files in a copy of the project");
        let folder = &work.folder;
        let said = match Self::became(work) {
            Some(state) if last.is_none_or(|last| last.heard(state)) => return None,
            Some(WorkspaceState::Applied) => {
                format!("The person took your change of {files} into their files.")
            }
            Some(WorkspaceState::Undone) => format!(
                "The person took your change of {files} back out of their files: they are as \
                 they were before it."
            ),
            Some(_) => format!(
                "The person did not take your change of {files}: their files are as they were."
            ),
            None if work.taken_over_at.is_some() => format!(
                "The person has taken over your change of {files}, in `{folder}`. Leave it to \
                 them unless they ask you to go on."
            ),
            None => format!(
                "Your change of {files} is not in the person's files yet: it waits for them in \
                 `{folder}`. Read those files there, because the project's folder has them as \
                 they were. Call project_change_note before you change more."
            ),
        };
        let both = Self::both_versions(work).unwrap_or_default();
        Some(format!("[Shadows] {said}{both}"))
    }

    /// The state of a work that is over; a deleted one is as it was before.
    fn became(work: &Workspace) -> Option<WorkspaceState> {
        match work.state {
            state if state.live() => None,
            WorkspaceState::Deleted if work.in_branch() => Some(WorkspaceState::Applied),
            state => Some(state),
        }
    }

    /// The turn told its agent of the work: what is over is not said again.
    pub(crate) async fn heard(&self) {
        let heard = async {
            let Some(work) = self.works.find(&self.owner()).await? else {
                return Ok::<_, TurnsError>(());
            };
            let last = self.store.last_left(&self.thread).await?;
            if let (Some(state), Some(last)) = (Self::became(&work), last)
                && *last.work() == work.id
            {
                self.store.mark_heard(&self.thread, last, state).await?;
            }
            Ok(())
        };
        if let Err(error) = heard.await {
            // It is told again by the next turn, which is better than never.
            tracing::error!(%error, thread_id = %self.thread, "planner.own_work_told_failed");
        }
    }

    /// What an agent has to settle where the work holds the person's version beside its own.
    pub(crate) fn both_versions(work: &Workspace) -> Option<String> {
        let brought = work.brought_in.as_ref().filter(|b| !b.settled)?;
        let mut told = String::from(
            " The person's branch changed the same lines meanwhile, so their version was brought \
             into that folder. The paths here start at the top of the repository.",
        );
        if !brought.both.is_empty() {
            told.push_str(&format!(
                " These files hold both, yours from `<<<<<<<` to `=======` and theirs from there \
                 to `>>>>>>>`: {}. Write each so that what both wanted holds and no mark is left.",
                brought.both.join(", ")
            ));
        }
        if !brought.taken.is_empty() {
            told.push_str(&format!(
                " These are as the person has them, or gone where they removed them: {}. Read \
                 your version of one with `git show {}:<path>` and bring over what still matters.",
                brought.taken.join(", "),
                brought.own
            ));
        }
        Some(told)
    }

    async fn place(&self, paths: &[String], running: bool) -> Result<Place, TurnsError> {
        let set = self.mode().await?;
        if Self::admits(set.grant.as_ref(), paths) {
            return Ok(Place::Project);
        }
        let left_out = match self.works.cannot_carry(&self.project, paths).await {
            Ok(left_out) => left_out,
            Err(WorkspacesError::NotGit) => return Ok(Place::Nowhere(NoCopy::NotGit)),
            Err(WorkspacesError::NoCommit) => return Ok(Place::Nowhere(NoCopy::NoCommit)),
            Err(error) => return Err(error.into()),
        };
        if !left_out.unsaved.is_empty() {
            let files = left_out.unsaved;
            return Ok(Place::Nowhere(NoCopy::Unsaved { files }));
        }
        if !left_out.ignored.is_empty() {
            let files = left_out.ignored;
            return Ok(Place::Nowhere(NoCopy::Ignored { files }));
        }
        // Only a turn's end puts what is written there before the person. What a command wrote
        // after it would lie in the copy unseen, or be taken for the person's own.
        if !running {
            return Err(TurnsError::InvalidCommand(
                "no turn of this conversation is running: write nothing now, and note the change \
                 again in its next turn"
                    .into(),
            ));
        }
        if let Some(work) = self.live().await? {
            self.go_on(&work).await?;
        }
        let opened = self.works.open(&self.project, &self.owner(), &[]).await?;
        Ok(Place::Own(Box::new(opened), Self::apart(&set)))
    }

    /// Goes on in a work that waited: its result waits no more, and the person's branch is in it
    /// when both changed the same lines.
    async fn go_on(&self, work: &Workspace) -> Result<(), TurnsError> {
        if work.state == WorkspaceState::Applying {
            return Err(TurnsError::InvalidCommand(
                "your earlier change goes into the person's files at this moment; note this one \
                 again"
                    .into(),
            ));
        }
        if work.taken_over_at.is_some() {
            self.works.keep_person_work(&work.id).await?;
        }
        if work.state == WorkspaceState::Ready {
            // What this turn has written there already is the agent's.
            let agent = Harness::label(&self.harness);
            self.works.keep_agent_work(&work.id, agent).await?;
            let command = format!("goes-on-{}", OperationId::generate());
            self.works.send_back(command, &work.id).await?;
        }
        Ok(())
    }

    /// When a turn settles: what its agent left in the conversation's own work is committed
    /// under its name, weighed and put before the person. A failure is logged; the turn's ending
    /// stands, and the files stay where they are.
    pub(crate) async fn settle(&self, operation: &OperationId, noted: &Noted) {
        if let Err(error) = self.settled(operation).await {
            tracing::error!(%error, thread_id = %self.thread, "planner.own_work_not_settled");
        }
        if let Err(error) = self.end_permissions(operation, noted).await {
            tracing::error!(%error, thread_id = %self.thread, "planner.permission_not_ended");
        }
    }

    async fn settled(&self, operation: &OperationId) -> Result<(), TurnsError> {
        // One the person has taken over is theirs to finish.
        let work = self.live().await?;
        let Some(work) = work.filter(|work| work.taken_over_at.is_none()) else {
            return Ok(());
        };
        let agent = Harness::label(&self.harness);
        self.works.keep_agent_work(&work.id, agent).await?;
        let changes = self.works.changes(&work.id).await?;
        let Some(tip) = Self::tip(&work, &changes) else {
            return self.drop_empty(&work, operation).await;
        };
        if work.state == WorkspaceState::Ready && work.result.as_ref() == Some(&tip) {
            return Ok(());
        }
        let (result, unsettled) = match self.works.send_ready(&work.id, &tip).await {
            Ok(_) => (Some(tip), Vec::new()),
            Err(WorkspacesError::ConflictMarkers { files, .. }) => (None, files),
            Err(WorkspacesError::EmptyResult) => return self.drop_empty(&work, operation).await,
            Err(error) => return Err(error.into()),
        };
        if result.is_some() {
            self.ask_policy(&work, &changes).await?;
        }
        let shown = |path: &String| Source::shown(&work.prefix, path);
        let files = changes.files.iter().map(|one| &one.file);
        let gone = files.clone().filter(|f| f.change == FileChange::Deleted);
        let gone = gone.map(|file| shown(&file.path)).collect();
        let paths: Vec<String> = files.map(|file| shown(&file.path)).collect();
        let changed = paths.iter().map(|path| (path.clone(), true)).collect();
        let weighed = Weighed::look(&Source::own(&self.works, &work, gone), changed).await;
        let left = Left {
            work: work.id.clone(),
            weight: weighed.of(&paths),
            paths,
            result,
            unsettled: unsettled.iter().map(shown).collect(),
        };
        self.store.record_left(&self.thread, operation, left).await
    }

    /// The last commit of the work; none when it holds nothing of its agent or the person.
    fn tip(work: &Workspace, changes: &WorkspaceChanges) -> Option<String> {
        let last = &changes.commits.last()?.commit;
        Some(match &work.brought_in {
            Some(brought) if brought.own == *last => brought.commit.clone(),
            _ => last.clone(),
        })
    }

    /// A work that holds nothing goes: the next change starts from the person's files as they
    /// are then. One that holds what Git ignores stays, so that nothing is lost.
    async fn drop_empty(
        &self,
        work: &Workspace,
        operation: &OperationId,
    ) -> Result<(), TurnsError> {
        let command = format!("empty-{operation}");
        match self.works.delete(command, &work.id, false).await {
            Ok(_) | Err(WorkspacesError::NotKept { .. }) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// The person's policy may take results in by itself. A conversation's change has no check
    /// to run, so it always waits, and the work says which rule holds it: also where the policy
    /// is missing or unfinished, which leaves nothing of what they chose but the waiting.
    async fn ask_policy(
        &self,
        work: &Workspace,
        changes: &WorkspaceChanges,
    ) -> Result<(), TurnsError> {
        let mut chosen = self.mode().await?;
        if chosen.stricter_because == Some(Stricter::NoPermission) {
            // The permission for this conversation is over: what the project does counts again.
            chosen = self.works.mode_for(&self.project, None, None).await?;
        }
        if let Some(Stricter::Policy { rule }) = chosen.stricter_because {
            return Ok(self.works.hold(&work.id, Held::Policy { rule }).await?);
        }
        if chosen.mode != Mode::Autonomous {
            return Ok(());
        }
        let files = || changes.files.iter().map(|one| &one.file);
        let count = |lines: Option<u32>| lines.unwrap_or_default();
        let facts = Facts {
            files: files().map(|file| file.path.clone()).collect(),
            lines: files().fold(0, |sum: u32, file| {
                sum.saturating_add(count(file.added))
                    .saturating_add(count(file.removed))
            }),
            binaries: (files().filter(|file| file.added.is_none()))
                .map(|file| file.path.clone())
                .collect(),
            ..Facts::default()
        };
        let reason = match self.works.judge(&self.project, &facts).await? {
            Judgment::Waits { reason } => reason,
            // No policy speaks for what nothing checked.
            Judgment::Allowed => Held::NoChecks,
        };
        Ok(self.works.hold(&work.id, reason).await?)
    }

    /// The permissions for one time that nobody has ended.
    async fn still_given(&self) -> Result<Vec<Given>, TurnsError> {
        let mut given = self.store.given_once(&self.thread).await?;
        if !given.is_empty() {
            let live = self.works.grants(&self.project).await?;
            given.retain(|once| live.iter().any(|grant| grant.id == once.grant));
        }
        Ok(given)
    }

    /// Says on its card that a noted change was written without a permission, when the person
    /// ended it meanwhile; and ends those that were for this once.
    async fn end_permissions(
        &self,
        operation: &OperationId,
        noted: &Noted,
    ) -> Result<(), TurnsError> {
        let noted: Vec<String> = match noted.lock() {
            Ok(noted) => noted.iter().cloned().collect(),
            Err(_) => Vec::new(),
        };
        if !noted.is_empty() && !Self::admits(self.mode().await?.grant.as_ref(), &noted) {
            (self.store.permission_over(&self.thread, operation)).await?;
        }
        if self.once.is_empty() {
            return Ok(());
        }
        let live = self.works.grants(&self.project).await?;
        for once in &self.once {
            let holds = live.iter().any(|grant| grant.id == once.grant);
            // The person's own permission comes back; one whose time has passed does not.
            if let Some(before) = once.before.clone().filter(|_| holds) {
                let command = format!("after-once-{}", once.grant);
                if self.works.grant_direct(command, before).await.is_ok() {
                    continue;
                }
            }
            if holds {
                let command = format!("once-over-{}", once.grant);
                self.works.withdraw(command, &once.grant).await?;
            }
            // Giving it chose the person's own files for this conversation; that ends with it,
            // unless they have chosen for it anew.
            let now = self.mode().await?;
            if now.from == SetFor::Work && now.stricter_because == Some(Stricter::NoPermission) {
                let command = format!("mode-after-once-{}", once.grant);
                let scope = ModeScope::Work {
                    project_id: self.project.clone(),
                    owner: self.owner(),
                };
                self.works.set_mode(command, scope, once.mode).await?;
            }
        }
        Ok(())
    }

    /// Why a change goes to a copy where the person had chosen otherwise; none where a copy is
    /// what they chose.
    fn apart(set: &Effective) -> Option<Apart> {
        match (&set.stricter_because, &set.grant) {
            (Some(Stricter::NoPermission), _) => Some(Apart::PermissionEnded),
            (Some(Stricter::UnreadableSetting), _) => Some(Apart::UnreadableSetting),
            (_, Some(_)) => Some(Apart::OtherFiles),
            _ => None,
        }
    }

    /// What an agent is told of the copy it is to write in.
    pub(crate) fn how_to_write(opened: &Opened) -> String {
        let mut told = format!(
            "Write in `{}`, not in the project's folder: each path is the same below it. When \
             your turn ends, the person sees the change and takes it into their files with one \
             press.",
            opened.workspace.folder
        );
        if !opened.unseen.is_empty() {
            told.push_str(&format!(
                " It does not have what the person has not committed: {}.",
                Unexplained::named(&opened.unseen, 0, TOLD)
            ));
        }
        if !opened.missing.is_empty() {
            told.push_str(&format!(
                " Nor does it have what Git ignores: {}.",
                Unexplained::named(&opened.missing, 0, IGNORED_TOLD)
            ));
        }
        told.push_str(&Self::both_versions(&opened.workspace).unwrap_or_default());
        told
    }
}
