//! One job: a finished branch on GitHub — its pull request, the checks that run on it, the
//! executor that mends a failed one, and the merge the person asked for or turned on.
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use core_db::Storage;
use core_plans::{Plan, TaskLabel};
use core_projects::ProjectId;

use crate::finish::{Recheck, Standing, Step};
use crate::git::Git;
use crate::github::{GitHub, still_known};
use crate::model_branch::{
    CheckState, ChecksState, MergeHow, PlaceState, PullCheck, PullRequestRead, PullRequestState,
};
use crate::repair::{REPAIRS_MAX, Repair};
use crate::store::places::{Place, PlaceChange};
use crate::store::pulls::Pull;
use crate::{Runs, RunsError};

/// How often a pull request is read while something is expected of it, and otherwise.
const SOON: Duration = Duration::from_secs(30);
const LATER: Duration = Duration::from_secs(180);
/// What one task's report says of itself in a pull request.
const REPORT_SHOWN: usize = 600;

impl Runs {
    /// The project's repository on GitHub, or why its plans are merged on this machine.
    pub(crate) async fn github(&self, project: &ProjectId) -> Result<GitHub, String> {
        let mut known = self.inner.github.lock().await;
        if let Some(found) = known.get(project).filter(|found| still_known(found)) {
            return found.1.clone();
        }
        let folder = self.folder(project).await.map_err(|e| e.to_string())?;
        #[cfg(feature = "test-support")]
        let gh = self.inner.gh.lock().expect("gh for tests").clone();
        #[cfg(not(feature = "test-support"))]
        let gh = None;
        let found = GitHub::of(&folder, gh).await;
        known.insert(project.clone(), (Instant::now(), found.clone()));
        found
    }

    /// The program asked in place of `gh`.
    #[cfg(feature = "test-support")]
    pub fn set_gh_for_tests(&self, gh: std::path::PathBuf) {
        *self.inner.gh.lock().expect("gh for tests") = Some(gh);
        (self.inner.github.try_lock().expect("no step runs")).clear();
    }

    /// GitHub, when this branch goes there: its project is on it and wants pull requests, or
    /// the branch has one already.
    pub(crate) async fn goes_to_github(&self, place: &Place) -> Result<Option<GitHub>, RunsError> {
        let project = place.project();
        let has = self.inner.store.pull(&place.id).await?.is_some();
        if !has && !self.settings(&project).await?.pull_requests {
            return Ok(None);
        }
        match self.github(&project).await {
            Ok(github) => Ok(Some(github)),
            Err(why) if has => Err(RunsError::BranchRefused(why)),
            Err(_) => Ok(None),
        }
    }

    /// The next step of a finished branch whose project is on GitHub.
    pub(crate) async fn step_github(
        &self,
        place: &Place,
        standing: &Standing,
        github: &GitHub,
    ) -> Result<(), RunsError> {
        let git = Git::at(&self.folder(&place.project()).await?);
        let refused = RunsError::BranchRefused;
        let tip = (git.commit(&place.tip()).await)
            .ok_or_else(|| refused(format!("The branch {} is gone.", place.branch)))?;
        let Some(pull) = self.inner.store.pull(&place.id).await? else {
            // What stopped the last try waits for the person, and failing checks for a fix.
            if place.note.is_some() || standing.recheck != Recheck::Passed {
                return Ok(());
            }
            return self.open_pull_request(place, standing, github, &tip).await;
        };
        if pull.pushed_sha != tip {
            github.push(&place.branch).await.map_err(refused)?;
            self.inner.store.pushed(place, &tip).await?;
            return Ok(());
        }
        // The network may be away for a while: what was read last stands until it is back.
        let read = match github.read(pull.number, &tip, pull.since_push()).await {
            Ok(read) => read,
            Err(error) => {
                tracing::warn!(place = %place.id, %error, "runs.pull_request_unread");
                return Ok(());
            }
        };
        let place = &self.inner.store.pull_read(place, &read).await?;
        match read.state {
            PullRequestState::Merged => return self.merged_on_github(place, &read, github).await,
            PullRequestState::Closed if place.state() == PlaceState::Merging => {
                return Err(refused("The pull request was closed on GitHub.".into()));
            }
            PullRequestState::Closed => return Ok(()),
            PullRequestState::Open => {}
        }
        let place = match read.checks_state {
            ChecksState::Passed | ChecksState::None if place.repairs > 0 => {
                (self.inner.store)
                    .change_place(place, PlaceChange::Repairs(0))
                    .await?
            }
            _ => place.clone(),
        };
        let itself = place.note.is_none() && self.merges_itself(&place).await?;
        let asked = place.state() == PlaceState::Merging;
        if read.conflicts && (asked || itself) {
            github.fetch(&place.base).await.map_err(refused)?;
            if let Step::Ready = self.take_in_base(&place).await? {
                self.go_on_soon(&place.id);
            }
            return Ok(());
        }
        match read.checks_state {
            ChecksState::Waiting | ChecksState::Running => return Ok(()),
            ChecksState::Failed if asked && place.anyway => {}
            ChecksState::Failed if place.note.is_some() => return Ok(()),
            ChecksState::Failed => {
                return self.mend_checks(&place, &read, github).await;
            }
            ChecksState::Passed | ChecksState::None => {}
        }
        if !asked && !itself {
            return Ok(());
        }
        if !asked {
            if standing.recheck != Recheck::Passed {
                return Ok(());
            }
            github.fetch(&place.base).await.map_err(refused)?;
            let target = format!("refs/remotes/{}/{}", github.remote, place.base);
            if let Step::Waits = self
                .check_automatic(
                    &place,
                    &git,
                    &target,
                    &tip,
                    read.checks_state == ChecksState::Passed
                        && read
                            .checks
                            .iter()
                            .any(|check| check.state == CheckState::Passed),
                )
                .await?
            {
                return Ok(());
            }
        }
        let squash = self.settings(&place.project()).await?.merge == MergeHow::Squash;
        (github.merge(read.number, squash, &tip).await).map_err(refused)?;
        let read = (github.read(read.number, &tip, pull.since_push()).await).map_err(refused)?;
        let place = self.inner.store.pull_read(&place, &read).await?;
        if read.state == PullRequestState::Merged {
            return self.merged_on_github(&place, &read, github).await;
        }
        // A merge queue took it: the next reads say when it lands.
        Ok(())
    }

