//! One job: where a plan's work stands — its branch and the folder its executors work in,
//! chosen when its first task starts. Every use of a project's folder by a run asks here.
//!
//! The person's uncommitted work is never moved, stashed or committed: it sends the plan to a
//! git worktree of its own.
use std::path::{Path, PathBuf};

use codebase::Worktree;
use core_grants::{Grant, GrantKind};
use core_plans::{Plan, PlanId, TaskLabel};
use core_projects::ProjectId;

use crate::git::Git;
use crate::model_branch::{PlaceState, PlanChoices, ProjectBranching};
use crate::store::places::{NewPlace, Place, PlaceChange};
use crate::{Attempt, AttemptId, Runs, RunsError};

/// Where one plan's or one task's work goes.
pub(crate) enum Ground {
    /// The branch open in the project's folder, and why it is that.
    Open(PathBuf, &'static str),
    Place(Box<Place>),
    New(Planned),
}

/// The place its first task will open.
pub(crate) struct Planned {
    /// The task whose own branch it is; 0 for the plan's.
    pub(crate) task: u32,
    pub(crate) branch: String,
    /// The branch was set aside before and is taken up again.
    pub(crate) exists: bool,
    pub(crate) base: String,
    pub(crate) base_sha: String,
    /// The worktree to make, and why the project's own folder will not do.
    pub(crate) worktree: Option<(PathBuf, String)>,
    pub(crate) folder: PathBuf,
}

/// The folder a check, a commit or a save happens in, and the place it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Site {
    /// None for the open branch of the project's folder.
    pub(crate) place: Option<String>,
    pub(crate) folder: PathBuf,
    /// It is a worktree beside the project's own folder.
    pub(crate) separate: bool,
}

impl Site {
    /// The folder, when it is not the project's own.
    pub(crate) fn worktree(&self) -> Option<&Path> {
        (self.separate).then_some(self.folder.as_path())
    }
}

impl Place {
    pub(crate) fn site(&self) -> Site {
        Site {
            place: Some(self.id.clone()),
            folder: self.folder.clone().into(),
            separate: self.worktree.is_some(),
        }
    }
}

impl Ground {
    /// The id attempts of this place are held under; `new` matches no stored one.
    pub(crate) fn place(&self) -> Option<String> {
        match self {
            Self::Open(..) => None,
            Self::Place(place) => Some(place.id.clone()),
            Self::New(_) => Some("new".into()),
        }
    }
}

