//! One job: a plan's branch as its page reads it — where the work is, what it changed, what
//! the person can do now and why not — and what a person chooses for it.
use core_grants::Grant;
use core_plans::{Plan, WorkflowId};
use core_projects::ProjectId;

use crate::finish::{Recheck, Standing};
use crate::git::Git;
use crate::model_branch::BranchChange;
use crate::model_branch::{
    Branch, BranchCan, BranchCommit, BranchFile, BranchState, Can, ChecksState, GitHubState,
    OpenBranch, PlaceState, PlanBranch, PlanChoices, ProjectBranches, ProjectBranching,
    PullRequestState,
};
use crate::place::Ground;
use crate::store::places::Place;
use crate::store::pulls::Pull;
use crate::{Runs, RunsError};

const COMMITS_MAX: usize = 100;
const FILES_MAX: usize = 300;

/// What a branch holds against its base.
#[derive(Default)]
struct Held {
    commits: Vec<BranchCommit>,
    commit_count: u32,
    files: Vec<BranchFile>,
    file_count: u32,
    added: u32,
    removed: u32,
}

impl Runs {
    /// The branch of the plan version `workflow`, and those of its tasks that have their own.
    pub async fn plan_branch(&self, workflow: &WorkflowId) -> Result<PlanBranch, RunsError> {
        let plan = self.read_plan(workflow).await?;
        let choices = self.inner.store.plan_choices(&plan.plan_id).await?;
        let places = self.inner.store.places_of(&plan.plan_id).await?;
        let newest = |task: u32| places.iter().rfind(|place| place.task == task);
        let mut tasks: Vec<u32> = places.iter().map(|place| place.task).collect();
        tasks.extend(&choices.own_tasks);
        tasks.sort_unstable();
        tasks.dedup();
        let mut task_branches = Vec::new();
        for task in tasks.into_iter().filter(|task| *task > 0) {
            task_branches.push(self.branch_of(&plan, task, newest(task)).await?);
        }
        Ok(PlanBranch {
            branch: self.branch_of(&plan, 0, newest(0)).await?,
            task_branches,
            project: self.settings(&plan.project_id).await?,
            choices,
            workflow_id: plan.id,
            plan_id: plan.plan_id,
        })
    }

    /// Where the plan's work is, and what stands in its way, in one line for the Planner.
    pub(crate) async fn branch_line(&self, workflow: &WorkflowId) -> Result<String, RunsError> {
        let read = self.plan_branch(workflow).await?;
        Ok(match read.branch.note {
            Some(note) => format!("{} {note}", read.branch.says),
            None => read.branch.says,
        })
    }

    /// `plan_branch` for the project's Planner or an external project agent.
    pub async fn plan_branch_for(
        &self,
        grant: &Grant,
        workflow: &WorkflowId,
        change: BranchChange,
    ) -> Result<PlanBranch, RunsError> {
        let plan = self.planner_plan(grant, workflow).await?;
        if change != BranchChange::default() {
            let mut chosen = self.inner.store.plan_choices(&plan.plan_id).await?;
            chosen.title = change.title.or(chosen.title);
            chosen.body = change.body.or(chosen.body);
            chosen.own_tasks = change.own_tasks.unwrap_or(chosen.own_tasks);
            chosen.separate_folder = change.separate_folder.unwrap_or(chosen.separate_folder);
            return self.set_plan_branching(workflow, chosen).await;
        }
        self.plan_branch(workflow).await
    }

    async fn branch_of(
        &self,
        plan: &Plan,
        task: u32,
        place: Option<&Place>,
    ) -> Result<Branch, RunsError> {
        match place {
            // An ended one is shown until the plan has new work for the next.
            Some(place) if place.is_open() || !self.goes_on(plan, task, place).await? => {
                self.placed(place).await
            }
            _ => self.unplaced(plan, task).await,
        }
    }