    async fn open_pull_request(
        &self,
        place: &Place,
        standing: &Standing,
        github: &GitHub,
        tip: &str,
    ) -> Result<(), RunsError> {
        let refused = RunsError::BranchRefused;
        let choices = self.inner.store.plan_choices(&place.plan()).await?;
        let title = match (&choices.title, place.task) {
            (Some(title), 0) => title.clone(),
            (_, 0) => standing.plan.title.clone(),
            (_, task) => self.task_title(&standing.plan, task),
        };
        let body = match &choices.body {
            Some(body) if place.task == 0 => body.clone(),
            _ => self.pull_text(place, &standing.plan).await?,
        };
        github.push(&place.branch).await.map_err(refused)?;
        let number = match github.existing(&place.branch).await.map_err(refused)? {
            Some(number) => number,
            None => (github
                .create(&place.branch, &place.base, &title, &body)
                .await)
                .map_err(refused)?,
        };
        let read = (github.read(number, tip, Duration::ZERO).await).map_err(refused)?;
        self.inner.store.insert_pull(place, tip, &read).await?;
        tracing::info!(branch = %place.branch, number, "runs.pull_request_opened");
        Ok(())
    }

    fn task_title(&self, plan: &Plan, task: u32) -> String {
        (plan.tasks.iter())
            .find(|t| t.content.number == task)
            .map_or_else(|| plan.title.clone(), |t| t.content.title.clone())
    }

    /// The pull request's text: the plan's goal, what each task did and the checks that ran,
    /// under the headings of the repository's own template when it has one.
    async fn pull_text(&self, place: &Place, plan: &Plan) -> Result<String, RunsError> {
        let mut changes = String::new();
        let mut checks: Vec<String> = Vec::new();
        let mut done = self.inner.store.committed_in(&place.id).await?;
        done.reverse();
        let choices = self.inner.store.plan_choices(&plan.plan_id).await?;
        for task in &plan.tasks {
            let content = &task.content;
            if choices.own_task(content.number) != place.task {
                continue;
            }
            let label = TaskLabel(content.number);
            changes.push_str(&format!("- **{label} {}**", content.title.trim()));
            // Its first commit's report tells the work; what came after mended it.
            let report = (done.iter().find(|a| a.task == content.number))
                .and_then(|attempt| attempt.report.as_deref());
            if let Some(report) = report.and_then(first_paragraph) {
                changes.push_str(&format!(": {report}"));
            }
            changes.push('\n');
            for check in content.contract.iter().flat_map(|c| &c.checks) {
                let line = format!("- `{}`", check.run.join(" "));
                if !check.run.is_empty() && !checks.contains(&line) {
                    checks.push(line);
                }
            }
        }
        let checks = match checks.is_empty() {
            true => "No task of this plan names a check.".to_string(),
            false => format!(
                "The checks the plan's tasks name, which Shadows ran on this branch:\n\n{}",
                checks.join("\n")
            ),
        };
        let goal = plan.goal.trim().to_string();
        let template = template(Path::new(&self.folder(&place.project()).await?)).await;
        Ok(fill(
            template.as_deref(),
            &goal,
            changes.trim_end(),
            &checks,
        ))
    }

