//! One job: what became of a project's files while a piece of work ran, and who
//! wrote them.
//!
//! A hold hears of a file three ways: the project's watcher saw it change, the
//! hold's owner said it wrote it (`wrote`), or somebody else is known to have
//! (another hold's owner, the person in the editor). Only the second makes a
//! change the owner's own, and only without the third; a watcher names a file,
//! never a writer.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};

use super::Codebase;
use super::content::{Compared, LIMITS, Snapshot};
use core_projects::ProjectId;

/// The most paths of each sort a hold remembers, and the most it looks at when
/// the work ends: a checkout or a build in a large folder may name any number.
const MOST_HEARD: usize = 20_000;
const MOST_LOOKED_AT: usize = 1_000;

/// The paths a hold claims as its own work: while it lives, a path it claims
/// goes to it, not to the project's other holds.
type Claim = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// What a living hold has heard, by path key, with each path as it was named.
#[derive(Default)]
struct Heard {
    seen: BTreeMap<String, String>,
    own: BTreeMap<String, String>,
    others: HashSet<String>,
}

/// One living hold as the project's news reaches it: what it has heard, held
/// weakly, and what it claims.
pub(super) struct Watching {
    heard: Weak<Mutex<Heard>>,
    claim: Option<Claim>,
}

impl Watching {
    pub(super) fn lives(&self) -> bool {
        self.heard.strong_count() > 0
    }

    pub(super) fn claims(&self, path: &str) -> bool {
        self.claim.as_ref().is_some_and(|claim| claim(path))
    }

    fn hear(&self, what: impl FnOnce(&mut Heard)) {
        if let Some(heard) = self.heard.upgrade()
            && let Ok(mut heard) = heard.lock()
        {
            what(&mut heard);
        }
    }

    /// The watcher saw `path` change.
    pub(super) fn saw(&self, path: &str) {
        self.hear(|heard| {
            if heard.seen.len() < MOST_HEARD {
                heard
                    .seen
                    .insert(Codebase::path_key(path), path.to_string());
            }
        });
    }

    /// Somebody wrote `path`: this hold's owner when `by` is its own, else one
    /// who is not.
    pub(super) fn written(&self, path: &str, by: Option<&Writer>) {
        let own = by.is_some_and(|by| by.0.ptr_eq(&self.heard));
        self.hear(|heard| {
            let key = Codebase::path_key(path);
            if own {
                heard.own.insert(key, path.to_string());
            } else if heard.others.len() < MOST_HEARD {
                heard.others.insert(key);
            }
        });
    }
}

/// The hold in whose name a file is written.
pub(super) struct Writer(Weak<Mutex<Heard>>);

/// The project's files that changed while a hold lived, each group sorted. A
/// file only somebody else is known to have written is in neither.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Written by the hold's owner and, as far as is known, nobody else, and not
    /// what they were.
    pub own: Vec<String>,
    /// Changed, or perhaps changed, and nobody can say that it is the owner's
    /// doing: no writer is known, or somebody else wrote the file too.
    pub unknown: Vec<String>,
    /// How many more paths were heard of than are looked at.
    pub unread: usize,
}

/// Keeps a project active while it lives: a running turn or attempt holds one.
/// Its drop counts as a use, so the idle time starts when the work ends. It
/// also keeps what it hears of the project's files while it lives.
pub struct ActiveHold {
    code: Codebase,
    project: ProjectId,
    heard: Arc<Mutex<Heard>>,
    /// The keys of the files the project's listing held when the hold began:
    /// a path gone now is a change only when it was one of them.
    known: Arc<HashSet<String>>,
    /// For a hold that compares content (`hold_comparing`), what each file
    /// held when it began.
    before: Option<Arc<Snapshot>>,
}

/// One path a hold looks at when the work ends.
struct Look {
    key: String,
    path: String,
    /// The owner wrote it, and nobody else is known to have.
    own: bool,
}

impl ActiveHold {
    /// The code service that holds the project.
    pub fn code(&self) -> &Codebase {
        &self.code
    }

