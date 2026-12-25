//! One job: bringing the person's branch into a work that no longer combines with it.
//!
//! The work's folder then holds both versions of what they both changed, with Git's marks
//! between them, so whoever goes on in it can settle them there. The work begins at the person's
//! commit since: what it changes is told against that, and nothing of theirs is called its own.
use std::collections::BTreeSet;
use std::path::Path;

use crate::checkout::Passage;
use crate::error::WorkspacesError;
use crate::git::{Clash, Entry, Git, Merged};
use crate::keep::WORKING;
use crate::marks::Marks;
use crate::model::{BroughtIn, Held, Workspace, WorkspaceId, Writer};
use crate::prepare::kept_name;
use crate::seam::Step;
use crate::store::Bringing;
use crate::{Workspaces, short};

impl Workspaces {
    /// Before a work goes on: when it changes the same lines as the person's branch, the branch
    /// is brought into it. When the two combine nothing happens, wherever the branch is: a
    /// folder that changes for no need is in the way of who works there, and the checks run on
    /// the combined files all the same. The caller has the repository's lock.
    pub(crate) async fn bring_in(&self, work: &Workspace) -> Result<(), WorkspacesError> {
        if work.deleting || !WORKING.contains(&work.state) || !Path::new(&work.top).is_dir() {
            return Ok(());
        }
        let git = self.git(&work.project_id, &work.project_top);
        let head = git.commit("HEAD").await?;
        let Some(head) = head.filter(|head| *head != work.base) else {
            return Ok(());
        };
        let theirs = match self.base(&git, &head, &work.stands_on).await {
            // What it stands on is not finished, or is in a conflict of its own: that one is
            // settled first, and `prepare` names it.
            Err(
                WorkspacesError::NotReady { .. }
                | WorkspacesError::TakenOut { .. }
                | WorkspacesError::BaseConflict { .. },
            ) => return Ok(()),
            base => base?,
        };
        let own = self.keep_locked(work, Writer::Person).await?.tip;
        // It holds both versions already, and nobody has settled them.
        if !self.unsettled(&git, work, &own).await?.is_empty() {
            return Ok(());
        }
        let Merged::Conflict(clash) = git.combine(&own, &theirs, None).await? else {
            return Ok(());
        };
        let brought = Self::both_in_one(&git, work, own, theirs, clash).await?;
        self.take_in(work, brought).await
    }

    /// One commit with both versions: Git's marks where it could write them, and the person's
    /// version of a file it cannot mark, such as an image or one that a side deleted.
    async fn both_in_one(
        git: &Git,
        work: &Workspace,
        own: String,
        theirs: String,
        clash: Clash,
    ) -> Result<BroughtIn, WorkspacesError> {
        let marks = Marks {
            own: &own,
            theirs: &theirs,
        };
        let name = |path: &String| format!("{}:{path}", clash.tree);
        let texts: Vec<String> = clash.files.keys().map(name).collect();
        let texts = git.contents(&texts).await?;
        let (mut both, mut taken) = (Vec::new(), Vec::new());
        let mut set: Vec<(&str, Option<&Entry>)> = Vec::new();
        for ((path, sides), text) in clash.files.iter().zip(texts) {
            if text.is_some_and(|text| marks.are_in(&text)) {
                both.push(path.clone());
                continue;
            }
            // A name only the work has is no version of anything of the person's.
            let theirs = sides[2].as_ref();
            if theirs.is_some() || sides[0].is_some() {
                set.push((path, theirs));
            }
            if sides.iter().flatten().count() > 1 {
                taken.push(path.clone());
            }
        }
        let tree = match set.is_empty() {
            true => clash.tree.clone(),
            false => git.with_entries(&clash.tree, &set).await?,
        };
        let id = short(work.id.as_str());
        let message = format!("Bring the person's branch into work {id}");
        let commit = git.record(&tree, &[&own, &theirs], &message, None).await?;
        Ok(BroughtIn {
            own,
            theirs,
            commit,
            both,
            taken,
            settled: false,
        })
    }

    /// Moves the work's branch and folder to the commit that holds both.
    async fn take_in(&self, work: &Workspace, brought: BroughtIn) -> Result<(), WorkspacesError> {
        let git = self
            .git(&work.project_id, &work.top)
            .with_their_long_paths();
        let passage = Self::into(&git, work, &brought);
        let changes = passage.changes().await?;
        // The folder has nothing uncommitted now: what is left is what Git ignores.
        if let Some(Held::YourEdits { files } | Held::FilesInUse { files }) =
            passage.in_the_way(&changes).await?
        {
            return Err(WorkspacesError::InTheWay { files });
        }
        let bringing = Bringing {
            new_folders: passage.new_folders(&changes),
            line_ends: passage.line_ends(&changes).await?,
            brought,
        };
        self.inner.store.begin_bring_in(&work.id, &bringing).await?;
        self.inner.seam.reached(Step::BringInRecorded).await;
        let said = Self::forward(&git, work.id.as_str(), &bringing.brought.commit).await;
        if said.is_none() {
            self.inner.seam.reached(Step::BroughtIn).await;
        }
        if self.conclude_bring_in(work, &bringing).await? {
            return Ok(());
        }
        Err(WorkspacesError::Git(
            said.unwrap_or_else(|| "it did not move".into()),
        ))
    }