    /// One executor for the checks that failed, with the end of their logs. One that fails on
    /// the base branch as well is not this plan's.
    async fn mend_checks(
        &self,
        place: &Place,
        read: &PullRequestRead,
        github: &GitHub,
    ) -> Result<(), RunsError> {
        let failed: Vec<&PullCheck> = (read.checks.iter())
            .filter(|check| check.state == CheckState::Failed)
            .collect();
        let names = |checks: &[&PullCheck]| {
            let names: Vec<&str> = checks.iter().map(|check| check.name.as_str()).collect();
            names.join(", ")
        };
        let refused = RunsError::BranchRefused;
        github.fetch(&place.base).await.map_err(refused)?;
        let git = Git::at(&self.folder(&place.project()).await?);
        let base = git
            .commit(&github.base_ref(place))
            .await
            .unwrap_or_default();
        let broken = github.failing_at(&base).await.unwrap_or_default();
        let ours: Vec<&PullCheck> = (failed.iter().copied())
            .filter(|check| !broken.contains(&check.name))
            .collect();
        if ours.is_empty() {
            return Err(refused(format!(
                "These checks fail on {} too, so nobody was sent to fix them here: {}.",
                place.base,
                names(&failed)
            )));
        }
        if place.repairs >= REPAIRS_MAX {
            return Err(refused(format!(
                "{REPAIRS_MAX} executors in a row could not make these checks pass: {}. Look at \
                 them, or merge anyway.",
                names(&ours)
            )));
        }
        let mut logs = Vec::new();
        for check in &ours {
            logs.push((check.name.clone(), github.failed_log(check).await));
        }
        self.repair(place, Repair::Checks { logs }).await
    }

    /// The pull request is merged, by Shadows or by the person on GitHub: this machine's base
    /// branch follows and the branch ends.
    async fn merged_on_github(
        &self,
        place: &Place,
        read: &PullRequestRead,
        github: &GitHub,
    ) -> Result<(), RunsError> {
        let git = Git::at(&self.folder(&place.project()).await?);
        let mut note = None;
        let checking = self.checking_lock(&place.project()).await;
        let _checking = checking.lock().await;
        let _claim = self.claim_all(&place.project()).await;
        if let Err(error) = self.follow_base(&git, place, github).await {
            note = Some(format!(
                "It is merged on GitHub, but {} on this machine was not brought up to date: \
                 {error}",
                place.base
            ));
        }
        self.end_place(place, read.merged_sha.clone().or(Some(String::new())), note)
            .await
    }

    async fn follow_base(&self, git: &Git, place: &Place, github: &GitHub) -> Result<(), String> {
        github.fetch(&place.base).await?;
        let (here, there) = (place.base_ref(), github.base_ref(place));
        let here = git.commit(&here).await.ok_or("it is not here")?;
        let there = git.commit(&there).await.ok_or("GitHub's is not here")?;
        if git.reaches(&here, &there).await {
            return Ok(());
        }
        if !git.reaches(&there, &here).await {
            return Err("it holds commits that GitHub does not".into());
        }
        git.advance(&place.base, &here, &there).await
    }

    /// Sends the comments nobody sent yet to an executor: the person asked for it.
    pub(crate) async fn send_comments(&self, place: &Place) -> Result<(), RunsError> {
        let pull = self.inner.store.pull(&place.id).await?;
        let pull = pull.ok_or_else(|| {
            RunsError::BranchRefused("The branch has no pull request yet.".into())
        })?;
        let comments = pull.unsent();
        let until = comments.iter().map(|comment| comment.at.clone()).max();
        self.repair(place, Repair::Comments { comments }).await?;
        self.inner.store.comments_sent(place, until).await
    }

    /// Takes the next step of every branch with a pull request, as the clock would.
    #[cfg(feature = "test-support")]
    pub async fn read_pull_requests_for_test(&self) {
        for pull in self.inner.store.pulls_to_read().await.unwrap_or_default() {
            self.go_on(&pull.place_id).await;
        }
    }

