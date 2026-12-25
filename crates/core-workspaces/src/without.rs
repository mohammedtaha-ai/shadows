//! One job: taking a work's changes out of its folder for one run, and bringing them back.
//!
//! The run is worth less than whatever anybody else wants of the folder: who comes for it asks it
//! back, and waits until it is whole. The files are moved beside the folder and never rewritten,
//! after a row that names them, so a start after a crash brings them back as well.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use codebase::Codebase;
use tokio::sync::watch;

use crate::Workspaces;
use crate::error::WorkspacesError;
use crate::folder;
use crate::git::Git;
use crate::keep::WORKING;
use crate::model::{Workspace, WorkspaceId};
use crate::seam::Step;

/// Every text that stands in for a file of the work holds these words: found without its row's
/// folder, it is known by them.
pub const STANDS_IN: &str = "Shadows stands in here for one run of a check";

/// The longest anybody waits for a folder that was asked back.
const BACK: Duration = Duration::from_secs(30);

/// How long a file that another program holds is asked for again, in milliseconds.
const HELD: [u64; 6] = [0, 200, 500, 1000, 2000, 4000];

/// The most files one run takes out.
const FILES: usize = 500;

/// Two moments this far apart differ for every build tool, whatever its clock's step.
const APART: Duration = Duration::from_secs(2);

/// A folder in the hands of the run that borrowed it, as everybody else sees it.
#[derive(Default)]
pub(crate) struct Lent {
    asked: watch::Sender<bool>,
    whole: watch::Sender<bool>,
    /// What is out of the folder now.
    files: Mutex<Vec<String>>,
}

/// A work's folder, borrowed for one run. From the moment it is lent nobody else changes the
/// folder without asking it back; dropping the loan ends it.
pub struct Loan {
    works: Workspaces,
    work: Workspace,
    lent: Arc<Lent>,
}

/// Tells a run that somebody wants the folder.
#[derive(Clone)]
pub struct AskedBack(watch::Receiver<bool>);

/// What a run without the work's changes came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Without<T> {
    /// It ran, and the folder is whole again. `changed` are the files that somebody wrote
    /// meanwhile: what they wrote stands there.
    Ran { said: T, changed: Vec<String> },
    /// It did not run, for this reason and these files.
    Stays { why: StaysIn, files: Vec<String> },
}

/// Why the changes of a work stayed in its folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaysIn {
    /// The work is in the person's hands, or ended.
    NotWorkedOn,
    /// The folder stands on another commit.
    Moved,
    /// What stands there is in no commit.
    Unsaved,
    /// Links, submodules, or names that cannot stand beside each other.
    NotPlain,
    TooMany,
    /// These could not be moved: as a rule, a program has one of them open.
    InUse,
}

/// What a run took out of a work's folder, as its row keeps it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct TakenOut {
    /// The commit whose files belong in the folder.
    commit: String,
    /// The commit whose files stand in their place.
    base: String,
    files: Vec<TakenFile>,
    /// The folders made for the files of `base`, the outermost first.
    folders: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct TakenFile {
    path: String,
    /// The work has it.
    work: bool,
    /// Its base has it.
    base: bool,
    /// The run brought a text of its own to stand there, which holds `STANDS_IN`.
    #[serde(default)]
    stand_in: bool,
    /// Its size and time when Git was asked whether it is saved.
    #[serde(skip)]
    seen: Option<(u64, SystemTime)>,
}

/// How bringing one file back went.
enum Back {
    Done,
    /// It is back, and what stood in its place had been removed.
    Removed,
    /// What stands there is neither the work's nor its base's.
    Written,
    /// It is not where it waited; its commit has it.
    Lost,
    /// It cannot be read or moved now.
    Held,
}

/// Where the files wait: `<folder>.without`, beside the work's folder and on its drive.
struct Aside(PathBuf);

