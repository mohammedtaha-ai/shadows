//! One job: what a check's result stood on, and what of that changed since.
//!
//! Every result keeps it in the same words, wherever the check ran, and only the rule here says
//! that a result aged. It holds paths, Git's own ids and a digest: never a file's content, nor a
//! saved value.
use std::collections::{BTreeMap, BTreeSet};

use core_plans::{ContractSource, ResolvedContract, TaskCheck};
use core_workspaces::Policy;

use crate::checks::CheckFor;
use crate::git::Git;
use crate::place::Ground;
use crate::scope::Scope;
use crate::{Runs, RunsError};

/// How many of the files that stood beside the work a result names.
const NAMED: usize = 20;

/// What a check's result stood on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[schema(as = CheckBasis)]
pub struct Basis {
    /// The commit it ran on.
    pub commit: String,
    /// That commit's files as one id: two commits that hold the same files share it.
    pub tree: String,
    /// Files in no commit that stood in the folder when it ran, and so were judged with the
    /// work. At most 20 are named.
    pub beside: Vec<BesideFile>,
    pub more_beside: u32,
    /// The files that hold its tests, as the plan names them.
    pub tests: Vec<JudgedTest>,
    /// What the plan says its output must show and it did not: names of tests, as a rule.
    pub not_shown: Vec<String>,
    /// The program that ran, where it was found.
    #[schema(required)]
    pub program: Option<String>,
    /// Changes when a saved variable or secret does, and tells nothing of it.
    pub values: String,
    pub system: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct BesideFile {
    pub path: String,
    /// Git's id of its bytes then, or `deleted`.
    pub id: String,
}

/// A file that holds tests a check ran.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct JudgedTest {
    pub path: String,
    /// The last commit that changed it; null while it is in none.
    #[schema(required)]
    pub commit: Option<String>,
    pub by: TestWriter,
}

/// Who last changed a test: a test its own worker wrote says less than one that was there.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TestWriter {
    /// Nobody since the work began.
    Before,
    /// The work it judges.
    Work,
    Person,
    Unknown,
}

/// The commits that tell who changed a test.
#[derive(Debug, Default)]
struct Hands {
    /// The commit the work began on; none when nobody can say.
    start: Option<String>,
    /// The commit the work reported.
    result: Option<String>,
    /// The work has a branch of its own: what lies between the two is the work's.
    alone: bool,
    /// The commits the person made in the work's own folder.
    person: BTreeSet<String>,
}

/// Why a result has to be checked again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, utoipa::ToSchema)]
#[schema(as = CheckAged)]
pub struct Aged {
    pub kind: AgedKind,
    /// The file that changed; null when it is no file.
    #[schema(required)]
    pub path: Option<String>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[schema(as = CheckAgedKind)]
pub enum AgedKind {
    /// A file that holds its tests.
    Test,
    /// A file the task writes.
    Written,
    /// An output of other work, or existing code, that the task uses.
    Used,
    /// A lock file or a manifest above the check's folder.
    Dependency,
    /// A file or a folder the check's command names.
    Named,
    /// A saved variable or secret of the project.
    Values,
    /// The repository no longer holds the files it ran on, so nothing can be compared.
    Gone,
}

/// What changed since a check ran.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Since {
    pub(crate) why: Vec<Aged>,
    /// Files that changed and that it does not stand on.
    pub(crate) others: u32,
}

/// The files one check of one task stands on.
pub(crate) struct StandsOn<'a> {
    check: &'a TaskCheck,
    writes: Scope,
    used: BTreeSet<&'a str>,
}

/// What results have to be compared with, gathered so that Git is asked once for all of them.
#[derive(Default)]
pub(crate) struct Asked {
    trees: BTreeSet<String>,
    beside: BTreeSet<String>,
}

/// The files results have to hold on now.
pub(crate) struct FilesNow {
    /// What differs from each tree asked for; None for one the repository no longer holds.
    since: BTreeMap<String, Option<BTreeSet<String>>>,
    /// Git's id of each file asked for that was in no commit; none when a commit is read.
    beside: BTreeMap<String, String>,
}

impl Asked {
    pub(crate) fn add(&mut self, basis: &Basis) {
        self.trees.insert(basis.tree.clone());
        let beside = basis.beside.iter().map(|file| file.path.clone());
        self.beside.extend(beside);
    }

    /// Reads the files of `commit`, when the folder a result was made in is gone; otherwise the
    /// folder's files as they are, committed or not.
    pub(crate) async fn read(&self, git: &Git, commit: Option<&str>) -> Result<FilesNow, String> {
        let beside: Vec<String> = match commit {
            None => self.beside.iter().cloned().collect(),
            Some(_) => Vec::new(),
        };
        let differs = git.differs(&self.trees, commit);
        let (since, beside) = tokio::try_join!(differs, git.hash(&beside))?;
        Ok(FilesNow {
            since,
            beside: beside.into_iter().collect(),
        })
    }
}

