//! One job: how much could go wrong with the project files an agent changed itself.
//!
//! The name of a file is weighed first, then the lines that differ from the last commit, or in a
//! conversation's own work from the commit it started from. A file whose lines cannot be read is
//! weighed by its name, and the answer counts it.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use codebase::{Codebase, FileContent, FileDifference, HunkOp};
use core_plans::{ChangedFile, Tier, TierReason, TierRule};
use core_projects::ProjectId;
use core_workspaces::{Workspace, WorkspaceId, Workspaces};
use sha2::{Digest, Sha256};
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout_at};

/// The most files compared with the last commit in one look.
const COMPARED: usize = 20;
/// How many files are read at once.
const AT_ONCE: usize = 4;
/// How long the comparing may take, and what reading of the folder may still go on after it. A
/// turn's ending waits for them: on a busy machine a late ending is better than a danger that
/// was not looked for.
const WAIT: Duration = Duration::from_secs(20);
const AFTER: Duration = Duration::from_secs(2);
/// The most files one question names, and the most marks it keeps.
const ASKED: usize = 100;
const MARKS: usize = 200;
/// How many files the words of a question name.
const SAID: usize = 3;

/// How much could go wrong with some changed files, as a change's card carries it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Weight {
    pub(crate) tier: Tier,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) reasons: Vec<TierReason>,
    /// The files that are gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    gone: Vec<String>,
    /// How many of the files were weighed by their names alone.
    #[serde(default, skip_serializing_if = "Weight::none")]
    pub(crate) by_name: usize,
}

impl Weight {
    fn none(count: &usize) -> bool {
        *count == 0
    }
}

/// The guarded files of a turn, as the question about them carries them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AskedChange {
    pub(crate) files: Vec<AskedFile>,
    /// How many more there are than `files` names.
    #[serde(default, skip_serializing_if = "Weight::none")]
    more: usize,
    /// The lines that made an ordinary file guarded, each as a digest: once the person keeps
    /// them, a later turn is not asked about them again. A line that holds a secret has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) marks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AskedFile {
    path: String,
    rules: Vec<TierRule>,
}

impl AskedChange {
    /// What is left to ask when `open` already waits for the person: a file with a danger that
    /// no open question names.
    pub(crate) fn beyond(mut self, open: &[Self]) -> Option<Self> {
        let asked = |file: &AskedFile| {
            let same = |other: &&AskedFile| other.path == file.path;
            let before = open.iter().flat_map(|open| &open.files).filter(same);
            let rules: Vec<TierRule> = before.flat_map(|file| file.rules.clone()).collect();
            file.rules.iter().all(|rule| rules.contains(rule))
        };
        self.files.retain(|file| !asked(file));
        (!self.files.is_empty()).then_some(self)
    }

    /// The question in words, for the agent and for a page that knows no better.
    pub(crate) fn question(&self) -> String {
        let named = self.files.len().min(SAID);
        let files: Vec<&str> = self.files[..named]
            .iter()
            .map(|f| f.path.as_str())
            .collect();
        let files = match self.more + self.files.len() - named {
            0 => files.join(", "),
            more => format!("{} and {more} more", files.join(", ")),
        };
        format!(
            "A mistake in this change could do harm: {files}. It is already in the project's \
             folder. Keep it?"
        )
    }
}

/// Where the changed files are.
#[derive(Clone)]
pub(crate) enum Source {
    /// The project's folder, against its last commit.
    Project(Codebase, ProjectId),
    /// A conversation's own work, against the commit it started from. `gone` are the files it
    /// deletes.
    Own {
        works: Workspaces,
        work: WorkspaceId,
        prefix: String,
        gone: HashSet<String>,
    },
}

impl Source {
    pub(crate) fn own(works: &Workspaces, work: &Workspace, gone: Vec<String>) -> Self {
        Self::Own {
            works: works.clone(),
            work: work.id.clone(),
            prefix: work.prefix.clone(),
            gone: gone.into_iter().collect(),
        }
    }

