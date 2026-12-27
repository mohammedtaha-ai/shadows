//! One job: the folder an attempt works in, and what is kept there when somebody stops writing.
//!
//! An attempt without a workspace works in the project's own folder. One that has a workspace
//! never falls back to that folder: what cannot be found or opened is an error that says so.
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::git::Git;
use crate::scope::Scope;
use crate::start::Checked;
use crate::{Attempt, AttemptState, Runs, RunsError};
use core_db::Storage;
use core_grants::{Grant, GrantKind};
use core_harness::Harness;
use core_plans::{Plan, TaskContent, WorkflowId};
use core_projects::ProjectId;
use core_workspaces::{
    AgentRole, BroughtIn, DirectGrant, Effective, Mode, PreparedId, Preparing, SetFor, WorkOwner,
    Workspace, WorkspaceId, WorkspaceState, WorkspacesError,
};

/// How often keeping an agent's work is tried: a Git process that was just ended may still hold
/// the index.
const KEEP_TRIES: u32 = 4;

/// The longest an agent works on after the person changed its permission or it wrote beside it.
const PERMISSION_READ: Duration = Duration::from_secs(5);

/// How many of the paths missing from its folder an agent is told by name.
const ABSENT_NAMED: usize = 20;

/// How an executor commits in a folder of its own, as `COMMIT` says it for the project's.
const COMMIT_APART: &str = "You work in a folder of your own, a Git worktree on a branch of its \
    own. The person and the other agents work in other folders: never read or change those, and \
    never switch, rename, merge or push a branch. code_where, code_outline, code_lsp, \
    environment_run and the code part of task_question serve the project's own folder and answer \
    nothing here: search and run commands in your folder with your own tools and shell. Only the \
    files are separate; ports, databases and services are shared, so run only the checks your \
    task says you may run, and report one that could not run as not run, never as passed. When \
    the work is done, commit it: only files \
    inside the task's writes, never a binary or an installer; stage each file by its exact path \
    with `git --literal-pathspecs add -- <path>`, then `git commit -m \"<message>\"`. If Git says \
    a lock already exists, retry the same command after 1, 2 and 4 seconds and never delete the \
    lock. If you cannot commit, leave your changes in place and end with a final message: the \
    failed Git step and why. Leave nothing uncommitted: delete what you made that is not the \
    task's work, and put a file outside the writes back by editing it, never with \
    `git checkout -- <path>`. Then call task_report with the sha of the last commit on your \
    branch, an honest report of what you did, ran and found, and not_verified, a list of what \
    you did not verify, empty when nothing.";

/// Where a Start works, decided before its attempt is written.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub(crate) mode: Mode,
    /// What the mode was set for.
    pub(crate) from: Option<SetFor>,
    /// The folder of its own; none in the project's folder.
    pub(crate) workspace: Option<Workspace>,
    /// The person's uncommitted files inside the task's writes, which the agent will not see.
    pub(crate) unseen: Vec<String>,
    /// What the person's folder holds and Git did not bring: ignored files, submodules.
    pub(crate) absent: Vec<String>,
    /// The folder stayed on the older commit it was made from.
    pub(crate) older_base: bool,
    /// What the person's permission allows in the project's folder, when it is not everything.
    pub(crate) allowed: Vec<String>,
}

/// The files a check judges.
#[derive(Debug, Clone)]
pub(crate) struct Ground {
    pub(crate) folder: PathBuf,
    /// The project's own folder, which the person and every attempt without a folder of its
    /// own write in too.
    pub(crate) shared: bool,
}