impl FilesNow {
    /// Whether one of `paths` is known to differ from what `then` stood on.
    pub(crate) fn changed(&self, then: &Basis, paths: &[String]) -> bool {
        let since = self.since.get(&then.tree).and_then(Option::as_ref);
        since.is_some_and(|since| paths.iter().any(|path| since.contains(path)))
    }
}

impl Runs {
    /// What `check` of `work` stands on when it begins now on `ground`, at `commit`. `beside` is
    /// every file there in no commit, with Git's id of its bytes; `stamp` is that of the values
    /// saved now.
    pub(crate) async fn basis_of(
        &self,
        work: &CheckFor<'_>,
        ground: &Ground,
        check: &TaskCheck,
        commit: &str,
        beside: &[(String, String)],
        stamp: &str,
    ) -> Result<Basis, RunsError> {
        let git = Git::at(&ground.folder);
        let hands = match check.tests.is_empty() {
            true => Hands::default(),
            false => self.hands_of(work).await?,
        };
        let read = async {
            let mut tests = Vec::new();
            for path in &check.tests {
                let last = git.last_change(path).await?;
                let by = match &last {
                    Some(last) if !beside.iter().any(|(file, _)| file == path) => {
                        hands.wrote(&git, last).await
                    }
                    _ => TestWriter::Unknown,
                };
                tests.push(JudgedTest {
                    path: path.clone(),
                    commit: last,
                    by,
                });
            }
            // Those a result can age by are named before the rest.
            let mut named: Vec<&(String, String)> = beside.iter().collect();
            named.sort_by_key(|(path, _)| {
                !(check.tests.contains(path) || Policy::names_dependencies(path))
            });
            let named = named.into_iter().take(NAMED);
            Ok::<Basis, String>(Basis {
                commit: commit.to_string(),
                tree: git.tree_of(commit).await?,
                beside: named
                    .map(|(path, id)| BesideFile {
                        path: path.clone(),
                        id: id.clone(),
                    })
                    .collect(),
                more_beside: u32::try_from(beside.len().saturating_sub(NAMED)).unwrap_or(u32::MAX),
                tests,
                not_shown: Vec::new(),
                program: None,
                values: Basis::digest(stamp),
                system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            })
        };
        read.await.map_err(RunsError::Unavailable)
    }

    async fn hands_of(&self, work: &CheckFor<'_>) -> Result<Hands, RunsError> {
        let (CheckFor::Attempt(attempt)
        | CheckFor::Recheck { attempt, .. }
        | CheckFor::Combined(attempt)) = work
        else {
            return Ok(Hands::default());
        };
        let result = attempt.commit.clone();
        let Some(id) = &attempt.workspace_id else {
            return Ok(Hands {
                start: self.inner.store.work_start(&attempt.id).await?,
                result,
                ..Hands::default()
            });
        };
        let works = &self.inner.workspaces;
        Ok(Hands {
            start: Some(works.get(id).await?.base),
            result,
            alone: true,
            person: works.commits_of_person(id).await?,
        })
    }
}

impl Hands {
    async fn wrote(&self, git: &Git, commit: &str) -> TestWriter {
        let Some(start) = &self.start else {
            return TestWriter::Unknown;
        };
        if git.reaches(start, commit).await {
            return TestWriter::Before;
        }
        if self.person.contains(commit) {
            return TestWriter::Person;
        }
        match &self.result {
            Some(result) if result == commit => TestWriter::Work,
            Some(result) if self.alone && git.reaches(result, commit).await => TestWriter::Work,
            _ => TestWriter::Unknown,
        }
    }
}

impl Basis {
    /// One as a row keeps it.
    pub(crate) fn read(stored: Option<String>) -> Result<Option<Self>, serde_json::Error> {
        stored.map(|json| serde_json::from_str(&json)).transpose()
    }

    /// `basis` for a row to keep.
    pub(crate) fn written(basis: Option<&Self>) -> Result<Option<String>, serde_json::Error> {
        basis.map(serde_json::to_string).transpose()
    }

    /// The stamp of the saved values without the names in it.
    fn digest(stamp: &str) -> String {
        core_db::CommandContext::fingerprint("check.values", &serde_json::json!(stamp))
    }

    /// What is known of a result recorded before its basis was: the commit it ran on.
    pub(crate) fn of_commit(commit: &str, stamp: &str) -> Self {
        Self {
            tree: format!("{commit}^{{tree}}"),
            commit: commit.to_string(),
            beside: Vec::new(),
            more_beside: 0,
            tests: Vec::new(),
            not_shown: Vec::new(),
            program: None,
            values: Self::digest(stamp),
            system: String::new(),
        }
    }

    /// What changed between the files the check ran on and those that stand `now`. `stamp` is
    /// that of the values saved now.
    pub(crate) fn since(&self, now: &FilesNow, stands: &StandsOn<'_>, stamp: &str) -> Since {
        let Some(Some(changed)) = now.since.get(&self.tree) else {
            return Since {
                why: vec![Aged::gone()],
                others: 0,
            };
        };
        let mut changed = changed.clone();
        for file in &self.beside {
            // A file that was in no commit then is the same one when its bytes are.
            match now.beside.get(&file.path) {
                Some(id) if *id == file.id => changed.remove(&file.path),
                Some(_) => changed.insert(file.path.clone()),
                None => false,
            };
        }
        let mut since = Since::default();
        for path in changed {
            match stands.kind_of(&path) {
                Some(kind) => since.why.push(Aged {
                    kind,
                    path: Some(path),
                }),
                None => since.others = since.others.saturating_add(1),
            }
        }
        if self.values != Self::digest(stamp) {
            since.why.push(Aged {
                kind: AgedKind::Values,
                path: None,
            });
        }
        since.why.sort();
        since
    }
}