    /// Reads the open pull requests again and again, each as often as something is expected of
    /// it, for as long as the service lives.
    pub(crate) fn follow_pull_requests(&self) {
        let inner = Arc::downgrade(&self.inner);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(10)).await;
                let Some(inner) = inner.upgrade() else {
                    return;
                };
                let runs = Runs { inner };
                match runs.inner.store.pulls_to_read().await {
                    Ok(pulls) => {
                        for pull in pulls.into_iter().filter(Pull::is_due) {
                            runs.go_on(&pull.place_id).await;
                        }
                    }
                    Err(error) => tracing::warn!(%error, "runs.pull_requests_unread"),
                }
            }
        });
    }
}

impl GitHub {
    /// The base branch as GitHub had it when it was last fetched.
    pub(crate) fn base_ref(&self, place: &Place) -> String {
        format!("refs/remotes/{}/{}", self.remote, place.base)
    }
}

impl Pull {
    pub(crate) fn since_push(&self) -> Duration {
        elapsed(&self.pushed_at)
    }

    fn is_due(&self) -> bool {
        let expected = self.merging
            || match self.read.checks_state {
                ChecksState::Waiting | ChecksState::Running => true,
                // An executor is sent as soon as nobody has to look first.
                ChecksState::Failed => !self.stopped,
                ChecksState::Passed | ChecksState::None => false,
            };
        elapsed(&self.read_at) >= if expected { SOON } else { LATER }
    }
}

/// How long ago `at` was; nothing for a time that cannot be read.
fn elapsed(at: &str) -> Duration {
    let (Ok(then), Ok(now)) = (Storage::instant(at), Storage::instant(&Storage::now())) else {
        return Duration::ZERO;
    };
    Duration::from_nanos(u64::try_from(now - then).unwrap_or_default())
}

/// The first paragraph of a report on one line, cut at a readable length.
fn first_paragraph(report: &str) -> Option<String> {
    let first = report.split("\n\n").find(|part| !part.trim().is_empty())?;
    let line = first.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(match line.char_indices().nth(REPORT_SHOWN) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    })
}

/// The repository's pull request template, where GitHub looks for one.
async fn template(root: &Path) -> Option<String> {
    let top = Git::at(root).run(&["rev-parse", "--show-toplevel"]).await;
    let top = String::from_utf8_lossy(&top.ok()?).trim().to_string();
    for folder in [".github", "", "docs"] {
        let Ok(mut entries) = tokio::fs::read_dir(Path::new(&top).join(folder)).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name == "pull_request_template.md"
                && entry.metadata().await.is_ok_and(|m| m.len() < 64 * 1024)
            {
                return tokio::fs::read_to_string(entry.path()).await.ok();
            }
        }
    }
    None
}

/// The text under the template's headings: what fits a heading by its name goes there, the
/// template's own words stay under the others, and what found no heading is added.
fn fill(template: Option<&str>, goal: &str, changes: &str, checks: &str) -> String {
    let mut parts = [
        (
            Some(goal),
            "Goal",
            &[
                "summary",
                "why",
                "what",
                "description",
                "goal",
                "motivation",
            ][..],
        ),
        (
            Some(changes),
            "Changes",
            &["change", "what", "detail", "how"][..],
        ),
        (Some(checks), "Checks", &["test", "check", "verif"][..]),
    ];
    let mut out = String::new();
    let mut in_comment = false;
    let mut filled = false;
    for line in template.unwrap_or_default().lines() {
        if line.starts_with('#') {
            out.push_str(&format!("{line}\n\n"));
            let name = line.trim_start_matches('#').to_lowercase();
            let fits = (parts.iter_mut())
                .find(|(text, _, names)| text.is_some() && names.iter().any(|n| name.contains(n)));
            filled = fits.is_some();
            if let Some((text, _, _)) = fits {
                out.push_str(&format!("{}\n\n", text.take().unwrap_or_default()));
            }
            continue;
        }
        // A comment tells the writer what to write.
        let starts = line.contains("<!--");
        let hidden = in_comment || starts;
        in_comment = hidden && !line.contains("-->");
        if !hidden && !filled {
            out.push_str(&format!("{line}\n"));
        }
    }
    for (text, title, _) in parts {
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            out = format!("{}\n\n## {title}\n\n{text}\n", out.trim_end());
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn the_repositorys_template_keeps_its_headings() {
        let template =
            "## What changed\n<!-- say it -->\n\n## Testing\n\n## Checklist\n- [ ] Docs\n";
        let text = fill(
            Some(template),
            "Sell books.",
            "- **T1 Shop**",
            "- `npm test`",
        );
        assert_eq!(
            text,
            "## What changed\n\nSell books.\n\n## Testing\n\n- `npm test`\n\n## Checklist\n\n\
             - [ ] Docs\n\n## Changes\n\n- **T1 Shop**"
        );
    }
}