/// What a save changes of a file, and a move does not.
fn seen(file: &Path) -> io::Result<(u64, SystemTime)> {
    let found = std::fs::symlink_metadata(file)?;
    Ok((found.len(), found.modified()?))
}

impl AskedBack {
    /// Ends once somebody wants the folder.
    pub async fn wait(&mut self) {
        // The sender lives as long as the loan, and an ended loan is a folder asked back.
        let _ = self.0.wait_for(|asked| *asked).await;
    }

    pub fn is_asked(&self) -> bool {
        *self.0.borrow()
    }
}

impl TakenFile {
    /// Whether something stands in its place meanwhile.
    fn is_placed(&self) -> bool {
        self.base || self.stand_in
    }
}

impl Lent {
    fn files(&self) -> Vec<String> {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Loan {
    fn drop(&mut self) {
        self.works.lent().remove(&self.work.id);
        self.lent.whole.send_replace(true);
    }
}

impl Loan {
    fn asked(&self) -> AskedBack {
        AskedBack(self.lent.asked.subscribe())
    }

    /// Runs `run` while `files`, by their paths in the project, are in the folder as the work's
    /// base has them, or as the text given with a path, which holds `STANDS_IN`. The folder is
    /// whole again when this answers, however `run` ended and whether or not anybody still waits
    /// for the answer.
    pub async fn without<T, R>(
        self,
        commit: &str,
        files: BTreeMap<String, Option<String>>,
        run: impl FnOnce(AskedBack) -> R + Send + 'static,
    ) -> Result<Without<T>, WorkspacesError>
    where
        T: Send + 'static,
        R: Future<Output = T> + Send + 'static,
    {
        let commit = commit.to_string();
        let prefix = self.work.prefix.clone();
        let files = files
            .into_iter()
            .map(|(path, text)| (prefix.clone() + &path, text));
        let files: BTreeMap<String, Option<String>> = files.collect();
        Workspaces::whole(async move {
            let (works, work) = (&self.works, &self.work);
            let in_project = |files: Vec<String>| -> Vec<String> {
                let named = |path: &String| path[work.prefix.len()..].to_string();
                files.iter().map(named).collect()
            };
            let taken = match works.can_go(work, commit, &files).await? {
                Ok(taken) => taken,
                Err((why, files)) => {
                    let files = in_project(files);
                    return Ok(Without::Stays { why, files });
                }
            };
            works.inner.store.take_out(&work.id, &taken).await?;
            let names = taken.files.iter().map(|file| file.path.clone());
            *self.lent.files.lock().unwrap_or_else(|e| e.into_inner()) = names.collect();
            if let Err(error) = works.take_out(work, &taken, files).await {
                tracing::info!(workspace = %work.id, %error, "workspaces.stays_in");
                works.bring_back(work, &taken).await?;
                let (why, files) = (StaysIn::InUse, in_project(self.lent.files()));
                return Ok(Without::Stays { why, files });
            }
            // Its own task: a run that panics leaves nothing half done either.
            let said = tokio::spawn(run(self.asked())).await;
            let changed = in_project(works.bring_back(work, &taken).await?);
            match said {
                Ok(said) => Ok(Without::Ran { said, changed }),
                Err(error) => match error.try_into_panic() {
                    Ok(panic) => std::panic::resume_unwind(panic),
                    Err(_) => Err(WorkspacesError::Git("Shadows is stopping".into())),
                },
            }
        })
        .await
    }
}

impl Workspaces {
    /// Lends the folder of a work to one run; none while another run has it.
    pub async fn lend(&self, id: &WorkspaceId) -> Result<Option<Loan>, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        // Whoever writes in the folder now has this lock.
        let _lock = self.lock(&work.repository).await;
        self.settle_or_warn(&work.repository).await;
        if self.is_lent(id) {
            return Ok(None);
        }
        self.whole_again(&work).await?;
        let lent = Arc::new(Lent::default());
        self.lent().insert(id.clone(), lent.clone());
        Ok(Some(Loan {
            works: self.clone(),
            work: self.inner.store.get(id).await?,
            lent,
        }))
    }

    /// What each of `paths`, by its path in the project, holds in `commit` and in the base of the
    /// work, in this order; none where it is not there.
    pub async fn both_sides(
        &self,
        id: &WorkspaceId,
        commit: &str,
        paths: &[&str],
    ) -> Result<Vec<[Option<Vec<u8>>; 2]>, WorkspacesError> {
        let work = self.inner.store.get(id).await?;
        let name = |at: &str, path: &str| format!("{at}:{}{path}", work.prefix);
        let names = paths
            .iter()
            .flat_map(|path| [name(commit, path), name(&work.base, path)]);
        let names: Vec<String> = names.collect();
        let mut texts = self
            .git(&work.project_id, &work.top)
            .contents(&names)
            .await?
            .into_iter();
        let both = paths
            .iter()
            .map(|_| [texts.next().flatten(), texts.next().flatten()]);
        Ok(both.collect())
    }

    /// Gives the folder of a work to its next writer whole: a run that has it is asked for it.
    pub async fn make_whole(&self, id: &WorkspaceId) -> Result<(), WorkspacesError> {
        let (this, id) = (self.clone(), id.clone());
        Self::whole(async move {
            let work = this.inner.store.get(&id).await?;
            let _lock = this.lock(&work.repository).await;
            this.whole_again(&work).await
        })
        .await
    }

    fn lent(&self) -> std::sync::MutexGuard<'_, HashMap<WorkspaceId, Arc<Lent>>> {
        self.inner.lent.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether a run has the folder of `id`: then its files may not be the work's.
    pub fn is_lent(&self, id: &WorkspaceId) -> bool {
        self.lent().contains_key(id)
    }

    /// The files a run has out of the folder of `id` now: nobody changed those.
    pub(crate) fn out_now(&self, id: &WorkspaceId) -> Vec<String> {
        let lent = self.lent().get(id).cloned();
        lent.map_or(Vec::new(), |lent| lent.files())
    }

    /// Whoever reads or writes the folder of `work` calls this first, under the repository's
    /// lock. A run that has the folder is asked for it, and what a stopped one left out comes
    /// back. Refused while a file cannot: a base's file is nobody's work and must not become it.
    pub(crate) async fn whole_again(&self, work: &Workspace) -> Result<(), WorkspacesError> {
        let lent = self.lent().get(&work.id).cloned();
        if let Some(lent) = lent {
            lent.asked.send_replace(true);
            let mut whole = lent.whole.subscribe();
            let whole = whole.wait_for(|whole| *whole);
            if tokio::time::timeout(BACK, whole).await.is_err() {
                let files = lent.files();
                return Err(WorkspacesError::Unfinished { files });
            }
        }
        self.brought_back(work).await.map(|_| ())
    }

    /// Brings back what a run that is gone left out of the folder. False when nothing was out,
    /// or a run still has the folder.
    pub(crate) async fn brought_back(&self, work: &Workspace) -> Result<bool, WorkspacesError> {
        if self.is_lent(&work.id) {
            return Ok(false);
        }
        let Some(taken) = self.inner.store.taken_out(&work.id).await? else {
            // Without a row nothing in there is needed.
            Aside::of(work).remove();
            return Ok(false);
        };
        let changed = self.bring_back(work, &taken).await?;
        if !changed.is_empty() {
            tracing::info!(workspace = %work.id, ?changed, "workspaces.written_meanwhile");
        }
        Ok(true)
    }

    /// What is taken out for a run without the changes of `files`, or why it stays.
    async fn can_go(
        &self,
        work: &Workspace,
        commit: String,
        files: &BTreeMap<String, Option<String>>,
    ) -> Result<Result<TakenOut, (StaysIn, Vec<String>)>, WorkspacesError> {
        let stays = |why, files| Ok(Err((why, files)));
        if !WORKING.contains(&work.state) || work.deleting || work.taken_over_at.is_some() {
            return stays(StaysIn::NotWorkedOn, Vec::new());
        }
        self.must_be_ours(work)?;
        let git = self.git(&work.project_id, &work.top);
        let named: Vec<&str> = files.keys().map(String::as_str).collect();
        if named.len() > FILES {
            return stays(StaysIn::TooMany, Vec::new());
        }
        // Before Git looks: a save after its look then shows when the file is taken.
        let mut saved: HashMap<&String, _> = (files.keys())
            .filter_map(|path| Some((path, seen(&Path::new(&work.top).join(path)).ok()?)))
            .collect();
        let (head, unsaved, ours, base) = tokio::join!(
            git.commit("HEAD"),
            git.unsaved(false),
            git.entries(&commit, &named),
            git.entries(&work.base, &named)
        );
        if head?.as_deref() != Some(commit.as_str()) {
            return stays(StaysIn::Moved, Vec::new());
        }
        let unsaved = unsaved?.into_iter().map(|one| one.path);
        let unsaved: Vec<String> = unsaved.filter(|path| files.contains_key(path)).collect();
        if !unsaved.is_empty() {
            return stays(StaysIn::Unsaved, unsaved);
        }
        let (ours, base) = (ours?, base?);
        let plain = |mode: &str| matches!(mode, "100644" | "100755");
        let mut odd: BTreeSet<String> = (ours.iter().chain(&base))
            .filter(|(_, entry)| !plain(&entry.mode))
            .map(|(path, _)| path.clone())
            .collect();
        // Two names that are one on some disks, and a file where the other side has a folder.
        let mut seen = HashSet::new();
        let lower: HashSet<String> = files.keys().map(|path| path.to_lowercase()).collect();
        for path in files.keys() {
            let own = path.to_lowercase();
            let under = own
                .match_indices('/')
                .any(|(at, _)| lower.contains(&own[..at]));
            if under || !seen.insert(own) {
                odd.insert(path.clone());
            }
        }
        if !odd.is_empty() {
            return stays(StaysIn::NotPlain, odd.into_iter().collect());
        }
        let taken: Vec<TakenFile> = (files.iter())
            .map(|(path, text)| TakenFile {
                path: path.clone(),
                work: ours.contains_key(path),
                base: base.contains_key(path),
                stand_in: text.is_some(),
                seen: saved.remove(path),
            })
            .filter(|file| file.work || file.base)
            .collect();
        let top = PathBuf::from(&work.top);
        let there: Vec<String> = (taken.iter().filter(|file| file.work))
            .map(|file| file.path.clone())
            .collect();
        let placed: Vec<String> = (taken.iter().filter(|file| file.is_placed()))
            .map(|file| file.path.clone())
            .collect();
        // A file the work took out of Git and ignores can stand there still, and Git is silent
        // about it.
        let gone: Vec<String> = (taken.iter().filter(|file| !file.work))
            .map(|file| file.path.clone())
            .collect();
        let looked = folder::blocking(move || {
            let folders = folder::missing_folders(&top, placed.iter().map(String::as_str));
            let mut standing = gone;
            standing.retain(|path| std::fs::symlink_metadata(top.join(path)).is_ok());
            (standing, folder::in_use(&top, there), folders)
        });
        let (standing, held, folders) = looked.await.map_err(WorkspacesError::Git)?;
        if !standing.is_empty() {
            return stays(StaysIn::Unsaved, standing);
        }
        if !held.is_empty() {
            return stays(StaysIn::InUse, held);
        }
        Ok(Ok(TakenOut {
            commit,
            base: work.base.clone(),
            files: taken,
            folders,
        }))
    }

    /// Moves the work's files out of its folder, and those of its base or what stands in for them
    /// into it.
    async fn take_out(
        &self,
        work: &Workspace,
        taken: &TakenOut,
        texts: BTreeMap<String, Option<String>>,
    ) -> Result<(), WorkspacesError> {
        let (top, aside) = (PathBuf::from(&work.top), Aside::of(work));
        let failed = |error: io::Error| WorkspacesError::Git(error.to_string());
        aside.make()?;
        let base = (taken.files.iter()).filter(|file| file.base && !file.stand_in);
        let base: Vec<&str> = base.map(|file| file.path.as_str()).collect();
        let git = self.git(&work.project_id, &work.top);
        git.write_files_in(&taken.base, &base, &aside.placed())
            .await?;
        for (path, text) in texts {
            let Some(text) = text else { continue };
            let at = aside.placed().join(path);
            Aside::folder_of(&at)
                .and_then(|()| std::fs::write(at, text))
                .map_err(failed)?;
        }
        let step = {
            let (top, aside, files) = (top.clone(), Aside::of(work), taken.files.clone());
            folder::blocking(move || {
                files
                    .iter()
                    .filter(|file| file.work)
                    .try_for_each(|file| aside.take(&top, file))
            })
        };
        step.await.map_err(WorkspacesError::Git)?.map_err(failed)?;
        self.inner.seam.reached(Step::ChangesOut).await;
        let files = taken.files.clone();
        let step = folder::blocking(move || {
            files
                .iter()
                .filter(|file| file.is_placed())
                .try_for_each(|file| aside.place(&top, &file.path))
        });
        step.await.map_err(WorkspacesError::Git)?.map_err(failed)
    }

    /// Makes the folder of `work` whole and forgets the row. A file somebody wrote meanwhile
    /// keeps what they wrote: together with the work's change where Git can combine the two,
    /// else as it stands, with the work's version in its commit. Answers those files.
    async fn bring_back(
        &self,
        work: &Workspace,
        taken: &TakenOut,
    ) -> Result<Vec<String>, WorkspacesError> {
        let mut changed = BTreeSet::new();
        // A folder that is gone needs nothing back: the commits are on the branch.
        if Path::new(&work.top).is_dir() {
            self.must_be_ours(work)?;
            let git = self.git(&work.project_id, &work.top);
            if !Aside::of(work).0.is_dir() {
                self.write_again(&git, work, taken).await?;
            }
            let mut left = taken.files.clone();
            for wait in HELD {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                left = Self::back(&git, work, &taken.commit, left, &mut changed).await?;
                if left.is_empty() {
                    break;
                }
            }
            if !left.is_empty() {
                let files = left.into_iter().map(|file| file.path).collect();
                return Err(WorkspacesError::Unfinished { files });
            }
            for folder in taken.folders.iter().rev() {
                // Only an empty one goes: a run or a person may have put something in it.
                let _ = std::fs::remove_dir(Path::new(&work.top).join(folder));
            }
        }
        self.inner.seam.reached(Step::ChangesBack).await;
        // The row first: a start that found it without the folder beside would write the work's
        // files again, over what the person did since.
        self.inner.store.brought_back(&work.id).await?;
        Aside::of(work).remove();
        Ok(changed.into_iter().collect())
    }

    /// Brings `files` back, and answers those that cannot come now.
    async fn back(
        git: &Git,
        work: &Workspace,
        commit: &str,
        files: Vec<TakenFile>,
        changed: &mut BTreeSet<String>,
    ) -> Result<Vec<TakenFile>, WorkspacesError> {
        let (top, aside) = (PathBuf::from(&work.top), Aside::of(work));
        let went = folder::blocking(move || {
            let mut went = Vec::new();
            for file in files {
                let back = aside.back(&top, &file).unwrap_or(Back::Held);
                went.push((back, file));
            }
            went
        });
        let mut left = Vec::new();
        let aside = Aside::of(work);
        for (went, file) in went.await.map_err(WorkspacesError::Git)? {
            match went {
                Back::Done => {}
                Back::Removed => {
                    changed.insert(file.path);
                }
                Back::Lost => git.write_files(commit, &[file.path.as_str()]).await?,
                Back::Held => left.push(file),
                Back::Written => {
                    let at = Path::new(&work.top).join(&file.path);
                    let ours = aside.work().join(&file.path);
                    if file.work && file.is_placed() {
                        let base = aside.placed().join(&file.path);
                        let Ok(theirs) = std::fs::read(&at) else {
                            left.push(file);
                            continue;
                        };
                        if let Some(both) = git.merge_file(&at, &base, &ours).await? {
                            // They may save again while Git joins the two: then once more.
                            if !matches!(Codebase::replace_file(&at, &theirs, &both), Ok(true)) {
                                left.push(file);
                                continue;
                            }
                            Aside::make_newer(&at, &at);
                        }
                    }
                    // The commit still holds the work's version.
                    let _ = std::fs::remove_file(ours);
                    changed.insert(file.path);
                }
            }
        }
        Ok(left)
    }

    /// The folder beside the work's own is gone, and what waited in it: the files are written
    /// from the work's commit, where nobody wrote anything since.
    async fn write_again(
        &self,
        git: &Git,
        work: &Workspace,
        taken: &TakenOut,
    ) -> Result<(), WorkspacesError> {
        let mut again = Vec::new();
        for file in &taken.files {
            let at = Path::new(&work.top).join(&file.path);
            let stands = std::fs::read(&at).ok();
            // Nobody's work: what this run placed there, or nothing.
            let nobodys = match &stands {
                None => true,
                Some(stands) if file.stand_in => {
                    String::from_utf8_lossy(stands).contains(STANDS_IN)
                }
                Some(stands) if file.base => {
                    *stands == git.as_written(&taken.base, &file.path).await?
                }
                Some(_) => false,
            };
            match file.work {
                true if nobodys => again.push(file.path.as_str()),
                false if nobodys && stands.is_some() => std::fs::remove_file(at)
                    .map_err(|error| WorkspacesError::Git(error.to_string()))?,
                _ => {}
            }
        }
        Ok(git.write_files(&taken.commit, &again).await?)
    }
}

impl Aside {
    fn of(work: &Workspace) -> Self {
        let mut top = PathBuf::from(&work.top).into_os_string();
        top.push(".without");
        Self(top.into())
    }

