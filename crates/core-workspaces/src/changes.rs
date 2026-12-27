//! One job: what a work changed since its base, for a person who decides about it.
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use codebase::FileDifference;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::folder;
use crate::git::{Git, Logged, made_here};
use crate::keep::signed_by_agent;
use crate::model::{
    Workspace, WorkspaceChanges, WorkspaceCommit, WorkspaceId, WorkspaceState, Writer, WrittenFile,
};

impl Workspaces {
    /// What the work changed since its base, who wrote it, and what is not committed.
    pub async fn changes(&self, id: &WorkspaceId) -> Result<WorkspaceChanges, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let git = self.git(&work.project_id, &work.project_top);
        let (end, tip) = self.ends(&git, &work).await?;
        let known = self.inner.store.writers(id).await?;
        let mut writers: HashMap<String, Vec<Writer>> = HashMap::new();
        let mut commits = Vec::new();
        let unsaved = async {
            match Self::has_folder(&work) {
                true => self.uncommitted(&work).await,
                false => Ok(Default::default()),
            }
        };
        // Three questions that do not wait for each other: starting Git is most of their time.
        let (logged, changed, unsaved) = tokio::join!(
            git.log(&work.base, &end),
            git.changed(&work.base, &end),
            unsaved
        );
        let (uncommitted, not_kept) = unsaved?;
        let (brought_in, logged): (Vec<_>, Vec<_>) = logged?.into_iter().partition(made_here);
        for commit in logged {
            let writer = (known.get(&commit.commit).cloned())
                .or_else(|| signed_by_agent(&commit))
                .unwrap_or(Writer::Unknown);
            let Logged {
                commit,
                at,
                subject,
                files,
                ..
            } = commit;
            for path in files {
                let of = writers.entry(path).or_default();
                if !of.contains(&writer) {
                    of.push(writer.clone());
                }
            }
            commits.push(WorkspaceCommit {
                commit,
                subject,
                at,
                writer,
            });
        }
        let files = (changed?.into_iter())
            .map(|file| WrittenFile {
                writers: writers
                    .remove(&file.path)
                    .unwrap_or_else(|| vec![Writer::Unknown]),
                file,
            })
            .collect();
        let left_out = match end == tip {
            true => Vec::new(),
            false => (git.changed(&end, &tip).await?.into_iter())
                .map(|file| file.path)
                .collect(),
        };
        let loss_review = Self::loss_review(&work, &not_kept).await?;
        Ok(WorkspaceChanges {
            loss_review,
            files,
            commits,
            brought_in: brought_in.into_iter().map(|logged| logged.commit).collect(),
            left_out,
            uncommitted,
            not_kept,
        })
    }

    /// The commits of the work that Shadows made of what the person wrote in its folder.
    pub async fn commits_of_person(
        &self,
        id: &WorkspaceId,
    ) -> Result<BTreeSet<String>, WorkspacesError> {
        let known = self.inner.store.writers(id).await?;
        let theirs = known.into_iter().filter(|(_, by)| *by == Writer::Person);
        Ok(theirs.map(|(commit, _)| commit).collect())
    }

    /// How one file, named as `changes` names it, differs from the work's base: with what is
    /// not committed yet while the work goes on, and as it ended after that.
    pub async fn difference(
        &self,
        id: &WorkspaceId,
        path: &str,
    ) -> Result<FileDifference, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let code = &self.inner.code;
        let project = Path::new(&work.project_top);
        let (end, tip) = self
            .ends(&self.git(&work.project_id, project), &work)
            .await?;
        // While a run has the folder, its files may not be the work's.
        let whole = Self::has_folder(&work) && !self.is_lent(id);
        if end == tip && work.state.live() && whole {
            let top = Path::new(&work.top);
            let project = &work.project_id;
            return Ok(code
                .difference_since(project, top, &work.base, path)
                .await?);
        }
        Ok(code
            .difference_between(project, &work.base, &end, path)
            .await?)
    }

    /// The commit the work stands for, and the last of its branch: the same one unless
    /// something was written after the result.
    async fn ends(&self, git: &Git, work: &Workspace) -> Result<(String, String), WorkspacesError> {
        let tip = self.tip(git, work).await?;
        let end = match (&work.result, work.state) {
            (Some(_), WorkspaceState::Ready) => self.result_now(git, work, tip.clone()).await?,
            (Some(result), _) => git.commit(result).await?.unwrap_or_else(|| tip.clone()),
            (None, _) => tip.clone(),
        };
        Ok((end, tip))
    }

    /// The last commit of the work, wherever it is still held.
    async fn tip(&self, git: &Git, work: &Workspace) -> Result<String, WorkspacesError> {
        let kept = work.deleted.as_ref().and_then(|kept| kept.kept_ref.clone());
        let branch = format!("refs/heads/{}", work.branch);
        for name in [Some(branch), kept, work.result.clone()]
            .into_iter()
            .flatten()
        {
            if let Some(tip) = git.commit(&name).await? {
                return Ok(tip);
            }
        }
        Ok(work.base.clone())
    }

    /// The work's uncommitted files, and what deleting its folder would lose: ignored files
    /// that are not a plain copy of the project's own, and repositories made inside.
    pub(crate) async fn uncommitted(
        &self,
        work: &Workspace,
    ) -> Result<(Vec<String>, Vec<String>), WorkspacesError> {
        let (mut files, mut lost) = (Vec::new(), Vec::new());
        let out = self.out_now(&work.id);
        for one in self.git(&work.project_id, &work.top).unsaved(true).await? {
            match one.ignored() || one.nested() {
                true => lost.push(one.path),
                false if out.contains(&one.path) => {}
                false => files.push(one.path),
            }
        }
        let (top, project) = (work.top.clone(), work.project_top.clone());
        let lost = folder::blocking(move || {
            let (top, project) = (Path::new(&top), Path::new(&project));
            lost.retain(|path| !folder::same(&top.join(path), &project.join(path)));
            lost
        });
        Ok((files, lost.await.map_err(WorkspacesError::Git)?))
    }

    // Keep names and content out of the DELETE URL. The preview is bound to
    // the workspace and visible paths, size and modification time. Do not
    // follow a link, load a secret or recursively open nested repositories.
    pub(crate) async fn loss_review(
        work: &Workspace,
        paths: &[String],
    ) -> Result<Option<String>, WorkspacesError> {
        if paths.is_empty() {
            return Ok(None);
        }
        let (root, id, mut paths) = (work.top.clone(), work.id.clone(), paths.to_vec());
        folder::blocking(move || -> std::io::Result<_> {
            paths.sort();
            let mut rows = Vec::with_capacity(paths.len());
            for path in paths {
                let info =
                    std::fs::symlink_metadata(Path::new(&root).join(path.trim_end_matches('/')))?;
                rows.push((
                    path,
                    info.len(),
                    info.modified()?,
                    info.is_dir(),
                    info.is_symlink(),
                ));
            }
            let fields = serde_json::to_value((&id, rows)).map_err(std::io::Error::other)?;
            Ok(Some(core_db::CommandContext::fingerprint(
                "workspace.loss",
                &fields,
            )))
        })
        .await
        .map_err(WorkspacesError::Git)?
        .map_err(|error| WorkspacesError::Git(error.to_string()))
    }
}