impl Place {
    /// What the first turn is told of the folder it opens in, whose HEAD is `head`.
    pub(crate) fn told(&self, head: Option<&str>) -> Vec<String> {
        let mut told = Vec::new();
        if !self.allowed.is_empty() {
            told.push(format!(
                "In the project's own folder the person lets you write only here: {}. A commit \
                 that holds anything else is refused.",
                self.allowed.join(", ")
            ));
        }
        let Some(work) = &self.workspace else {
            return told;
        };
        if head != Some(work.base.as_str()) {
            told.push(format!(
                "Earlier work on this task is already committed on your branch, some of it \
                 perhaps by the person. Read it first with `git log -p {}..HEAD`; keep what is \
                 right, fix or remove the rest.",
                work.base
            ));
        }
        told.extend(work.brought_in.as_ref().and_then(Self::both_versions));
        if self.older_base {
            told.push(
                "Your folder was made from an older commit than the project is at now. Name in \
                 your report anything you miss in it."
                    .into(),
            );
        }
        if !self.unseen.is_empty() {
            told.push(format!(
                "The person has uncommitted changes to these files in their own folder, which \
                 you do not see: {}. Say so in your report if they matter to the task.",
                self.unseen.join(", ")
            ));
        }
        if !self.absent.is_empty() {
            let named = self.absent.iter().take(ABSENT_NAMED).cloned();
            let mut named = named.collect::<Vec<_>>().join(", ");
            if self.absent.len() > ABSENT_NAMED {
                named.push_str(&format!(", and {} more", self.absent.len() - ABSENT_NAMED));
            }
            told.push(format!(
                "Git ignores these, or keeps them as submodules, so they are not in your folder: \
                 {named}. Install what your checks need; report a missing secret, never make one \
                 up."
            ));
        }
        told
    }

    /// What an agent has to settle in a folder that got the person's version beside its own.
    pub(crate) fn both_versions(brought: &BroughtIn) -> Option<String> {
        if brought.settled {
            return None;
        }
        let mut told = String::from(
            "The person's branch changed the same lines as the work in your folder, so Shadows \
             brought their version into it. The paths here start at the top of the repository.",
        );
        if !brought.both.is_empty() {
            told.push_str(&format!(
                " These files hold both versions between Git's marks, yours from `<<<<<<<` to \
                 `=======` and the person's from there to `>>>>>>>`: {}. Write each so that what \
                 both wanted holds and no mark is left; a commit with one left is refused.",
                brought.both.join(", ")
            ));
        }
        if !brought.taken.is_empty() {
            told.push_str(&format!(
                " Git cannot mark these, so they are now as the person has them, or gone where \
                 they removed them: {}. Your version of one is not in the folder any more: read \
                 it with `git show {}:<path>` and bring over what still matters.",
                brought.taken.join(", "),
                brought.own
            ));
        }
        Some(told)
    }
}

impl Runs {
    // The Windows sandbox cannot safely be given write access to the
    // repository's shared Git directory just to update one linked index.
    pub(crate) fn hosted_commit(attempt: &Attempt) -> bool {
        cfg!(windows) && !Self::shares(attempt) && attempt.harness == "codex"
    }