impl Aged {
    pub(crate) fn gone() -> Self {
        Self {
            kind: AgedKind::Gone,
            path: None,
        }
    }
}

impl<'a> StandsOn<'a> {
    /// `writes` are the task's own patterns, `uses` what its brief resolved.
    pub(crate) fn of(
        check: &'a TaskCheck,
        writes: &[String],
        uses: &'a [ResolvedContract],
    ) -> Result<Self, String> {
        let used = uses.iter().filter_map(|used| match &used.reference {
            ContractSource::Existing { path, .. } => Some(path.as_str()),
            ContractSource::Task { .. } => (used.artifact.as_deref())
                .or_else(|| used.symbol.as_ref().map(|symbol| symbol.path.as_str())),
        });
        Ok(Self {
            check,
            writes: Scope::new(writes)?,
            used: used.collect(),
        })
    }

    /// Why a change of `path` makes the check stand on something else; none when it does not.
    fn kind_of(&self, path: &str) -> Option<AgedKind> {
        if self.check.tests.iter().any(|test| test == path) {
            Some(AgedKind::Test)
        } else if self.writes.admits(path) {
            Some(AgedKind::Written)
        } else if self.used.contains(path) {
            Some(AgedKind::Used)
        } else if Policy::names_dependencies(path) && self.above(path) {
            Some(AgedKind::Dependency)
        } else if self.names(path) {
            Some(AgedKind::Named)
        } else {
            None
        }
    }

    /// Whether `path` holds tests this check runs, as its plan or its own command says.
    pub(crate) fn tests_in(&self, path: &str) -> bool {
        self.check.tests.iter().any(|test| test == path)
            || (crate::test_file::TestFile::is(path) && self.names(path))
    }

    fn folder(&self) -> &str {
        match self.check.folder.as_deref() {
            None | Some(".") => "",
            Some(folder) => folder.trim_matches('/'),
        }
    }

    /// Whether `path` lies in the check's folder or in one that holds it.
    fn above(&self, path: &str) -> bool {
        let holder = path.rsplit_once('/').map_or("", |(holder, _)| holder);
        let folder = self.folder();
        holder.is_empty()
            || folder == holder
            || folder
                .strip_prefix(holder)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Whether an argument of the command is `path` or a folder that holds it.
    fn names(&self, path: &str) -> bool {
        let folder = self.folder();
        let inside = match folder.is_empty() {
            true => Some(path),
            false => (path.strip_prefix(folder)).and_then(|rest| rest.strip_prefix('/')),
        };
        let Some(inside) = inside else {
            return false;
        };
        self.check.run.iter().skip(1).any(|arg| {
            let arg = arg.replace('\\', "/");
            let arg = arg.strip_prefix("./").unwrap_or(&arg);
            let arg = arg.strip_suffix("/...").unwrap_or(arg);
            let arg = arg.trim_end_matches('/');
            !arg.is_empty()
                && arg != "."
                && (inside == arg
                    || inside
                        .strip_prefix(arg)
                        .is_some_and(|rest| rest.starts_with('/')))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{AgedKind, StandsOn};
    use core_plans::{ResolvedContract, TaskCheck};

    #[test]
    fn a_result_stands_on_what_the_task_and_its_check_name() {
        use AgedKind::*;
        let check = TaskCheck {
            id: "c1".into(),
            run: ["node", "--test", "./test/orders.test.js", "fixtures"]
                .map(String::from)
                .to_vec(),
            folder: Some("web".into()),
            tests: vec!["web/test/orders.test.js".into()],
            ..TaskCheck::default()
        };
        let uses: Vec<ResolvedContract> = serde_json::from_value(serde_json::json!([
            {"reference": {"kind": "existing", "path": "lib/money.js", "symbol": ""},
             "producer_title": null, "symbol": null, "artifact": null}
        ]))
        .unwrap();
        let stands = StandsOn::of(&check, &["web/src/**".into()], &uses).unwrap();
        for (path, kind) in [
            ("web/test/orders.test.js", Some(Test)),
            ("web/src/orders.js", Some(Written)),
            ("lib/money.js", Some(Used)),
            ("web/package-lock.json", Some(Dependency)),
            ("package.json", Some(Dependency)),
            ("web/fixtures/one.json", Some(Named)),
            // Another package's dependencies, and files nobody named.
            ("api/package.json", None),
            ("webapp/package.json", None),
            ("web/test/other.test.js", None),
            ("fixtures/one.json", None),
            ("README.md", None),
        ] {
            assert_eq!(stands.kind_of(path), kind, "{path}");
        }
    }
}