    /// A file of a work as the project names it. One outside the project's part of the
    /// repository keeps its whole path, begun with `/`.
    pub(crate) fn shown(prefix: &str, path: &str) -> String {
        let below = path.strip_prefix(prefix).map(str::to_string);
        below.unwrap_or_else(|| format!("/{path}"))
    }

    async fn missing(&self, path: &str) -> bool {
        match self {
            Self::Project(code, project) => (code.file(project, path).await)
                .is_ok_and(|found| matches!(found.content, FileContent::Missing)),
            Self::Own { gone, .. } => gone.contains(path),
        }
    }

    /// How the file differs; none where that cannot be read.
    async fn difference(&self, path: &str) -> Option<FileDifference> {
        match self {
            Self::Project(code, project) => code.file_difference(project, path).await.ok(),
            Self::Own {
                works,
                work,
                prefix,
                ..
            } => {
                let whole = match path.strip_prefix('/') {
                    Some(outside) => outside.to_string(),
                    None => format!("{prefix}{path}"),
                };
                works.difference(work, &whole).await.ok()
            }
        }
    }
}

/// One changed file, as far as it was read.
struct Looked {
    path: String,
    /// It changed; an agent also names files it has yet to write.
    changed: bool,
    gone: bool,
    /// The lines added and taken away.
    lines: Option<String>,
    /// Its lines matter and were not all read.
    by_name: bool,
}

impl Looked {
    /// What the name alone tells.
    fn named(path: &str, changed: bool) -> Self {
        Self {
            path: path.to_string(),
            changed,
            gone: false,
            lines: None,
            by_name: Tier::of_paths([path]).0 != Tier::Guarded,
        }
    }

    /// Reads what became of the file and, with `compare`, its changed lines up to that moment.
    async fn read(source: Source, mut file: Self, compare: Option<Instant>) -> Self {
        let missing = source.missing(&file.path).await;
        file.gone = file.changed && missing;
        let Some(until) = compare else {
            return file;
        };
        let Ok(difference) = timeout_at(until, source.difference(&file.path)).await else {
            return file;
        };
        match difference {
            Some(FileDifference::Changed { hunks, cut, .. }) => {
                let lines = hunks.iter().flat_map(|hunk| &hunk.lines);
                let changed = lines.filter(|line| line.op != HunkOp::Context);
                let changed: Vec<&str> = changed.map(|line| line.text.as_str()).collect();
                file.lines = Some(changed.join("\n"));
                file.gone = missing;
                file.by_name = cut;
            }
            // Nothing of it differs, or it has no lines, or it is not written yet.
            Some(FileDifference::Unchanged | FileDifference::Binary | FileDifference::Missing) => {
                file.by_name = false;
            }
            _ => {}
        }
        file
    }

    fn weighed(&self) -> ChangedFile<'_> {
        ChangedFile {
            path: &self.path,
            gone: self.gone,
            lines: self.lines.as_deref(),
        }
    }

    fn mark(&self, line: &str) -> String {
        let of = format!("{}\n{}", Codebase::path_key(&self.path), line.trim());
        let mut digest = format!("{:x}", Sha256::digest(of.as_bytes()));
        digest.truncate(16);
        digest
    }

    /// The marks of the lines that raise what the name says.
    fn marks(&self) -> Vec<String> {
        let (by_name, _) = Tier::of_paths([self.path.as_str()]);
        let raises = |line: &&str| {
            let (path, gone, lines) = (self.path.as_str(), false, Some(*line));
            let (tier, reasons) = Tier::of_change([ChangedFile { path, gone, lines }]);
            tier > by_name && reasons.iter().all(|why| why.rule != TierRule::Sensitive)
        };
        let lines = self.lines.as_deref().unwrap_or_default().lines();
        let raising = lines.filter(raises).take(MARKS);
        raising.map(|line| self.mark(line)).collect()
    }
}