    fn into<'a>(git: &'a Git, work: &'a Workspace, brought: &'a BroughtIn) -> Passage<'a> {
        Passage {
            git,
            top: Path::new(&work.top),
            from: &brought.own,
            to: &brought.commit,
        }
    }

    /// Settles the step by what the work's branch holds. True when it holds both versions now:
    /// then the work is open and begins at the person's commit. Else every file is put back.
    pub(crate) async fn conclude_bring_in(
        &self,
        work: &Workspace,
        bringing: &Bringing,
    ) -> Result<bool, WorkspacesError> {
        let (person, store) = (
            self.git(&work.project_id, &work.project_top),
            &self.inner.store,
        );
        let (brought, name) = (&bringing.brought, kept_name(work.id.as_str()));
        let holds = match person
            .commit(&format!("refs/heads/{}", work.branch))
            .await?
        {
            Some(tip) => person.reaches(&tip, &brought.commit).await?,
            None => false,
        };
        if holds {
            if !bringing.line_ends.is_empty() && Path::new(&work.top).is_dir() {
                let git = self
                    .git(&work.project_id, &work.top)
                    .with_their_long_paths();
                let passage = Self::into(&git, work, brought);
                let changes = passage.changes().await?;
                passage.end_as_before(&changes, &bringing.line_ends).await;
            }
            Self::unnamed(&person, &name).await;
            store.finish_bring_in(&work.id, brought).await?;
            return Ok(true);
        }
        if Path::new(&work.top).is_dir() {
            let git = self
                .git(&work.project_id, &work.top)
                .with_their_long_paths();
            let passage = Self::into(&git, work, brought);
            let files = passage
                .put_back(&bringing.new_folders, &bringing.line_ends)
                .await?;
            if !files.is_empty() {
                return Err(WorkspacesError::Unfinished { files });
            }
        }
        Self::unnamed(&person, &name).await;
        store.drop_bring_in(&work.id).await?;
        Ok(false)
    }

    /// Refuses `commit` as a result of the work while a file in it still holds both versions,
    /// else the work says that they are settled.
    pub async fn settled(&self, id: &WorkspaceId, commit: &str) -> Result<(), WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let git = self.git(&work.project_id, &work.project_top);
        self.must_be_settled(&git, &work, commit).await
    }

    pub(crate) async fn must_be_settled(
        &self,
        git: &Git,
        work: &Workspace,
        commit: &str,
    ) -> Result<(), WorkspacesError> {
        let files = self.unsettled(git, work, commit).await?;
        match (&work.brought_in, files.is_empty()) {
            (Some(brought), false) => Err(WorkspacesError::ConflictMarkers {
                files,
                commit: brought.commit.clone(),
            }),
            (Some(brought), true) if !brought.settled => {
                self.inner.store.settle_both(&work.id).await
            }
            _ => Ok(()),
        }
    }

    /// The files that still hold both versions at `commit`: those with a mark Shadows had Git
    /// write, also under another name, and every one when `commit` does not come after that.
    async fn unsettled(
        &self,
        git: &Git,
        work: &Workspace,
        commit: &str,
    ) -> Result<Vec<String>, WorkspacesError> {
        let Some(brought) = &work.brought_in else {
            return Ok(Vec::new());
        };
        if !git.reaches(commit, &brought.commit).await? {
            let all: BTreeSet<&String> = brought.both.iter().chain(&brought.taken).collect();
            return Ok(all.into_iter().cloned().collect());
        }
        if brought.both.is_empty() {
            return Ok(Vec::new());
        }
        let changes = git.between(&brought.theirs, commit).await?;
        let paths: Vec<&String> = (changes.iter().filter(|change| change.on_disk()))
            .filter(|change| change.new.is_some())
            .filter(|change| change.old.is_none() || brought.both.contains(&change.path))
            .map(|change| &change.path)
            .collect();
        let marked = brought.both.iter().map(|path| (&brought.commit, path));
        let now = paths.iter().map(|path| (commit, *path));
        let names: Vec<String> = (marked.map(|(at, path)| format!("{at}:{path}")))
            .chain(now.map(|(at, path)| format!("{at}:{path}")))
            .collect();
        let mut marked = git.contents(&names).await?;
        let now = marked.split_off(brought.both.len());
        let marks = Marks {
            own: &brought.own,
            theirs: &brought.theirs,
        };
        let is_left = |path: &String, text: &[u8]| {
            let of = brought.both.iter().position(|both| both == path);
            match of.and_then(|at| marked[at].as_ref()) {
                Some(marked) => marks.left_in(text, marked),
                None => marks.are_in(text),
            }
        };
        let left = (paths.into_iter().zip(now))
            .filter(|(path, text)| text.as_ref().is_some_and(|text| is_left(path, text)));
        Ok(left.map(|(path, _)| path.clone()).collect())
    }
}