    /// The project held.
    pub fn project(&self) -> &ProjectId {
        &self.project
    }

    /// Whether it knows what the files held when it began.
    pub fn compares(&self) -> bool {
        self.before.is_some()
    }

    /// The owner wrote these files of the project, each relative to its folder
    /// with '/', whatever their case on Windows. The project's other holds take
    /// them for somebody else's.
    pub fn wrote(&self, paths: &[String]) {
        let by = Writer(Arc::downgrade(&self.heard));
        self.code.written(&self.project, paths, Some(&by));
    }

    /// Every file that changed while this hold lived, whoever wrote it, sorted:
    /// those the listing holds as files now, and those gone now that it held
    /// when the hold began. A folder, a path git or an ignore file ignores,
    /// `.git/`, and a file made and removed meanwhile are left out, as is a path
    /// another living hold claimed, and with `hold_comparing` one that holds
    /// what it held. A change made before the project's watcher started, or that
    /// the watcher lost, is not among them.
    pub async fn changed(&self) -> Vec<String> {
        let Changes { own, unknown, .. } = self.changes(true).await;
        let mut all = [own, unknown].concat();
        all.sort();
        all
    }

    /// `changed` by who wrote each file. `more` says that the owner also did
    /// something that names no file, such as a command: only then may a file it
    /// did not name be its work, and is answered as `unknown`; with nothing of
    /// the sort it is somebody else's and left out. A file the owner named is
    /// `unknown` all the same when somebody else wrote it too, before or after,
    /// or when its content before was not read.
    pub async fn changes(&self, more: bool) -> Changes {
        let (looks, unread) = self.looks(more);
        if looks.is_empty() {
            return Changes::default();
        }
        let Some(dir) = self.code.folder(&self.project).await else {
            return Changes::default();
        };
        let (known, before) = (self.known.clone(), self.before.clone());
        let found = {
            let dir = dir.clone();
            tokio::task::spawn_blocking(move || compared(&dir, looks, &known, before.as_deref()))
        };
        let found = found.await.unwrap_or_default();
        let paths: Vec<String> = found.iter().map(|(look, _)| look.path.clone()).collect();
        let ignored = match paths.is_empty() {
            true => HashSet::new(),
            false => self.code.git(&dir).await.ignored(&paths).await,
        };
        let mut changes = Changes {
            unread,
            ..Changes::default()
        };
        for (look, compared) in found {
            if ignored.contains(&look.path) {
                continue;
            }
            match look.own && compared == Compared::Changed {
                true => changes.own.push(look.path),
                false => changes.unknown.push(look.path),
            }
        }
        changes.own.sort();
        changes.unknown.sort();
        changes
    }

    /// The paths to look at, those the owner wrote first so no flood of others
    /// hides them, and how many are left.
    fn looks(&self, more: bool) -> (Vec<Look>, usize) {
        let Ok(heard) = self.heard.lock() else {
            return (Vec::new(), 0);
        };
        let own = heard.own.iter().map(|(key, path)| Look {
            key: key.clone(),
            path: heard.seen.get(key).unwrap_or(path).clone(),
            own: !heard.others.contains(key),
        });
        let rest = heard.seen.iter().filter(|(key, _)| {
            more && !heard.own.contains_key(*key) && !heard.others.contains(*key)
        });
        let rest = rest.map(|(key, path)| Look {
            key: key.clone(),
            path: path.clone(),
            own: false,
        });
        let mut looks: Vec<Look> = own.chain(rest).collect();
        let unread = looks.len().saturating_sub(MOST_LOOKED_AT);
        looks.truncate(MOST_LOOKED_AT);
        (looks, unread)
    }
}