    /// How the executor of `attempt` commits, as every one of its turns says it.
    pub(crate) fn how_to_commit(attempt: &Attempt) -> &'static str {
        if Self::hosted_commit(attempt) {
            return "Your folder is an isolated Git worktree. Never read or edit other folders, \
                switch branches, stage, commit, merge or push. Use your own shell in this folder, \
                not code_where, code_outline, code_lsp, environment_run or task_question for code. \
                Ports, databases and services are shared. Run only authorized checks. Leave only \
                the task's writes, no binaries or installers. When done, leave your edits UNCOMMITTED \
                and call task_report with the literal string 'workspace' as commit. Shadows saves \
                and verifies the commit for you. Report honestly what you did and ran, with \
                not_verified listing skipped checks or [] if none.";
        }
        match Self::shares(attempt) {
            true => crate::COMMIT,
            false => COMMIT_APART,
        }
    }

    pub(crate) fn owner(workflow: &WorkflowId, version: i64, task: u32) -> WorkOwner {
        WorkOwner::Task {
            workflow_id: workflow.as_str().to_string(),
            version,
            task,
        }
    }

    /// The mode a Start of `task` works in now, with the executor chosen for it.
    pub(crate) async fn mode_of(&self, plan: &Plan, task: u32) -> Result<Effective, RunsError> {
        let owner = Self::owner(&plan.id, plan.version, task);
        let role = Some(AgentRole::Executor);
        let works = &self.inner.workspaces;
        let chosen = self.inner.store.executor_choice(&plan.id, task).await?;
        let names = chosen.as_ref().map(|one| Self::names(&one.harness));
        let names = names.as_ref().map_or(&[][..], |names| &names[..]);
        let work = Some((&owner, names));
        Ok(works.mode_for(&plan.project_id, role, work).await?)
    }

    /// The names a permission of the person may give the agent of `harness`: the page sends the
    /// one it shows.
    fn names(harness: &str) -> [&str; 2] {
        [harness, Harness::label(harness)]
    }

    /// The folder `attempt` works in: its own, which must still be there, or the project's.
    pub(crate) async fn folder_of(&self, attempt: &Attempt) -> Result<PathBuf, RunsError> {
        let folder = self.ran_in(attempt).await?;
        if attempt.workspace_id.is_some() && !folder.is_dir() {
            let gone = folder.display().to_string();
            return Err(WorkspacesError::FolderGone(gone).into());
        }
        Ok(folder)
    }

    /// The Git of `folder`, a checkout of `project`, where it looks at files or writes them.
    /// Refused while the folder's own settings name programs the person has not accepted, for
    /// Git would start them.
    pub(crate) async fn git_on(
        &self,
        project: &ProjectId,
        folder: &Path,
    ) -> Result<Git, RunsError> {
        self.inner.workspaces.git_may_run(project, folder).await?;
        Ok(Git::at(folder))
    }

    /// The folder `attempt` ran in, whether or not it is still there.
    pub(crate) async fn ran_in(&self, attempt: &Attempt) -> Result<PathBuf, RunsError> {
        match &attempt.workspace_id {
            Some(id) => Ok(self.inner.workspaces.get(id).await?.folder.into()),
            None => self.folder(&attempt.project_id).await,
        }
    }

    /// The commit the next turn after `attempt` starts from. What the person wrote in its own
    /// folder since the agent stopped is committed as theirs first. Refused once the person's
    /// permission to write in theirs has ended.
    pub(crate) async fn head_after(&self, attempt: &Attempt) -> Result<Option<String>, RunsError> {
        self.grant_of(attempt).await?;
        self.keep_person(attempt).await?;
        Ok(Git::at(&self.folder_of(attempt).await?).head().await)
    }

    /// Commits as the person's what they wrote in the folder of `attempt`, before its agent
    /// writes there again. In the project's folder nothing is done.
    pub(crate) async fn keep_person(&self, attempt: &Attempt) -> Result<(), RunsError> {
        let Some(id) = &attempt.workspace_id else {
            return Ok(());
        };
        match self.inner.workspaces.keep_person_work(id).await {
            Ok(_) | Err(WorkspacesError::WrongState { .. }) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// The agent of `attempt` stopped writing: what it left in its own folder is committed there
    /// under its name. In the project's folder nothing is done. A failure loses nothing, since
    /// the files stay where they are.
    pub(crate) async fn keep_left(&self, attempt: &Attempt) {
        let Some(id) = &attempt.workspace_id else {
            return;
        };
        let agent = Harness::label(&attempt.harness);
        for tried in 1..=KEEP_TRIES {
            match self.inner.workspaces.keep_agent_work(id, agent).await {
                // A work that is over takes nothing more: what it left is in its folder.
                Ok(_) | Err(WorkspacesError::WrongState { .. }) => return,
                Err(WorkspacesError::Git(error)) if tried < KEEP_TRIES => {
                    tracing::info!(attempt = %attempt.id, %error, "runs.keep_again");
                    tokio::time::sleep(Duration::from_millis(250 << tried)).await;
                }
                Err(error) => {
                    tracing::error!(attempt = %attempt.id, %error, "runs.keep_failed");
                    return;
                }
            }
        }
    }

    /// Every file a work changed in its own folder so far, committed or not, by its path in the
    /// project.
    pub(crate) async fn kept_files(&self, id: &WorkspaceId) -> Result<Vec<String>, RunsError> {
        let works = &self.inner.workspaces;
        let (work, changes) = (works.get(id).await?, works.changes(id).await?);
        let committed = changes.files.into_iter().map(|one| one.file.path);
        let named = committed.chain(changes.uncommitted).map(|path| {
            path.strip_prefix(&work.prefix)
                .map_or(path.clone(), str::to_string)
        });
        let mut files: Vec<String> = named.collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Frees the scope of an attempt with a folder of its own, once its session is closed: what
    /// it left is on its branch, and an accepted result is sent on.
    pub(crate) async fn free_apart(&self, attempt: &Attempt) -> Result<(), RunsError> {
        self.keep_left(attempt).await;
        if attempt.state == AttemptState::Committed
            && let Err(error) = self.send_result(attempt).await
        {
            // The Start that needs it, and the next daemon, send it again.
            tracing::error!(attempt = %attempt.id, %error, "runs.result_not_sent");
        }
        self.inner.store.release(&attempt.id).await
    }

    /// The commit of an attempt whose task is done becomes the waiting result of its folder.
    /// One that is not done, was sent already, or is in the person's hands changes nothing:
    /// they say themselves when it is ready.
    pub(crate) async fn send_result(&self, attempt: &Attempt) -> Result<(), RunsError> {
        let (Some(id), Some(commit)) = (&attempt.workspace_id, &attempt.commit) else {
            return Ok(());
        };
        let task = (&attempt.workflow_id, attempt.version, attempt.task);
        let mark = self.inner.store.mark(task.0, task.1, task.2).await?;
        if !mark.is_some_and(|mark| mark.done) {
            return Ok(());
        }
        let works = &self.inner.workspaces;
        let work = works.get(id).await?;
        if work.state == WorkspaceState::Open && work.taken_over_at.is_none() {
            works.send_ready(id, commit).await?;
            self.ask_policy(attempt);
        }
        Ok(())
    }

    /// `task` was marked done: the result in its own folder is sent on, and a permission to write
    /// in the person's folder ends with the work it was given for. While an attempt still holds
    /// its scope its result waits until that is freed, and the work says so, as it says why a
    /// result could not be sent.
    pub(crate) async fn work_accepted(&self, workflow: &WorkflowId, version: i64, task: u32) {
        let accepted = async {
            let store = &self.inner.store;
            if let Some(accepted) = store.accepted_in(workflow, task).await? {
                let sent = match store.awaiting(workflow, version, task).await? {
                    None => self.send_result(&accepted).await.map_err(|e| e.to_string()),
                    Some(_) => Err("its agent has not ended yet; the result comes then".into()),
                };
                if let (Err(why), Some(id)) = (sent, &accepted.workspace_id) {
                    // The Start that needs the result, and the next daemon, send it as well.
                    tracing::warn!(%workflow, task, %why, "runs.result_not_sent");
                    match self.inner.workspaces.not_sent(id, why).await {
                        // It is waiting, or was taken away, by now.
                        Ok(()) | Err(WorkspacesError::WrongState { .. }) => {}
                        Err(error) => return Err(error.into()),
                    }
                }
            }
            let owner = Self::owner(workflow, version, task);
            Ok::<(), RunsError>(self.inner.workspaces.work_ended(&owner).await?)
        };
        if let Err(error) = accepted.await {
            // The mark stands; the Start that needs the result, and the next daemon, send it.
            tracing::error!(%workflow, task, %error, "runs.result_not_sent");
        }
    }

    /// `task` is not done after all: its waiting result is taken back and its folder is open
    /// for more. A result the person made themselves stays: ready and done are two words.
    pub(crate) async fn take_back_result(
        &self,
        command: &str,
        plan: &Plan,
        task: u32,
    ) -> Result<(), RunsError> {
        let (works, owner) = (
            &self.inner.workspaces,
            Self::owner(&plan.id, plan.version, task),
        );
        if let Some(work) = works.find(&owner).await?
            && work.state == WorkspaceState::Ready
            && work.made_ready.is_none()
        {
            works.take_back(format!("{command}:work"), &work.id).await?;
        }
        Ok(())
    }

    /// Where the checks a divided task kept run: the project's folder while all its parts left
    /// is there, else what they left combined with it, aside, which the caller discards. The
    /// task's own folder is another thing: an agent may have worked there before it was divided.
    pub(crate) async fn closing_ground(
        &self,
        plan: &Plan,
        task: u32,
    ) -> Result<(Ground, Option<PreparedId>), RunsError> {
        let parts = self.needed_works(plan, task).await?.into_iter();
        let waiting: Vec<WorkspaceId> = parts
            .filter(|(_, work)| !Self::applied(work))
            .map(|(_, work)| work.id)
            .collect();
        if waiting.is_empty() {
            return Ok((self.ground_of_project(&plan.project_id).await?, None));
        }
        let works = &self.inner.workspaces;
        let id = match works.prepare(&plan.project_id, &waiting).await? {
            Preparing::Ready { prepared } => prepared.id,
            Preparing::Conflict { work, files } => {
                return Err(WorkspacesError::BaseConflict { work, files }.into());
            }
        };
        let ground = async {
            let folder = works.prepared_folder(&id).await?;
            self.ground_at(&plan.project_id, &folder).await
        };
        match ground.await {
            Ok(ground) => Ok((ground, Some(id))),
            Err(error) => {
                works.discard(&id).await?;
                Err(error)
            }
        }
    }

    /// The works that hold what the tasks `task` needs were accepted for, each with its task. A
    /// need whose commit was made in the project's own folder is there already. What the person
    /// made ready themselves stands before what an agent committed.
    pub(crate) async fn needed_works(
        &self,
        plan: &Plan,
        task: u32,
    ) -> Result<Vec<(u32, Workspace)>, RunsError> {
        let mut needed = Vec::new();
        for (workflow, task) in Self::needed_tasks(plan, task) {
            let last = self.inner.store.last_ended(&workflow, task).await?;
            if let Some(id) = last.and_then(|last| last.workspace_id) {
                let work = self.inner.workspaces.get(&id).await?;
                if work.made_ready.is_some() {
                    needed.push((task, work));
                    continue;
                }
            }
            let accepted = self.inner.store.accepted_in(&workflow, task).await?;
            if let Some(accepted) = accepted
                && let Some(id) = &accepted.workspace_id
            {
                self.send_result(&accepted).await?;
                needed.push((task, self.inner.workspaces.get(id).await?));
            }
        }
        Ok(needed)
    }

    /// The works a Start of `task` stands on: the results of the tasks it needs, the result an
    /// earlier version of the task left waiting, and the waiting results whose writes may meet
    /// its own, since building beside those would end in a conflict.
    pub(crate) async fn stands_on(
        &self,
        plan: &Plan,
        content: &TaskContent,
    ) -> Result<Vec<WorkspaceId>, RunsError> {
        let (store, works) = (&self.inner.store, &self.inner.workspaces);
        let owner = Self::owner(&plan.id, plan.version, content.number);
        let needed = self.needed_works(plan, content.number).await?;
        let taken_out = |work: &Workspace| {
            matches!(
                work.state,
                WorkspaceState::Rejected | WorkspaceState::Undone
            )
        };
        let works_out: Vec<_> = (needed.iter())
            .filter(|(_, work)| taken_out(work))
            .map(|(_, work)| work.id.clone())
            .collect();
        if !works_out.is_empty() {
            return Err(WorkspacesError::TakenOut { works: works_out }.into());
        }
        let mut stands_on: Vec<WorkspaceId> = needed.into_iter().map(|(_, work)| work.id).collect();
        let mut waiting: Vec<WorkspaceId> = Vec::new();
        if let Some(earlier) = store.accepted_in(&plan.id, content.number).await? {
            waiting.extend(earlier.workspace_id);
        }
        for (id, writes) in store.apart(&plan.project_id).await? {
            if Scope::may_overlap(&content.writes, &writes) {
                waiting.push(id);
            }
        }
        for id in waiting {
            if stands_on.contains(&id) {
                continue;
            }
            let work = works.get(&id).await?;
            if work.state == WorkspaceState::Ready && work.owner != owner {
                stands_on.push(id);
            }
        }
        Ok(stands_on)
    }

    /// Where the Start that `checked` allows works. A folder of its own is opened here, and
    /// nothing else takes its place when it cannot be.
    pub(crate) async fn place(&self, command: &str, checked: &Checked) -> Result<Place, RunsError> {
        let (plan, content) = (&checked.plan, &checked.content);
        let (mode, from) = (checked.mode.mode, Some(checked.mode.from));
        if mode == Mode::Direct {
            let paths = checked.mode.grant.as_ref().map(|grant| &grant.paths);
            let limited = paths.filter(|paths| paths.iter().all(|path| path != "**"));
            return Ok(Place {
                mode,
                from,
                workspace: None,
                unseen: Vec::new(),
                absent: Vec::new(),
                older_base: false,
                allowed: limited.cloned().unwrap_or_default(),
            });
        }
        let works = &self.inner.workspaces;
        let owner = Self::owner(&plan.id, plan.version, content.number);
        let live = works.find(&owner).await?.filter(|work| work.state.live());
        let mut older_base = false;
        if let Some(work) = live {
            // An earlier try can have left it open, in a conflict with the person's branch.
            if matches!(work.state, WorkspaceState::Ready | WorkspaceState::Open) {
                works.send_back(format!("{command}:work"), &work.id).await?;
            }
            older_base = !self.renew(command, plan, &work, &checked.stands_on).await?;
        }
        let opened = works
            .open(&plan.project_id, &owner, &checked.stands_on)
            .await?;
        let writes = Scope::new(&content.writes).map_err(RunsError::BadScope)?;
        let mut unseen = opened.unseen;
        unseen.retain(|path| writes.admits(path));
        let mut absent = opened.submodules;
        absent.extend(opened.missing);
        Ok(Place {
            mode,
            from,
            workspace: Some(opened.workspace),
            unseen,
            absent,
            older_base,
            allowed: Vec::new(),
        })
    }

    /// A folder nobody has written in is made anew on the commit the project is at now, by the
    /// next `open`. Answers false when it has to stay on an older one: Git ignores files in it,
    /// such as an install, that deleting it would lose.
    async fn renew(
        &self,
        command: &str,
        plan: &Plan,
        work: &Workspace,
        stands_on: &[WorkspaceId],
    ) -> Result<bool, RunsError> {
        let works = &self.inner.workspaces;
        let git = Git::at(&self.folder(&plan.project_id).await?);
        let mut wanted: Vec<String> = git.head().await.into_iter().collect();
        for id in stands_on {
            wanted.extend(works.get(id).await?.result);
        }
        let mut current = true;
        for commit in &wanted {
            current &= git.reaches(&work.base, commit).await;
        }
        if current {
            return Ok(true);
        }
        let changes = works.changes(&work.id).await?;
        let empty = changes.commits.is_empty()
            && changes.files.is_empty()
            && changes.uncommitted.is_empty();
        if work.result.is_some() || !empty {
            // Its work goes on from where it stands.
            return Ok(true);
        }
        match works
            .delete(format!("{command}:renew"), &work.id, None)
            .await
        {
            Ok(_) => Ok(true),
            Err(WorkspacesError::NotKept { .. } | WorkspacesError::StoodOn { .. }) => {
                tracing::warn!(work = %work.id, "runs.older_base");
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// The files of `required` that a Start in a folder of its own would not find there. One
    /// that is only uncommitted in the person's folder is told apart: a commit brings it.
    pub(crate) async fn missing_apart(
        &self,
        plan: &Plan,
        task: u32,
        stands_on: &[WorkspaceId],
        required: &[String],
        absent: &[String],
    ) -> Result<(), RunsError> {
        let works = &self.inner.workspaces;
        let owner = Self::owner(&plan.id, plan.version, task);
        let root = self.folder(&plan.project_id).await?;
        let git = Git::at(&root);
        let mut holds: Vec<String> = git.head().await.into_iter().collect();
        for id in stands_on {
            holds.extend(works.get(id).await?.result);
        }
        let mut missing: Vec<String> = required.to_vec();
        missing.sort();
        for commit in &holds {
            let there = git.entries_at(Some(commit), &missing).await;
            let there = there.map_err(RunsError::Unavailable)?;
            missing.retain(|path| !there.contains_key(path));
        }
        let carried = works.carry(&plan.project_id).await?;
        missing.retain(|path| {
            absent.contains(path)
                || !carried.iter().any(|one| {
                    let one = one.trim_end_matches('/');
                    path == one || path.strip_prefix(one).is_some_and(|p| p.starts_with('/'))
                })
        });
        // A folder that goes on may hold what an earlier attempt already brought.
        if let Some(work) = works.find(&owner).await?.filter(|work| work.state.live()) {
            missing.retain(|path| !Path::new(&work.folder).join(path).is_file());
        }
        let (missing, uncommitted): (Vec<_>, Vec<_>) =
            (missing.into_iter()).partition(|path| absent.contains(path));
        if !missing.is_empty() {
            return Err(RunsError::MissingInput { paths: missing });
        }
        if !uncommitted.is_empty() {
            return Err(RunsError::UncommittedInput { paths: uncommitted });
        }
        Ok(())
    }

    /// The person's permission an attempt writes in their folder under; none for an attempt that
    /// has a folder of its own or began before there were permissions.
    pub(crate) async fn grant_of(
        &self,
        attempt: &Attempt,
    ) -> Result<Option<DirectGrant>, RunsError> {
        if attempt.mode != Mode::Direct || attempt.mode_from.is_none() {
            return Ok(None);
        }
        let grants = self.inner.workspaces.grants(&attempt.project_id).await?;
        let (owner, names) = (attempt.owner(), Self::names(&attempt.harness));
        let mut grants = grants.into_iter();
        let grant = grants.find(|grant| grant.owner == owner && grant.is_for(&names));
        grant.map(Some).ok_or(RunsError::PermissionEnded)
    }

    /// Ends what an attempt under a permission does once the permission is over, by its time or
    /// because the person gave another one or took it back meanwhile, or once its agent wrote in
    /// their folder beside the paths it names.
    pub(crate) fn stop_at_end(&self, attempt: &Attempt) {
        let (runs, attempt) = (self.clone(), attempt.clone());
        tokio::spawn(async move {
            let why = loop {
                let wait = match runs.grant_of(&attempt).await {
                    Ok(Some(grant)) => Self::left(&grant).min(PERMISSION_READ),
                    Err(RunsError::PermissionEnded) => {
                        break "the permission to write in the project's folder ended";
                    }
                    Ok(None) => return,
                    Err(error) => {
                        tracing::warn!(attempt = %attempt.id, %error, "runs.permission_unread");
                        PERMISSION_READ
                    }
                };
                tokio::time::sleep(wait).await;
                match runs.inner.store.get(&attempt.id).await {
                    Ok(now) if now.state != AttemptState::Running => return,
                    Err(RunsError::NotFound) => return,
                    _ => {}
                }
                match runs.look_outside(&attempt.id).await {
                    Ok(paths) if !paths.is_empty() => {
                        break "it wrote outside the paths allowed by the permission";
                    }
                    Err(error) => {
                        tracing::warn!(attempt = %attempt.id, %error, "runs.outside_unread")
                    }
                    Ok(_) => {}
                }
            };
            if let Err(error) = runs.stop_for_reason(&attempt.id, why).await {
                tracing::error!(attempt = %attempt.id, %error, "runs.permission_stop_failed");
            }
        });
    }

    /// How long `grant` still holds; without an end, longer than anybody waits.
    fn left(grant: &DirectGrant) -> Duration {
        let now = Storage::instant(&Storage::now());
        let end = grant.ends_at.as_deref().map(Storage::instant);
        let (Some(Ok(end)), Ok(now)) = (end, now) else {
            return Duration::MAX;
        };
        // The clock may read a little before the end once the wait is over.
        Duration::from_nanos(u64::try_from(end - now).unwrap_or(0)) + Duration::from_millis(50)
    }

    /// Stops whatever runs for `owner`, and answers once it has: a work with nothing running is
    /// fine. What its agent left is kept in its folder when this answers.
    pub async fn stop_work(&self, owner: &WorkOwner) -> Result<(), RunsError> {
        let WorkOwner::Task {
            workflow_id,
            version,
            task,
        } = owner
        else {
            return Ok(());
        };
        let workflow = WorkflowId::from_recorded(workflow_id.clone());
        let newest = self.attempts(&workflow, *version, *task).await?;
        let Some(newest) = newest.into_iter().next() else {
            return Ok(());
        };
        if newest.state == AttemptState::Running {
            self.stop(&newest.id).await?;
        }
        Ok(())
    }

    /// Whether the person's branch took the result of `work` and still has it.
    pub(crate) fn applied(work: &Workspace) -> bool {
        work.in_branch()
    }

    /// Refuses a tool that reads or runs the project's own folder to an executor that works in
    /// another one: it would hear about files that are not its own.
    pub async fn in_project_folder(&self, grant: &Grant) -> Result<(), RunsError> {
        let (GrantKind::Executor, Some(thread), Some(scope)) =
            (grant.kind, &grant.thread_id, &grant.scope)
        else {
            return Ok(());
        };
        match self.inner.store.executor_attempt(thread, scope).await {
            Ok(attempt) if !Self::shares(&attempt) => Err(RunsError::OwnFolder),
            Ok(_) | Err(RunsError::NotFound) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Whether the project's own folder is where `attempt` works.
    pub(crate) fn shares(attempt: &Attempt) -> bool {
        attempt.workspace_id.is_none()
    }

    /// The project's own folder as checks judge it.
    pub(crate) async fn ground_of_project(&self, project: &ProjectId) -> Result<Ground, RunsError> {
        Ok(Ground {
            folder: self.folder(project).await?,
            shared: true,
        })
    }

    /// Where the checks of `attempt` run: the folder it works in.
    pub(crate) async fn ground_of(&self, attempt: &Attempt) -> Result<Ground, RunsError> {
        Ok(Ground {
            folder: self.folder_of(attempt).await?,
            shared: Self::shares(attempt),
        })
    }

    /// A folder made only for checks, with what the project's setup script puts there.
    pub(crate) async fn ground_at(
        &self,
        project: &ProjectId,
        folder: &Path,
    ) -> Result<Ground, RunsError> {
        let ready = self
            .inner
            .environment
            .ensure_setup_in(project, folder)
            .await;
        ready.map_err(|error| RunsError::Unavailable(error.to_string()))?;
        Ok(Ground {
            folder: folder.to_path_buf(),
            shared: false,
        })
    }
}