    /// Whether the plan has tasks left for a place after `ended`.
    async fn goes_on(&self, plan: &Plan, task: u32, ended: &Place) -> Result<bool, RunsError> {
        let choices = self.inner.store.plan_choices(&plan.plan_id).await?;
        let progress = self.progress(&plan.id, plan.version).await?;
        Ok(ended.state() == PlaceState::Merged
            && plan.next.is_none()
            && (progress.iter()).any(|p| !p.done && choices.own_task(p.task) == task))
    }

    async fn placed(&self, place: &Place) -> Result<Branch, RunsError> {
        let place = &self.with_base(place).await?;
        let standing = self.standing(place).await?;
        let landed = place.is_open() && !standing.busy && self.already_in(place).await?.is_some();
        let state = match place.state() {
            PlaceState::Merging => BranchState::Merging,
            PlaceState::Merged => BranchState::Merged,
            PlaceState::Closed => BranchState::Closed,
            PlaceState::Open if !standing.left.is_empty() || standing.busy => BranchState::Open,
            PlaceState::Open if standing.recheck == Recheck::Running => BranchState::Checking,
            PlaceState::Open => BranchState::Review,
        };
        let held = match self.held(place).await {
            Ok(held) => held,
            Err(error) => {
                tracing::warn!(place = %place.id, %error, "runs.branch_unread");
                Held::default()
            }
        };
        let pull = (self.inner.store.pull(&place.id).await?).map(Pull::shown);
        let where_ = match (&place.worktree, place.is_open()) {
            (Some(_), _) => format!("in a folder of its own, {}", place.folder),
            (None, _) => "in the project's folder".to_string(),
        };
        let says = match (state, &pull) {
            (BranchState::Merged, _) => format!("{} is merged into {}.", place.branch, place.base),
            (BranchState::Closed, _) => format!(
                "{} was set aside without a merge. The branch is kept, and the plan's next task \
                 takes it up again.",
                place.branch
            ),
            _ if landed && standing.left.is_empty() => format!(
                "{} is already in {}: nothing is left to merge. Merge ends the branch here.",
                place.branch, place.base
            ),
            _ if landed => format!(
                "The work so far of {} is already in {}. Merge ends the branch here; the {} \
                 task(s) left get a new one.",
                place.branch,
                place.base,
                standing.left.len()
            ),
            (BranchState::Merging, _) if standing.busy => format!(
                "An executor settles the conflicts between {} and {}.",
                place.branch, place.base
            ),
            (BranchState::Merging, _) if standing.recheck == Recheck::Running => format!(
                "The checks run on {} with the newest commits of {}; then it is merged.",
                place.branch, place.base
            ),
            (BranchState::Merging, _) => {
                format!("{} is being merged into {}.", place.branch, place.base)
            }
            (BranchState::Open, Some(_)) if standing.left.is_empty() => {
                format!("Every task is done; an executor mends {}.", place.branch)
            }
            (BranchState::Review, Some(pull)) => {
                let checks = match (pull.state, pull.checks_state) {
                    (PullRequestState::Closed, _) => "was closed on GitHub.",
                    (_, ChecksState::Waiting | ChecksState::Running) => {
                        "is open and its checks run."
                    }
                    (_, ChecksState::Failed) => "is open; checks failed on it.",
                    (_, ChecksState::Passed) => "passed its checks: read it, then merge it.",
                    (_, ChecksState::None) => {
                        "is open; the repository runs no checks on it. Read it, then merge it."
                    }
                };
                format!("Every task is done. Pull request #{} {checks}", pull.number)
            }
            (BranchState::Review, _) => format!(
                "Every task is done on {}. Read what changed, then merge it into {}.",
                place.branch, place.base
            ),
            (BranchState::Checking, _) => {
                format!(
                    "Every task is done; the checks run again on {}.",
                    place.branch
                )
            }
            _ => format!(
                "The plan's work goes to {}, {where_}. {}",
                place.branch,
                self.after_last_task(&place.project()).await
            ),
        };
        Ok(Branch {
            id: Some(place.id.clone()),
            task: (place.task > 0).then_some(place.task),
            state,
            says,
            note: place.note.clone(),
            branch: Some(place.branch.clone()),
            base: Some(place.base.clone()),
            folder: Some(place.folder.clone()),
            separate_folder: place.worktree.is_some(),
            kept_folder: place.kept.clone(),
            can: self.can_with(place, &standing).await?,
            commits: held.commits,
            commit_count: held.commit_count,
            files: held.files,
            file_count: held.file_count,
            added: held.added,
            removed: held.removed,
            pull_request: pull,
        })
    }