    /// The work's files.
    fn work(&self) -> PathBuf {
        self.0.join("work")
    }

    /// A second copy of what stands in their place, to know it again.
    fn placed(&self) -> PathBuf {
        self.0.join("placed")
    }

    fn make(&self) -> Result<(), WorkspacesError> {
        let made = || -> io::Result<()> {
            if self.0.is_dir() {
                std::fs::remove_dir_all(&self.0)?;
            }
            std::fs::create_dir_all(self.work())?;
            std::fs::create_dir_all(self.placed())
        };
        made().map_err(|error| WorkspacesError::Git(error.to_string()))
    }

    fn remove(&self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0)
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(folder = %self.0.display(), %error, "workspaces.aside_left");
        }
    }

    /// Moves one of the work's files here. Refused when somebody saved it since Git looked: it
    /// is theirs then, and in no commit.
    fn take(&self, top: &Path, file: &TakenFile) -> io::Result<()> {
        let to = self.work().join(&file.path);
        Self::folder_of(&to)?;
        std::fs::rename(top.join(&file.path), &to)?;
        match file.seen == Some(seen(&to)?) {
            true => Ok(()),
            false => Err(io::Error::other("a file was saved as it was taken")),
        }
    }

    /// Puts what stands in for `path` in the folder, in one step. Refused when somebody wrote a
    /// file there since the work's was taken.
    fn place(&self, top: &Path, path: &str) -> io::Result<()> {
        let (from, to) = (self.placed().join(path), top.join(path));
        let new = self.0.join("new");
        std::fs::copy(from, &new)?;
        Self::make_newer(&new, &self.work().join(path));
        Self::folder_of(&to)?;
        Self::move_where_nothing_is(&new, &to)
    }

    /// Brings one file back. Each step can be done again after a stop, and none writes over a
    /// file that was not looked at.
    fn back(&self, top: &Path, file: &TakenFile) -> io::Result<Back> {
        let at = top.join(&file.path);
        let part = |part: &str| self.0.join(part).join(&file.path);
        let (ours, placed) = (part("work"), part("placed"));
        // What stood in its place, once it is out of the way; and that the work's file is back.
        let (away, is_back) = (part("away"), part("back"));
        if is_back.exists() {
            return Ok(Back::Done);
        }
        let mut was_removed = false;
        if !away.exists() {
            match std::fs::symlink_metadata(&at) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if !file.work {
                        return Ok(Back::Done);
                    }
                    was_removed = file.is_placed();
                }
                Err(error) => return Err(error),
                Ok(found) if found.is_symlink() => return Ok(Back::Written),
                Ok(found) if !found.is_file() => return Ok(Back::Held),
                Ok(_) if !Self::same(&at, &placed)? => {
                    // Without a file that waits, it never went.
                    let went = !file.work || ours.exists();
                    return Ok(if went { Back::Written } else { Back::Done });
                }
                Ok(_) => {
                    Self::folder_of(&away)?;
                    std::fs::rename(&at, &away)?;
                }
            }
        }
        if away.exists() && !Self::same(&away, &placed)? {
            // Saved between the look and the move. What was saved after that is newer.
            match Self::move_where_nothing_is(&away, &at) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    std::fs::remove_file(&away)?;
                }
                moved => moved?,
            }
            return Ok(Back::Written);
        }
        let was_lost = file.work && !ours.exists();
        if file.work && !was_lost {
            Self::make_newer(&ours, &away);
            Self::folder_of(&at)?;
            if let Err(error) = Self::move_where_nothing_is(&ours, &at) {
                if error.kind() == io::ErrorKind::AlreadyExists && away.exists() {
                    // Somebody wrote there just now: the next look finds theirs.
                    std::fs::remove_file(&away)?;
                }
                return Err(error);
            }
            Self::folder_of(&is_back)?;
            std::fs::write(&is_back, "")?;
        }
        if away.exists() {
            std::fs::remove_file(&away)?;
        }
        Ok(match (was_lost, was_removed) {
            (true, _) => Back::Lost,
            (_, true) => Back::Removed,
            _ => Back::Done,
        })
    }

    /// Whether `file` holds what the run put in its place.
    fn same(file: &Path, placed: &Path) -> io::Result<bool> {
        let stands = std::fs::read(file)?;
        match std::fs::read(placed) {
            Ok(placed) => Ok(placed == stands),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Moves a file to a name nobody has. A plain rename would write over a file somebody saved
    /// there in this moment.
    fn move_where_nothing_is(from: &Path, to: &Path) -> io::Result<()> {
        match std::fs::hard_link(from, to) {
            Ok(()) => std::fs::remove_file(from),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
            // A drive without such links.
            Err(_) if std::fs::symlink_metadata(to).is_ok() => {
                Err(io::ErrorKind::AlreadyExists.into())
            }
            Err(_) => std::fs::rename(from, to),
        }
    }

    fn folder_of(path: &Path) -> io::Result<()> {
        path.parent().map_or(Ok(()), std::fs::create_dir_all)
    }

    /// Gives `file` a later time than `other`: a build tool that goes by the time, some by its
    /// seconds alone, reads the file again.
    fn make_newer(file: &Path, other: &Path) {
        let Ok(than) = std::fs::metadata(other).and_then(|found| found.modified()) else {
            return;
        };
        let time = SystemTime::now().max(than + APART);
        // A read-only file keeps its time, and only a build that ran in between could tell.
        let _ = (std::fs::File::options().write(true).open(file))
            .and_then(|file| file.set_modified(time));
    }
}