/// Of `looks`, the project's own files that did not stay what they were
/// (blocking).
fn compared(
    dir: &Path,
    looks: Vec<Look>,
    known: &HashSet<String>,
    before: Option<&Snapshot>,
) -> Vec<(Look, Compared)> {
    let paths: Vec<String> = looks.iter().map(|look| look.path.clone()).collect();
    let listed = Codebase::listed_now(dir, &paths);
    let mut left = LIMITS.bytes;
    let mut found = Vec::new();
    for look in looks {
        let full = dir.join(&look.path);
        let was = known.contains(&look.key) || before.is_some_and(|b| b.holds(&look.key));
        let kept = listed.contains(&look.key)
            || was
                && std::fs::symlink_metadata(&full)
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        if !kept {
            continue;
        }
        let compared = match before {
            Some(before) => before.compare(&look.key, &full, &mut left),
            None => Compared::Changed,
        };
        if compared != Compared::Same {
            found.push((look, compared));
        }
    }
    found
}

impl Drop for ActiveHold {
    fn drop(&mut self) {
        if let Ok(mut uses) = self.code.inner.uses.lock() {
            uses.release(&self.project);
        }
    }
}

impl std::fmt::Debug for ActiveHold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActiveHold")
            .field("project", &self.project)
            .finish()
    }
}

impl Codebase {
    /// Keeps `project` active until the answer drops; activates it now.
    pub async fn hold(&self, project: &ProjectId) -> ActiveHold {
        self.hold_with(project, None).await
    }

    /// `hold`, whose answer alone keeps the changed paths `claim` admits (a
    /// project-relative path, with '/') while it lives: an attempt's own
    /// writes are not the project's other holds' changes.
    pub async fn hold_claiming(
        &self,
        project: &ProjectId,
        claim: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> ActiveHold {
        self.hold_with(project, Some(Arc::new(claim))).await
    }

    /// `hold`, whose `changes` leaves out a file whose content at the end is
    /// what it was when the hold began: a Planner's turn takes this one, so a
    /// regenerator that rewrote identical bytes is not a change to explain.
    /// Reads what `LIMITS` allows of the files whose size or modified time
    /// moved since the project's last snapshot.
    pub async fn hold_comparing(&self, project: &ProjectId) -> ActiveHold {
        let mut hold = self.hold_with(project, None).await;
        let Some(dir) = self.folder(project).await else {
            return hold;
        };
        let snapshots = &self.inner.snapshots;
        let last = snapshots
            .lock()
            .ok()
            .and_then(|all| all.get(project.as_str()).cloned())
            .unwrap_or_default();
        let taken = tokio::task::spawn_blocking(move || Snapshot::take(&dir, &last, LIMITS)).await;
        // A failed one knows no file, and so claims none.
        let snapshot = Arc::new(taken.unwrap_or_default());
        if let Ok(mut all) = snapshots.lock() {
            all.insert(project.as_str().to_owned(), snapshot.clone());
        }
        hold.before = Some(snapshot);
        hold
    }

    async fn hold_with(&self, project: &ProjectId, claim: Option<Claim>) -> ActiveHold {
        let heard = Arc::new(Mutex::new(Heard::default()));
        if let Ok(mut uses) = self.inner.uses.lock() {
            let watching = Watching {
                heard: Arc::downgrade(&heard),
                claim,
            };
            uses.hold(project, watching);
        }
        // A failed read knows no file: a deletion is then not reported.
        let known = self.inner.store.file_paths(project).await;
        let known = known.unwrap_or_default();
        self.activate(project).await;
        ActiveHold {
            code: self.clone(),
            project: project.clone(),
            heard,
            known: Arc::new(known.iter().map(|path| Codebase::path_key(path)).collect()),
            before: None,
        }
    }

    /// The watcher of `project` saw `path` change; called on `notify`'s thread.
    pub(super) fn saw(&self, project: &ProjectId, path: &str) {
        if let Ok(mut uses) = self.inner.uses.lock() {
            uses.saw(project, path);
        }
    }

    /// `paths` of `project` were written, `by` a hold's owner or by the person.
    pub(super) fn written(&self, project: &ProjectId, paths: &[String], by: Option<&Writer>) {
        if let Ok(mut uses) = self.inner.uses.lock() {
            uses.written(project, paths, by);
        }
    }
}