    /// What Shadows does by itself once the branch's last task is done.
    async fn after_last_task(&self, project: &ProjectId) -> String {
        let checks = "When its last task is done, the checks of the project's done tasks run on it";
        let wanted = (self.settings(project).await).is_ok_and(|settings| settings.pull_requests);
        let github = match wanted {
            true => self.github(project).await.ok(),
            false => None,
        };
        match github {
            Some(github) => format!(
                "{checks}; then Shadows pushes it to {} and opens a pull request.",
                github.repo
            ),
            _ => format!("{checks}; nothing is pushed."),
        }
    }

    async fn unplaced(&self, plan: &Plan, task: u32) -> Result<Branch, RunsError> {
        let no = |why: &str| Can::no(why);
        let mut branch = Branch {
            id: None,
            task: (task > 0).then_some(task),
            state: BranchState::None,
            says: String::new(),
            note: None,
            branch: None,
            base: None,
            folder: None,
            separate_folder: false,
            kept_folder: None,
            commits: Vec::new(),
            commit_count: 0,
            files: Vec::new(),
            file_count: 0,
            added: 0,
            removed: 0,
            pull_request: None,
            can: BranchCan {
                merge: no("No task has started."),
                merge_anyway: no("No task has started."),
                update: no("No task has started."),
                open_pull_request: no("No task has started."),
                send_comments: no("No task has started."),
                close: no("No task has started."),
            },
        };
        match self.ground(plan, task).await {
            Ok(Ground::New(planned)) => {
                branch.state = BranchState::Planned;
                let after = self.after_last_task(&plan.project_id).await;
                branch.says = match &planned.worktree {
                    None => format!(
                        "Will open the branch {} from {} in the project's folder. {after}",
                        planned.branch, planned.base
                    ),
                    Some((_, why)) => format!(
                        "Will open the branch {} from {} in a folder of its own, because {why}. \
                         {after}",
                        planned.branch, planned.base
                    ),
                };
                branch.separate_folder = planned.worktree.is_some();
                branch.folder = Some(planned.folder.to_string_lossy().into_owned());
                branch.branch = Some(planned.branch);
                branch.base = Some(planned.base);
            }
            Ok(Ground::Open(folder, why)) => {
                branch.says = why.into();
                branch.branch = Git::at(&folder).branch().await;
                branch.folder = Some(folder.to_string_lossy().into_owned());
            }
            Ok(Ground::Place(place)) => return self.placed(&place).await,
            Err(error) => branch.says = error.to_string(),
        }
        Ok(branch)
    }

    pub(crate) async fn can(&self, place: &Place) -> Result<BranchCan, RunsError> {
        let standing = self.standing(place).await?;
        self.can_with(place, &standing).await
    }