/// The files of a change, read once and weighed for each group that holds some of them.
pub(crate) struct Weighed(Vec<Looked>);

impl Weighed {
    /// Reads `files`, each with whether it is known to have changed.
    pub(crate) async fn look(source: &Source, files: Vec<(String, bool)>) -> Self {
        let until = Instant::now() + WAIT;
        let (mut looked, mut compared) = (Vec::with_capacity(files.len()), 0);
        for some in files.chunks(AT_ONCE) {
            let mut reading = JoinSet::new();
            for (path, changed) in some {
                let file = Looked::named(path, *changed);
                let compare = file.by_name && compared < COMPARED;
                compared += usize::from(compare);
                if Instant::now() < until + AFTER {
                    reading.spawn(Looked::read(source.clone(), file, compare.then_some(until)));
                }
            }
            let mut read = HashMap::new();
            while let Ok(Some(done)) = timeout_at(until + AFTER, reading.join_next()).await {
                if let Ok(file) = done {
                    read.insert(file.path.clone(), file);
                }
            }
            looked.extend(some.iter().map(|(path, changed)| {
                let file = read.remove(path);
                file.unwrap_or_else(|| Looked::named(path, *changed))
            }));
        }
        Self(looked)
    }

    /// Weighs `paths` by their names alone.
    pub(crate) fn by_names(paths: &[String]) -> Self {
        Self(
            paths
                .iter()
                .map(|path| Looked::named(path, false))
                .collect(),
        )
    }

    /// Leaves out the lines the person has said to keep.
    pub(crate) fn without(mut self, kept: &HashSet<String>) -> Self {
        for file in &mut self.0 {
            let Some(lines) = &file.lines else {
                continue;
            };
            let left = lines
                .lines()
                .filter(|line| !kept.contains(&file.mark(line)));
            let left: Vec<&str> = left.collect();
            file.lines = Some(left.join("\n"));
        }
        self
    }

    fn among(&self, paths: &[String]) -> Vec<&Looked> {
        let wanted: HashSet<String> = paths.iter().map(|p| Codebase::path_key(p)).collect();
        let wanted = |file: &&Looked| wanted.contains(&Codebase::path_key(&file.path));
        self.0.iter().filter(wanted).collect()
    }

    /// Whether one of `paths` changed.
    pub(crate) fn changed(&self, paths: &[String]) -> bool {
        self.among(paths).iter().any(|file| file.changed)
    }

    /// How much could go wrong with `paths`, of the files read.
    pub(crate) fn of(&self, paths: &[String]) -> Weight {
        let files = self.among(paths);
        let (tier, reasons) = Tier::of_change(files.iter().map(|file| file.weighed()));
        let gone = files.iter().filter(|file| file.gone);
        Weight {
            tier,
            reasons,
            gone: gone.map(|file| file.path.clone()).take(ASKED).collect(),
            by_name: files.iter().filter(|file| file.by_name).count(),
        }
    }

    /// The guarded files among those that changed.
    pub(crate) fn guarded(&self) -> Option<AskedChange> {
        let (mut files, mut more, mut marks) = (Vec::new(), 0, Vec::new());
        for file in self.0.iter().filter(|file| file.changed) {
            let (tier, reasons) = Tier::of_change([file.weighed()]);
            if tier != Tier::Guarded {
                continue;
            }
            if files.len() == ASKED {
                more += 1;
                continue;
            }
            let mut rules: Vec<TierRule> = Vec::new();
            for reason in reasons {
                if !rules.contains(&reason.rule) {
                    rules.push(reason.rule);
                }
            }
            let path = file.path.clone();
            files.push(AskedFile { path, rules });
            marks.extend(file.marks());
        }
        marks.truncate(MARKS);
        (!files.is_empty()).then_some(AskedChange { files, more, marks })
    }
}