impl Runs {
    pub(crate) async fn settings(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectBranching, RunsError> {
        let saved = self.inner.store.branching(project).await?;
        Ok(saved.unwrap_or(ProjectBranching {
            plan_branches: self.inner.branches_by_default,
            ..ProjectBranching::DEFAULT
        }))
    }

    /// The folder `attempt` works in, or worked in when it still stands; else its project's.
    pub(crate) async fn site_of(&self, attempt: &Attempt) -> Result<Site, RunsError> {
        if let Some(place) = self.inner.store.place_of(&attempt.id).await?
            && place.is_open()
        {
            return Ok(place.site());
        }
        Ok(Site {
            place: None,
            folder: self.folder(&attempt.project_id).await?,
            separate: false,
        })
    }

    pub(crate) async fn attempt_folder(&self, attempt: &Attempt) -> Result<PathBuf, RunsError> {
        Ok(self.site_of(attempt).await?.folder)
    }

    /// Where the work of `task` of `plan` is checked: its open place, else the project's folder.
    pub(crate) async fn site_of_task(&self, plan: &Plan, task: u32) -> Result<Site, RunsError> {
        let choices = self.inner.store.plan_choices(&plan.plan_id).await?;
        let own = choices.own_task(task);
        match self.inner.store.open_place(&plan.plan_id, own).await? {
            Some(place) => Ok(place.site()),
            None => Ok(Site {
                place: None,
                folder: self.folder(&plan.project_id).await?,
                separate: false,
            }),
        }
    }

    /// Whether the committed work of `attempt` is in the folder of `site`: made there, or on a
    /// branch that was merged into it.
    pub(crate) async fn stands_in(
        &self,
        attempt: &AttemptId,
        site: &Site,
    ) -> Result<bool, RunsError> {
        let git = Git::at(&site.folder);
        match self.inner.store.place_of(attempt).await? {
            Some(place) if Some(&place.id) == site.place.as_ref() => Ok(true),
            Some(place) => Ok(match &place.merged_sha {
                Some(merged) => git.reaches("HEAD", merged).await,
                None => false,
            }),
            // Made on the open branch: a worktree that left it earlier has it once updated.
            None if site.separate => {
                let place = site.place.as_deref().unwrap_or_default();
                let place = self.inner.store.place(place).await?;
                let attempt = self.inner.store.get(attempt).await?;
                let commit = attempt.commit.unwrap_or_default();
                Ok(attempt.started_at < place.created_at || git.reaches("HEAD", &commit).await)
            }
            None => Ok(true),
        }
    }

    /// Where an attempt at `task` works, or would when it is the first: this only reads.
    pub(crate) async fn ground(&self, plan: &Plan, task: u32) -> Result<Ground, RunsError> {
        let store = &self.inner.store;
        let choices = store.plan_choices(&plan.plan_id).await?;
        let own = choices.own_task(task);
        if let Some(place) = store.open_place(&plan.plan_id, own).await? {
            return Ok(Ground::Place(Box::new(place)));
        }
        let folder = self.folder(&plan.project_id).await?;
        let git = Git::at(&folder);
        let on_open_branch = if !self.settings(&plan.project_id).await?.plan_branches {
            Some("This project's plans commit on the open branch.")
        } else if store.began_unplaced(&plan.id).await? {
            Some("This plan began on the open branch and goes on there.")
        } else if git.prefix().await.is_none() {
            Some("The project's folder is not a git repository.")
        } else if git.head().await.is_none() {
            Some("The repository has no commit yet for a branch to start from.")
        } else if git.branch().await.is_none() {
            Some("No branch is open in the project's folder, so its commits go where it stands.")
        } else {
            None
        };
        // The one plan whose branch is open in the project's own folder.
        let open = store.open_places(Some(&plan.project_id)).await?;
        let there = open.iter().find(|place| place.worktree.is_none());
        if let Some(why) = on_open_branch {
            if let Some(there) = there {
                return Err(RunsError::FolderTaken {
                    branch: there.branch.clone(),
                });
            }
            return Ok(Ground::Open(folder, why));
        }
        self.planned(plan, own, &choices, &git, folder, there)
            .await
            .map(Ground::New)
    }

    async fn planned(
        &self,
        plan: &Plan,
        own: u32,
        choices: &PlanChoices,
        git: &Git,
        folder: PathBuf,
        there: Option<&Place>,
    ) -> Result<Planned, RunsError> {
        let store = &self.inner.store;
        let unread = RunsError::Unavailable;
        let current = git.branch().await.unwrap_or_default();
        // A branch of Shadows' left open in the folder is nobody's base: the one it came from is.
        let earlier = store.branch_base(&plan.project_id, &current).await?;
        let base = match (there, earlier) {
            (Some(there), _) if there.branch == current => there.base.clone(),
            (_, Some(base)) => base,
            _ => current.clone(),
        };
        let aside = (store.places_of(&plan.plan_id).await?.into_iter())
            .rfind(|place| place.task == own)
            .filter(|place| place.state() == PlaceState::Closed);
        let aside = match aside {
            Some(place) if git.has_branch(&place.branch).await => Some(place),
            _ => None,
        };
        let (branch, exists, base, base_sha) = match aside {
            Some(place) => (place.branch, true, place.base, place.base_sha),
            None => {
                let tip = git.commit(&format!("refs/heads/{base}")).await;
                let tip = tip.ok_or_else(|| unread(format!("the branch {base} is gone")))?;
                (self.new_branch(git, plan, own).await, false, base, tip)
            }
        };
        let why = if let Some(there) = there {
            Some(format!("the project's folder is on {}", there.branch))
        } else if choices.separate_folder {
            Some("this plan was given a folder of its own".into())
        } else if store.unplaced_work(&plan.project_id).await? {
            Some("another task works on the open branch".into())
        } else if !git.untouched().await.map_err(unread)? {
            Some("the project's folder holds uncommitted work, which stays as it is".into())
        } else if current != base {
            Some(format!("the project's folder is on {current}"))
        } else {
            None
        };
        let Some(why) = why else {
            return Ok(Planned {
                task: own,
                branch,
                exists,
                base,
                base_sha,
                worktree: None,
                folder,
            });
        };
        let top = (self.inner.data_dir.join("worktrees"))
            .join(plan.project_id.as_str().get(..8).unwrap_or("project"))
            .join(branch.replace('/', "-"));
        let mut top_free = top.clone();
        let mut next = 2;
        while top_free.exists() {
            top_free = top.with_file_name(format!("{}-{next}", branch.replace('/', "-")));
            next += 1;
        }
        let prefix = git.prefix().await.unwrap_or_default();
        Ok(Planned {
            task: own,
            branch,
            exists,
            base,
            base_sha,
            folder: match prefix.trim_end_matches('/') {
                "" => top_free.clone(),
                inside => top_free.join(inside),
            },
            worktree: Some((top_free, why)),
        })
    }

    /// `shadows/<the plan's title>`, and `-t3` for a task's own, that no branch has yet.
    async fn new_branch(&self, git: &Git, plan: &Plan, own: u32) -> String {
        let mut name = slug(&plan.title);
        if name.is_empty() {
            let id = plan.plan_id.as_str();
            name = format!("plan-{}", id.get(..8).unwrap_or(id));
        }
        if own > 0 {
            name = format!("{name}-{}", TaskLabel(own).to_string().to_lowercase());
        }
        // Git cannot hold a branch inside another one's name.
        let folder = match git.has_branch("shadows").await {
            true => "shadows-",
            false => "shadows/",
        };
        let mut branch = format!("{folder}{name}");
        let mut next = 2;
        while git.has_branch(&branch).await || git.has_remote_branch(&branch).await {
            branch = format!("{folder}{name}-{next}");
            next += 1;
        }
        branch
    }

    /// The place an attempt at `task` works in, opened now when it is the first, with its
    /// branch checked out; none on the open branch.
    pub(crate) async fn take_place(
        &self,
        plan: &Plan,
        task: u32,
    ) -> Result<Option<Place>, RunsError> {
        let _one = self.inner.placing.lock().await;
        match self.ground(plan, task).await? {
            Ground::Open(..) => Ok(None),
            Ground::Place(place) => {
                self.on_branch(&place).await?;
                Ok(Some(*place))
            }
            Ground::New(planned) => self.open(plan, planned).await.map(Some),
        }
    }

    async fn open(&self, plan: &Plan, planned: Planned) -> Result<Place, RunsError> {
        let git = Git::at(&self.folder(&plan.project_id).await?);
        let failed = |error: String| RunsError::PlaceNotOpened { why: error };
        if let Some((top, _)) = &planned.worktree {
            git.add_worktree(top, &planned.branch, &planned.base_sha, planned.exists)
                .await
                .map_err(failed)?;
        } else if planned.exists {
            git.switch(&planned.branch).await.map_err(failed)?;
        } else {
            git.switch_new(&planned.branch).await.map_err(failed)?;
        }
        let place = (self.inner.store)
            .insert_place(NewPlace {
                project: plan.project_id.clone(),
                plan: plan.plan_id.clone(),
                workflow: plan.id.clone(),
                task: planned.task,
                branch: planned.branch,
                base: planned.base,
                base_sha: planned.base_sha,
                folder: planned.folder.to_string_lossy().into_owned(),
                worktree: (planned.worktree).map(|(top, _)| top.to_string_lossy().into_owned()),
            })
            .await?;
        tracing::info!(branch = %place.branch, folder = %place.folder, "runs.place_opened");
        Ok(place)
    }

    /// The place's folder stands with its branch checked out: a worktree somebody removed is
    /// made again, and the project's own folder goes back to the branch when nothing in it is
    /// uncommitted.
    pub(crate) async fn on_branch(&self, place: &Place) -> Result<(), RunsError> {
        let failed = |error: String| RunsError::PlaceNotOpened { why: error };
        if let Some(top) = &place.worktree
            && !Path::new(top).exists()
        {
            let git = Git::at(&self.folder(&place.project()).await?);
            git.prune_worktrees().await.map_err(failed)?;
            return git
                .add_worktree(Path::new(top), &place.branch, &place.base_sha, true)
                .await
                .map_err(failed);
        }
        let git = Git::at(Path::new(&place.folder));
        let now = git.branch().await;
        if now.as_deref() == Some(&place.branch) {
            return Ok(());
        }
        if !git.untouched().await.map_err(failed)? {
            return Err(RunsError::OffBranch {
                branch: place.branch.clone(),
                now: now.unwrap_or_else(|| "no branch".into()),
            });
        }
        git.switch(&place.branch).await.map_err(failed)
    }

    /// Prepares a place's worktree with the project's setup script, once.
    pub(crate) async fn prepare(&self, attempt: &Attempt) -> Result<(), RunsError> {
        let environment = &self.inner.environment;
        let said = |error: project_environment::EnvironmentError| {
            RunsError::Unavailable(error.to_string())
        };
        let place = self.inner.store.place_of(&attempt.id).await?;
        let Some(place) = place.filter(|place| place.worktree.is_some()) else {
            return (environment.ensure_setup(&attempt.project_id).await).map_err(said);
        };
        // Before the setup script and every check: a script that finds no `.env` may write one
        // with new passwords, which the project's running services refuse.
        self.bring_env_files(&attempt.project_id, Path::new(&place.folder))
            .await?;
        let done = environment
            .setup_in(
                &attempt.project_id,
                Path::new(&place.folder),
                place.setup.as_deref(),
            )
            .await
            .map_err(said)?;
        if let Some(digest) = done {
            (self.inner.store)
                .change_place(&place, PlaceChange::Setup(digest))
                .await?;
        }
        Ok(())
    }

    /// Copies the project's ignored environment files into its worktree `folder`, where they are
    /// not there yet. They stay ignored, so no commit takes them.
    async fn bring_env_files(&self, project: &ProjectId, folder: &Path) -> Result<(), RunsError> {
        let own = self.folder(project).await?;
        let files = (Git::at(&own).ignored_env_files().await).map_err(RunsError::Unavailable)?;
        for file in files {
            let (from, to) = (own.join(&file), folder.join(&file));
            // Its folder may not be on this branch, and a link leads out of the project.
            let there = to.parent().is_some_and(Path::is_dir);
            if !there || to.exists() || !from.is_file() || from.is_symlink() {
                continue;
            }
            tokio::fs::copy(&from, &to).await.map_err(|error| {
                RunsError::Unavailable(format!(
                    "{file} was not copied to the plan's folder: {error}"
                ))
            })?;
            tracing::info!(%file, folder = %folder.display(), "runs.env_file_copied");
        }
        Ok(())
    }

    /// What an executor is told of the folder it works in; nothing on the open branch.
    pub(crate) fn told_of_place(place: Option<&Place>) -> String {
        match place {
            None => String::new(),
            Some(place) if place.worktree.is_none() => format!(
                "\nThe folder is on the branch {}, which is this plan's own: commit there and \
                 never switch it.",
                place.branch
            ),
            Some(place) => format!(
                "\nYou work in a git worktree of the project, on the branch {}, which is this \
                 plan's own: commit there, never switch it, and stay in this folder; the \
                 project's own folder is another one, with other work in it. The project's ignored \
                 `.env` files were copied here. Other files Git does not track, such as \
                 installed dependencies, are not here until somebody makes them: \
                 install what your work and its checks need. Shadows' code_ tools read this \
                 folder, your own changes included.",
                place.branch
            ),
        }
    }

    /// The place `grant`'s executor works in, when it is not the project's own folder.
    pub async fn separate_folder(&self, grant: &Grant) -> Result<Option<PathBuf>, RunsError> {
        let (GrantKind::Executor, Some(thread)) = (grant.kind, &grant.thread_id) else {
            return Ok(None);
        };
        Ok((self.inner.store.thread_folder(thread).await?).filter(|folder| folder.is_dir()))
    }

    /// The worktree `grant`'s executor works in, for the code tools; none in the project's own
    /// folder, which the index follows.
    pub async fn worktree(&self, grant: &Grant) -> Result<Option<Worktree>, RunsError> {
        let Some(folder) = self.separate_folder(grant).await? else {
            return Ok(None);
        };
        self.differing(&grant.project_id, folder).await.map(Some)
    }

    /// `folder`, a worktree of `project`, with the files that differ from the project's own.
    pub(crate) async fn differing(
        &self,
        project: &ProjectId,
        folder: PathBuf,
    ) -> Result<Worktree, RunsError> {
        let own = Git::at(&self.folder(project).await?).head().await;
        let changed = match own {
            Some(own) => Git::at(&folder).differs_from(&own).await,
            None => Ok(Vec::new()),
        };
        Ok(Worktree {
            folder,
            changed: changed.map_err(RunsError::Unavailable)?,
        })
    }
}

impl PlanChoices {
    /// The task whose own branch `task`, or the task it is part of, works on; 0 for the plan's.
    pub(crate) fn own_task(&self, task: u32) -> u32 {
        let whole = TaskLabel(task).whole();
        if self.own_tasks.contains(&whole) {
            whole
        } else {
            0
        }
    }
}

/// A title as a branch name's last part: its ASCII words, 50 characters at most.
fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 50 {
            break;
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The key of the place a task belongs to: its plan, and the task whose own branch it is.
pub(crate) type PlaceKey = (PlanId, u32);