    pub(crate) async fn can_with(
        &self,
        place: &Place,
        standing: &Standing,
    ) -> Result<BranchCan, RunsError> {
        let landed = place.is_open() && !standing.busy && self.already_in(place).await?.is_some();
        let at_rest = if !place.is_open() {
            Some("The branch is ended.".to_string())
        } else if standing.busy {
            Some("An executor works on the branch.".to_string())
        } else if place.state() == PlaceState::Merging {
            Some("The branch is being merged.".to_string())
        } else {
            None
        };
        let ready = at_rest.clone().or_else(|| match standing.left.len() {
            0 if standing.recheck == Recheck::Running => {
                Some("The project's checks are running on it.".to_string())
            }
            0 => None,
            left => Some(format!(
                "{left} of its {} task(s) are not done.",
                standing.tasks
            )),
        });
        let can = |why: &Option<String>| match why {
            Some(why) => Can::no(why.clone()),
            None => Can::yes(),
        };
        let pull = self.inner.store.pull(&place.id).await?;
        let failed = match (&pull, standing.recheck) {
            (Some(pull), _) if pull.read.checks_state == ChecksState::Failed => {
                Some("The pull request's checks failed.".to_string())
            }
            // GitHub's checks judge a branch that is there.
            (Some(_), _) => None,
            (None, Recheck::Failed(count)) => {
                Some(format!("Checks that do not pass on the branch: {count}."))
            }
            _ => None,
        };
        let github = self
            .goes_to_github(place)
            .await
            .is_ok_and(|found| found.is_some());
        let ready = ready.or_else(|| match &pull {
            None if github => Some("The pull request is not open yet.".to_string()),
            Some(pull) if pull.read.state == PullRequestState::Closed => {
                Some("The pull request was closed on GitHub.".to_string())
            }
            Some(pull) => match pull.read.checks_state {
                ChecksState::Waiting | ChecksState::Running => {
                    Some("The pull request's checks are running.".to_string())
                }
                _ => None,
            },
            None => None,
        });
        let open_pull_request = if !github {
            Can::no("The project's plans are merged on this machine.")
        } else if pull.is_some() {
            Can::no("The pull request is open already.")
        } else if !standing.left.is_empty() {
            Can::no("Its tasks are not all done.")
        } else {
            can(&at_rest)
        };
        let send_comments = match &pull {
            Some(pull) if !pull.unsent().is_empty() => can(&at_rest),
            Some(_) => Can::no("There are no new comments."),
            None => Can::no("The branch has no pull request."),
        };
        // Some of its tasks are done and pass: they may go in without the rest.
        let in_part = at_rest.is_none()
            && !github
            && !standing.left.is_empty()
            && standing.left.len() < standing.tasks
            && standing.recheck == Recheck::Passed;
        Ok(BranchCan {
            merge: match &failed {
                _ if landed => can(&at_rest),
                Some(_) if ready.is_none() => can(&failed),
                _ => can(&ready),
            },
            merge_anyway: match failed {
                _ if landed => Can::no("It is already merged."),
                _ if in_part => Can::yes(),
                None if ready.is_none() => Can::no("Every check passed: merge it."),
                _ => can(&ready),
            },
            update: can(&at_rest),
            open_pull_request,
            send_comments,
            close: can(&at_rest),
        })
    }

    async fn held(&self, place: &Place) -> Result<Held, RunsError> {
        let git = Git::at(&self.folder(&place.project()).await?);
        let unread = RunsError::Unavailable;
        let (from, to) = match &place.merged_sha {
            // What it held when it was merged, against the base as it was then.
            Some(merged) => (
                format!("{merged}^1"),
                format!("refs/shadows/merged/{}", place.id),
            ),
            None => (place.base_ref(), place.tip()),
        };
        let (Some(from), Some(to)) = (git.commit(&from).await, git.commit(&to).await) else {
            return Ok(Held::default());
        };
        let done = self.inner.store.committed_in(&place.id).await?;
        let log = git.log(&from, &to).await.map_err(unread)?;
        let files = git.changed_between(&from, &to).await.map_err(unread)?;
        let sum = |count: fn(&BranchFile) -> Option<u32>| files.iter().filter_map(count).sum();
        Ok(Held {
            commit_count: log.len() as u32,
            added: sum(|file| file.added),
            removed: sum(|file| file.removed),
            file_count: files.len() as u32,
            commits: (log.into_iter().take(COMMITS_MAX))
                .map(|(sha, at, subject)| BranchCommit {
                    task: (done.iter())
                        .find(|attempt| attempt.commit.as_deref() == Some(&sha))
                        .map(|attempt| attempt.task),
                    sha,
                    at,
                    subject,
                })
                .collect(),
            files: files.into_iter().take(FILES_MAX).collect(),
        })
    }

