//! One job: asking GitHub about a branch through the person's own `gh` and `git`, signed in as
//! they are. No token is read, asked for or kept. What GitHub answers (logs, comments, text) is
//! data somebody else may have written: nothing here follows it.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::git::Git;
use crate::model_branch::{
    CheckState, ChecksState, PullCheck, PullComment, PullRequestRead, PullRequestState,
};

/// The longest one answer from GitHub is waited for.
const LIMIT: Duration = Duration::from_secs(120);
/// The longest a push is: the person's own checks before it may run their tests.
const PUSH_LIMIT: Duration = Duration::from_secs(900);
/// How long a repository known to be reachable is not asked about again, and one that was not.
const KNOWN_FOR: Duration = Duration::from_secs(600);
const UNKNOWN_FOR: Duration = Duration::from_secs(30);
/// After a push GitHub takes a while to say which checks will run.
const CHECKS_APPEAR: Duration = Duration::from_secs(60);
/// What is kept of a failed job's log, from its end, and of one comment.
const LOG_KEPT: usize = 8_000;
const COMMENT_KEPT: usize = 4_000;

/// A project's repository on GitHub.
#[derive(Debug, Clone)]
pub(crate) struct GitHub {
    /// `host/owner/name`, as `gh --repo` takes it.
    pub(crate) repo: String,
    host: String,
    path: String,
    /// The remote's name in the project's repository.
    pub(crate) remote: String,
    gh: PathBuf,
    folder: PathBuf,
}

/// What was last found of one project: its repository, or why there is none to use.
pub(crate) type Known = (Instant, Result<GitHub, String>);

pub(crate) fn still_known(known: &Known) -> bool {
    let long = match known.1 {
        Ok(_) => KNOWN_FOR,
        Err(_) => UNKNOWN_FOR,
    };
    known.0.elapsed() < long
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    number: u32,
    url: String,
    title: String,
    state: String,
    head_ref_oid: String,
    #[serde(default)]
    mergeable: String,
    merge_commit: Option<Commit>,
    #[serde(default)]
    status_check_rollup: Option<Vec<Rollup>>,
    #[serde(default)]
    comments: Vec<Said>,
    #[serde(default)]
    reviews: Vec<Said>,
}

#[derive(Deserialize)]
struct Commit {
    oid: String,
}

/// A check run, or a status another service set.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rollup {
    name: Option<String>,
    context: Option<String>,
    workflow_name: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    state: Option<String>,
    details_url: Option<String>,
    target_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Said {
    #[serde(default)]
    id: String,
    author: Option<Author>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    url: Option<String>,
    created_at: Option<String>,
    submitted_at: Option<String>,
}

#[derive(Deserialize)]
struct Author {
    login: String,
}

/// A comment on a line, as the API gives it.
#[derive(Deserialize)]
struct LineComment {
    id: u64,
    user: Option<Author>,
    #[serde(default)]
    body: String,
    path: Option<String>,
    line: Option<u32>,
    html_url: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct CheckRuns {
    #[serde(default)]
    check_runs: Vec<CheckRun>,
}

#[derive(Deserialize)]
struct CheckRun {
    name: String,
    conclusion: Option<String>,
}

impl GitHub {
    /// The GitHub repository of the project in `folder`, or why there is none to use.
    pub(crate) async fn of(folder: &Path, gh: Option<PathBuf>) -> Result<Self, String> {
        let git = Git::at(folder);
        let remotes = git.run(&["remote"]).await?;
        let remotes = String::from_utf8_lossy(&remotes).into_owned();
        let mut names: Vec<&str> = remotes.lines().map(str::trim).collect();
        names.sort_by_key(|name| *name != "origin");
        let remote = *names
            .first()
            .ok_or("The repository has no remote, so everything stays on this machine.")?;
        // The address as the person wrote it, before any `insteadOf` of theirs.
        let url = (git
            .run(&["config", "--get", &format!("remote.{remote}.url")])
            .await)?;
        let url = String::from_utf8_lossy(&url).trim().to_string();
        let (host, path) =
            address(&url).ok_or("The remote is not a repository on GitHub.".to_string())?;
        let gh = gh
            .or_else(|| {
                let path = std::env::var_os("PATH").unwrap_or_default();
                shadows_process::find_command("gh", &path)
            })
            .ok_or("GitHub's `gh` is not installed on this machine.")?;
        let found = Self {
            repo: format!("{host}/{path}"),
            remote: remote.to_string(),
            folder: folder.to_path_buf(),
            host,
            path,
            gh,
        };
        found
            .gh(&["auth", "status", "--hostname", &found.host])
            .await
            .map_err(|_| match found.host.as_str() {
                "github.com" => {
                    "`gh` is not signed in: run `gh auth login` once in a terminal.".to_string()
                }
                host => format!("`gh` is not signed in to {host}, or it is not GitHub."),
            })?;
        Ok(found)
    }