    /// The project's settings and the branches its plans have open.
    pub async fn project_branches(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectBranches, RunsError> {
        self.known(project).await?;
        let mut open = Vec::new();
        for place in self.inner.store.open_places(Some(project)).await? {
            let title = match self.place_plan(&place).await {
                Ok(plan) => plan.title,
                Err(RunsError::NotFound) => String::new(),
                Err(error) => return Err(error),
            };
            open.push(OpenBranch {
                plan_id: place.plan(),
                workflow_id: WorkflowId::from_recorded(place.workflow_id),
                task: (place.task > 0).then_some(place.task),
                title,
                branch: place.branch,
                base: place.base,
                folder: place.folder,
                separate_folder: place.worktree.is_some(),
                note: place.note,
            });
        }
        Ok(ProjectBranches {
            settings: self.settings(project).await?,
            github: match self.github(project).await {
                Ok(github) => GitHubState {
                    usable: true,
                    says: format!("Plans go to {} as pull requests.", github.repo),
                    repository: Some(github.repo),
                },
                Err(why) => GitHubState {
                    usable: false,
                    repository: None,
                    says: why,
                },
            },
            open,
        })
    }

    async fn known(&self, project: &ProjectId) -> Result<(), RunsError> {
        use core_projects::ProjectsError;
        (self.inner.projects.get(project).await)
            .map(|_| ())
            .map_err(|error| match error {
                ProjectsError::Storage(error) => RunsError::Storage(error),
                other => RunsError::Unavailable(other.to_string()),
            })
    }

    /// What the person chose for the project. The same settings again change nothing, so it is
    /// safe to repeat.
    pub async fn set_project_branching(
        &self,
        project: &ProjectId,
        chosen: ProjectBranching,
    ) -> Result<ProjectBranches, RunsError> {
        self.known(project).await?;
        self.inner.store.set_branching(project, chosen).await?;
        if chosen.auto_merge {
            for place in self.inner.store.open_places(Some(project)).await? {
                self.go_on_soon(&place.id);
            }
        }
        self.project_branches(project).await
    }

    /// What was chosen for one plan, whole. A task that began keeps the branch it has.
    pub async fn set_plan_branching(
        &self,
        workflow: &WorkflowId,
        mut chosen: PlanChoices,
    ) -> Result<PlanBranch, RunsError> {
        let plan = self.read_plan(workflow).await?;
        let store = &self.inner.store;
        chosen.own_tasks.sort_unstable();
        chosen.own_tasks.dedup();
        let now = store.plan_choices(&plan.plan_id).await?;
        for task in &chosen.own_tasks {
            if !plan.tasks.iter().any(|t| t.content.number == *task) {
                return Err(RunsError::BranchRefused(format!(
                    "The plan has no {}.",
                    core_plans::TaskLabel(*task)
                )));
            }
        }
        for task in &plan.tasks {
            let task = task.content.number;
            if now.own_task(task) != chosen.own_task(task)
                && !self
                    .attempts(&plan.id, plan.version, task)
                    .await?
                    .is_empty()
            {
                return Err(RunsError::BranchRefused(format!(
                    "{} has begun, so its branch stays.",
                    core_plans::TaskLabel(task)
                )));
            }
        }
        let words = |text: Option<String>, most: usize| {
            text.map(|text| text.trim().chars().take(most).collect::<String>())
                .filter(|text| !text.is_empty())
        };
        chosen.title = words(chosen.title, 200);
        chosen.body = words(chosen.body, 60_000);
        store
            .set_plan_choices(&plan.project_id, &plan.plan_id, chosen)
            .await?;
        self.go_on_in(&plan.plan_id);
        self.plan_branch(workflow).await
    }
}