    /// Runs `gh args`, answering what it printed.
    async fn gh(&self, args: &[&str]) -> Result<String, String> {
        let mut env = person_env();
        for (name, value) in [
            ("GH_PROMPT_DISABLED", "1"),
            ("GH_NO_UPDATE_NOTIFIER", "1"),
            ("GH_PAGER", "cat"),
            ("NO_COLOR", "1"),
        ] {
            env.push((name.into(), value.into()));
        }
        let program = self.gh.to_string_lossy().into_owned();
        let args = args.iter().map(|arg| arg.to_string()).collect();
        let out = crate::command::run(&program, args, &self.folder, env, LIMIT).await?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// Runs a git call that reaches the remote, as the person would in their terminal.
    async fn git(&self, args: &[&str], limit: Duration) -> Result<(), String> {
        let args = args.iter().map(|arg| arg.to_string()).collect();
        let mut env = person_env();
        env.push(("GIT_TERMINAL_PROMPT".into(), "0".into()));
        crate::command::run("git", args, &self.folder, env, limit)
            .await
            .map(|_| ())
    }

    /// Pushes the branch as it is; one that moved on GitHub meanwhile is refused, never forced.
    /// The person's own pre-push checks run, as they would in their terminal.
    pub(crate) async fn push(&self, branch: &str) -> Result<(), String> {
        let spec = format!("refs/heads/{branch}:refs/heads/{branch}");
        self.git(&["push", &self.remote, &spec], PUSH_LIMIT)
            .await
            .map_err(|error| format!("{branch} could not be pushed: {error}"))
    }

    pub(crate) async fn fetch(&self, base: &str) -> Result<(), String> {
        let spec = format!("+refs/heads/{base}:refs/remotes/{}/{base}", self.remote);
        self.git(&["fetch", "--no-tags", &self.remote, &spec], LIMIT)
            .await
            .map_err(|error| format!("{base} could not be read from GitHub: {error}"))
    }

    /// The open pull request of `branch`, if there is one; its number.
    pub(crate) async fn existing(&self, branch: &str) -> Result<Option<u32>, String> {
        #[derive(Deserialize)]
        struct Row {
            number: u32,
        }
        let out = self
            .gh(&[
                "pr", "list", "--repo", &self.repo, "--head", branch, "--state", "open", "--json",
                "number",
            ])
            .await?;
        let rows: Vec<Row> = serde_json::from_str(&out).map_err(|e| e.to_string())?;
        Ok(rows.first().map(|row| row.number))
    }

    /// Opens a pull request and answers its number.
    pub(crate) async fn create(
        &self,
        branch: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u32, String> {
        let file = std::env::temp_dir().join(format!("shadows-pr-{}.md", uuid::Uuid::new_v4()));
        (tokio::fs::write(&file, body).await).map_err(|error| error.to_string())?;
        let path = file.to_string_lossy().into_owned();
        let made = self
            .gh(&[
                "pr",
                "create",
                "--repo",
                &self.repo,
                "--head",
                branch,
                "--base",
                base,
                "--title",
                title,
                "--body-file",
                &path,
            ])
            .await;
        let _ = tokio::fs::remove_file(&file).await;
        let out = made.map_err(|error| format!("The pull request was not opened: {error}"))?;
        (out.split_whitespace().rev())
            .find_map(|word| word.rsplit_once("/pull/")?.1.parse().ok())
            .ok_or_else(|| format!("`gh pr create` named no pull request: {}", out.trim()))
    }

    /// The pull request as it stands, its checks and what was said on it.
    pub(crate) async fn read(
        &self,
        number: u32,
        pushed: &str,
        since_push: Duration,
    ) -> Result<PullRequestRead, String> {
        let number_text = number.to_string();
        let out = self
            .gh(&[
                "pr",
                "view",
                &number_text,
                "--repo",
                &self.repo,
                "--json",
                "number,url,title,state,headRefOid,mergeable,mergeCommit,statusCheckRollup,\
                 comments,reviews",
            ])
            .await?;
        let view: View = serde_json::from_str(&out).map_err(|e| format!("gh pr view: {e}"))?;
        let api = format!("repos/{}/pulls/{number}/comments?per_page=100", self.path);
        let lines = self.gh(&["api", "--hostname", &self.host, &api]).await?;
        let lines: Vec<LineComment> =
            serde_json::from_str(&lines).map_err(|e| format!("gh api comments: {e}"))?;
        let checks: Vec<PullCheck> = (view.status_check_rollup.unwrap_or_default().into_iter())
            .map(Rollup::check)
            .collect();
        let any = |state: CheckState| checks.iter().any(|check| check.state == state);
        let checks_state = if view.head_ref_oid != pushed {
            // GitHub still speaks of the commit before the push.
            ChecksState::Waiting
        } else if any(CheckState::Running) {
            ChecksState::Running
        } else if any(CheckState::Failed) {
            ChecksState::Failed
        } else if !checks.is_empty() {
            ChecksState::Passed
        } else if since_push < CHECKS_APPEAR {
            ChecksState::Waiting
        } else {
            ChecksState::None
        };
        let mut comments: Vec<PullComment> = (view.comments.into_iter())
            .chain(view.reviews)
            .filter(|said| !said.body.trim().is_empty())
            .map(Said::comment)
            .chain(lines.into_iter().map(LineComment::comment))
            .collect();
        comments.sort_by(|a, b| (&a.at, &a.id).cmp(&(&b.at, &b.id)));
        Ok(PullRequestRead {
            number: view.number,
            url: view.url,
            title: view.title,
            state: match view.state.as_str() {
                "MERGED" => PullRequestState::Merged,
                "CLOSED" => PullRequestState::Closed,
                _ => PullRequestState::Open,
            },
            conflicts: view.mergeable == "CONFLICTING",
            merged_sha: view.merge_commit.map(|commit| commit.oid),
            checks_state,
            checks,
            comments,
        })
    }

    /// Merges the pull request, only while its head is `head`.
    pub(crate) async fn merge(&self, number: u32, squash: bool, head: &str) -> Result<(), String> {
        let how = if squash { "--squash" } else { "--merge" };
        self.gh(&[
            "pr",
            "merge",
            &number.to_string(),
            "--repo",
            &self.repo,
            how,
            "--match-head-commit",
            head,
        ])
        .await
        .map(|_| ())
        .map_err(|error| format!("GitHub did not merge the pull request: {error}"))
    }

    /// The end of the failed steps' log of a check, when GitHub Actions ran it.
    pub(crate) async fn failed_log(&self, check: &PullCheck) -> Option<String> {
        let url = check.url.as_deref()?;
        let after = url.split_once("/actions/runs/")?.1;
        let mut parts = after.split('/');
        let run = parts.next().filter(|id| digits(id))?;
        let job = match (parts.next(), parts.next()) {
            (Some("job"), Some(job)) => job.split(['?', '#']).next().filter(|id| digits(id)),
            _ => None,
        };
        let mut args = vec!["run", "view", run, "--repo", &self.repo, "--log-failed"];
        if let Some(job) = job {
            args.extend(["--job", job]);
        }
        match self.gh(&args).await {
            Ok(log) => Some(last_of(&log, LOG_KEPT)),
            Err(error) => {
                tracing::warn!(%error, "runs.failed_log_unread");
                None
            }
        }
    }

    /// The names of the checks that fail on `commit` too, the base branch's newest.
    pub(crate) async fn failing_at(&self, commit: &str) -> Result<Vec<String>, String> {
        let api = format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            self.path
        );
        let out = self.gh(&["api", "--hostname", &self.host, &api]).await?;
        let runs: CheckRuns = serde_json::from_str(&out).map_err(|e| e.to_string())?;
        Ok((runs.check_runs.into_iter())
            .filter(|run| run.conclusion.as_deref() == Some("failure"))
            .map(|run| run.name)
            .collect())
    }
}

impl Rollup {
    fn check(self) -> PullCheck {
        // A check run has a status and, once completed, a conclusion; a status has a state.
        let done = self.status.as_deref().is_none_or(|s| s == "COMPLETED");
        let said = self.conclusion.filter(|c| !c.is_empty()).or(self.state);
        let state = match said.as_deref() {
            _ if !done => CheckState::Running,
            Some("SUCCESS") => CheckState::Passed,
            Some("SKIPPED" | "NEUTRAL") => CheckState::Skipped,
            Some("PENDING" | "EXPECTED") | None => CheckState::Running,
            Some(_) => CheckState::Failed,
        };
        let name = self.name.or(self.context).unwrap_or_default();
        PullCheck {
            workflow: self.workflow_name.filter(|name| !name.is_empty()),
            name,
            state,
            url: self.details_url.or(self.target_url),
        }
    }
}

impl Said {
    fn comment(self) -> PullComment {
        PullComment {
            id: self.id,
            author: self.author.map_or_else(|| "ghost".into(), |a| a.login),
            body: cut(self.body),
            path: None,
            line: None,
            url: self.url,
            at: self.submitted_at.or(self.created_at).unwrap_or_default(),
            sent: false,
        }
    }
}

impl LineComment {
    fn comment(self) -> PullComment {
        PullComment {
            id: self.id.to_string(),
            author: self.user.map_or_else(|| "ghost".into(), |a| a.login),
            body: cut(self.body),
            path: self.path,
            line: self.line,
            url: self.html_url,
            at: self.created_at,
            sent: false,
        }
    }
}

fn cut(body: String) -> String {
    match body.char_indices().nth(COMMENT_KEPT) {
        Some((at, _)) => format!("{} [cut]", &body[..at]),
        None => body,
    }
}

/// The end of `text`, `most` bytes at the most, from the start of a line.
fn last_of(text: &str, most: usize) -> String {
    let text = text.trim_end();
    if text.len() <= most {
        return text.to_string();
    }
    let from = text.ceil_char_boundary(text.len() - most);
    let tail = &text[from..];
    let tail = tail.split_once('\n').map_or(tail, |(_, rest)| rest);
    format!("[cut: only the end]\n{tail}")
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// The daemon's own environment, less what Shadows and Claude Code set in it: `gh` and `git`
/// find the person's sign-in the way they do in a terminal.
fn person_env() -> Vec<(String, String)> {
    std::env::vars()
        .filter(|(name, _)| !name.starts_with("SHADOWS_") && !name.starts_with("CLAUDE"))
        .collect()
}

/// The host and `owner/name` of a remote's address, in any form git takes.
fn address(url: &str) -> Option<(String, String)> {
    let rest = match url.split_once("://") {
        Some(("https" | "http" | "ssh" | "git" | "git+ssh", rest)) => rest.to_string(),
        Some(_) => return None,
        // `git@github.com:owner/name`; a path on this disk has no host.
        None => {
            let (host, path) = url.split_once(':')?;
            if host.contains('/') || host.contains('\\') || host.len() < 2 {
                return None;
            }
            format!("{host}/{path}")
        }
    };
    let (host, path) = rest.split_once('/')?;
    let host = host.rsplit('@').next()?.split(':').next()?.to_lowercase();
    // GitHub also answers SSH on its HTTPS port, under another name.
    let host = match host.as_str() {
        "ssh.github.com" | "www.github.com" => "github.com".to_string(),
        _ => host,
    };
    let path = path.trim_matches('/').trim_end_matches(".git");
    let (owner, name) = path.split_once('/')?;
    (!owner.is_empty() && !name.is_empty() && !name.contains('/'))
        .then(|| (host, format!("{owner}/{name}")))
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn a_remote_is_read_in_every_form_git_takes() {
        let acme = Some(("github.com".to_string(), "acme/app".to_string()));
        for url in [
            "https://github.com/acme/app.git",
            "https://me@github.com/acme/app",
            "git@github.com:acme/app.git",
            "ssh://git@ssh.github.com:443/acme/app.git",
        ] {
            assert_eq!(address(url), acme, "{url}");
        }
        for local in [
            "/srv/git/app.git",
            "../app.git",
            "C:\\git\\app",
            "file:///x/y/z",
        ] {
            assert_eq!(address(local), None, "{local}");
        }
    }
}
