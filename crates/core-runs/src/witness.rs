//! One job: trying a check that passed without the work it judges.
//!
//! A check that passes either way says nothing of the work, whoever wrote its tests. It is tried
//! in the work's own folder, where what the check needs is installed, with the tests in place
//! and every other change of the work back at its base for that one run. A module the work made
//! is not simply missing then: `StandIn` keeps its names, so that its tests can judge.
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use core_plans::{TaskCheck, Tier};
use core_workspaces::{AskedBack, Policy, StaysIn, Without, WorkspaceId, WorkspacesError};

use crate::basis::StandsOn;
use crate::git::Git;
use crate::place::Ground;
use crate::stand_in::StandIn;
use crate::store::checks::Finished;
use crate::test_file::TestFile;
use crate::{Attempt, CheckOutcome, Runs, RunsError};

/// What a check that passed says without the work.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[schema(as = CheckWitness)]
pub struct Witness {
    pub said: WitnessSaid,
    /// Why it was not tried, or could not be.
    #[schema(required)]
    pub why: Option<WitnessWhy>,
    /// The files with the check's tests that the work itself wrote or changed. They stayed in
    /// the folder, and the verdict holds until one of them changes.
    pub tests: Vec<String>,
    /// The files the work made or added to that were there with their new names and nothing
    /// behind them. Its other files were as they are at the work's base.
    pub stood_in: Vec<String>,
    /// The files `why` is about, or those that somebody wrote while it ran.
    pub files: Vec<String>,
    /// How long trying it took.
    #[schema(required)]
    pub millis: Option<i64>,
    /// The end of what the check printed without the work.
    #[schema(required)]
    pub output: Option<String>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum WitnessSaid {
    /// Its tests ran and failed: they tell the work from its absence.
    FailsWithout,
    /// It passed again. With tests of the work's own it proves nothing.
    PassesWithout,
    CouldNotTry,
    NotTried,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum WitnessWhy {
    /// Not tried: the check names no test file that the work wrote or changed.
    NoTestsOfTheWork,
    /// Not tried: the task only changes words.
    OnlyWords,
    /// Not tried: the work has no folder of its own, and nobody else's is touched for this.
    SharedFolder,
    /// Not tried: the work changed nothing but tests and dependencies.
    NothingElseChanged,
    /// It failed because something the work adds was not there: its tests need the work, and
    /// nothing says that they look at what it does.
    SubjectIsNew,
    /// It passes when what the work adds does nothing and fails when that throws: its tests call
    /// it, and do not look at what comes back.
    OnlyCalled,
    /// It ended without running a test.
    TestsDidNotRun,
    /// Somebody wanted the folder first.
    AskedBack,
    InPersonsHands,
    /// The folder does not stand on the commit that was checked.
    FolderMoved,
    Unsaved,
    /// Links, submodules, or names that cannot stand beside each other.
    NotPlainFiles,
    TooManyFiles,
    /// These files could not be moved: as a rule, a program has one of them open.
    InUse,
    TimedOut,
    DidNotStart,
    /// These files could not be put back yet.
    NotPutBack,
    Failed,
}

/// How a check is run without the work.
pub(crate) struct Trial {
    /// It ends as soon as somebody wants the folder.
    pub(crate) asked: AskedBack,
    pub(crate) limit: Duration,
    /// Whether what stands in for new files throws, rather than do nothing.
    pub(crate) throws: bool,
}

impl Trial {
    /// The variable its command finds beside the project's own.
    pub(crate) fn told(&self) -> Option<(String, String)> {
        let (name, value) = crate::stand_in::THROWS;
        self.throws.then(|| (name.into(), value.into()))
    }
}

/// What a program says when something a test names is not there. A test that failed for what it
/// was given says none of these; one that says both is not counted as proof.
const MISSING: [&str; 19] = [
    "Cannot find module",
    "ERR_MODULE_NOT_FOUND",
    "does not provide an export named",
    "Named export '",
    "Failed to resolve import",
    "is not a function",
    "is not a constructor",
    "is not defined",
    "ModuleNotFoundError",
    "cannot import name",
    "has no attribute",
    "undefined method",
    "could not compile",
    "[build failed]",
    "[setup failed]",
    "error TS",
    "error CS",
    "COMPILATION ERROR",
    "Couldn't resolve the package",
];

/// The least a run with stand-ins may take: something may wait for ever for one that does
/// nothing, and the check itself may be allowed many minutes.
const LEAST: Duration = Duration::from_secs(15);

impl Witness {
    fn new(said: WitnessSaid, why: Option<WitnessWhy>) -> Self {
        Self {
            said,
            why,
            tests: Vec::new(),
            stood_in: Vec::new(),
            files: Vec::new(),
            millis: None,
            output: None,
        }
    }

    fn not_tried(why: WitnessWhy) -> Self {
        Self::new(WitnessSaid::NotTried, Some(why))
    }

    fn could_not(why: WitnessWhy, files: Vec<String>) -> Self {
        Self {
            files,
            ..Self::new(WitnessSaid::CouldNotTry, Some(why))
        }
    }

    /// Whether the check judged nothing. A test that stood before the work and passes either way
    /// guards what was there, so it is no fault of this work's.
    pub(crate) fn proves_nothing(&self) -> bool {
        self.said == WitnessSaid::PassesWithout && !self.tests.is_empty()
    }

    /// What one run without the work says, by how it ended.
    fn of(ran: &Finished, check: &TaskCheck) -> Self {
        use WitnessSaid::{CouldNotTry, FailsWithout, PassesWithout};
        let unseen = ran.basis.as_ref().map_or(0, |basis| basis.not_shown.len());
        let none_seen = !check.shows.is_empty() && unseen == check.shows.len();
        let missing = MISSING.iter().any(|said| ran.output.contains(said));
        let (said, why) = match ran.outcome {
            CheckOutcome::Passed if !ran.proved_nothing => (PassesWithout, None),
            CheckOutcome::Passed => (CouldNotTry, Some(WitnessWhy::TestsDidNotRun)),
            CheckOutcome::Failed if missing => (CouldNotTry, Some(WitnessWhy::SubjectIsNew)),
            CheckOutcome::Failed if none_seen => (CouldNotTry, Some(WitnessWhy::TestsDidNotRun)),
            CheckOutcome::Failed => (FailsWithout, None),
            CheckOutcome::TimedOut => (CouldNotTry, Some(WitnessWhy::TimedOut)),
            CheckOutcome::NotRun => (CouldNotTry, Some(WitnessWhy::DidNotStart)),
            CheckOutcome::Inconclusive => (CouldNotTry, Some(WitnessWhy::Failed)),
        };
        let skip = ran.output.chars().count().saturating_sub(4000);
        Self {
            output: Some(ran.output.chars().skip(skip).collect()),
            ..Self::new(said, why)
        }
    }

    /// Whether the run with stand-ins that do nothing leaves it open what the tests look at.
    fn is_open(ran: &Finished) -> bool {
        match ran.outcome {
            CheckOutcome::Passed => !ran.proved_nothing,
            CheckOutcome::TimedOut => true,
            _ => false,
        }
    }

    /// What two runs with stand-ins say: `idle`, where they did nothing, and `thrown`.
    fn of_both(idle: &Finished, thrown: Option<&Finished>, check: &TaskCheck) -> Self {
        let first = Self::of(idle, check);
        let Some(second) = thrown.map(|thrown| Self::of(thrown, check)) else {
            return first;
        };
        match (first.said, second.said) {
            (WitnessSaid::PassesWithout, WitnessSaid::PassesWithout) => first,
            (WitnessSaid::PassesWithout, _) => Self {
                said: WitnessSaid::CouldNotTry,
                why: Some(WitnessWhy::OnlyCalled),
                ..second
            },
            // It waited for an answer that never came, and fails when told that none will.
            (_, WitnessSaid::FailsWithout) => second,
            _ => first,
        }
    }

    pub(crate) fn read(stored: Option<String>) -> Result<Option<Self>, serde_json::Error> {
        stored.map(|json| serde_json::from_str(&json)).transpose()
    }

    pub(crate) fn written(witness: Option<&Self>) -> Result<Option<String>, serde_json::Error> {
        witness.map(serde_json::to_string).transpose()
    }
}

impl From<StaysIn> for WitnessWhy {
    fn from(why: StaysIn) -> Self {
        match why {
            StaysIn::NotWorkedOn => Self::InPersonsHands,
            StaysIn::Moved => Self::FolderMoved,
            StaysIn::Unsaved => Self::Unsaved,
            StaysIn::NotPlain => Self::NotPlainFiles,
            StaysIn::TooMany => Self::TooManyFiles,
            StaysIn::InUse => Self::InUse,
        }
    }
}

impl Runs {
    /// Tries `check` of `task`, which just ended for `attempt` as `result` after `took`, without
    /// the work, and writes in `result` what that says. What the check came to with the work
    /// stands whatever happens here.
    pub(crate) async fn try_without(
        &self,
        attempt: &Attempt,
        ground: &Ground,
        (task, check): (u32, &TaskCheck),
        result: &mut Finished,
        took: Duration,
    ) {
        if result.outcome != CheckOutcome::Passed || result.proved_nothing {
            return;
        }
        let tried = match task == attempt.task {
            true => self.witness(attempt, ground, check, result, took).await,
            // A check of a task this one uses: what it judges was there before.
            false => Ok(Witness::not_tried(WitnessWhy::NoTestsOfTheWork)),
        };
        let witness = tried.unwrap_or_else(|error| {
            tracing::warn!(attempt = %attempt.id, check = %check.id, %error, "runs.witness_failed");
            let (why, files) = match error {
                RunsError::Workspace(WorkspacesError::Unfinished { files }) => {
                    (WitnessWhy::NotPutBack, files)
                }
                _ => (WitnessWhy::Failed, Vec::new()),
            };
            Witness::could_not(why, files)
        });
        result.proved_nothing = witness.proves_nothing();
        result.witness = Some(witness);
    }

    async fn witness(
        &self,
        attempt: &Attempt,
        ground: &Ground,
        check: &TaskCheck,
        result: &Finished,
        took: Duration,
    ) -> Result<Witness, RunsError> {
        let (false, Some(id), Some(commit)) = (ground.shared, &attempt.workspace_id, &result.head)
        else {
            return Ok(Witness::not_tried(WitnessWhy::SharedFolder));
        };
        let base = self.inner.workspaces.get(id).await?.base;
        let base = BTreeSet::from([format!("{base}^{{tree}}")]);
        let changed = Git::at(&ground.folder).differs(&base, Some(commit)).await;
        let changed = changed.map_err(RunsError::Unavailable)?;
        let changed = changed.into_values().next().flatten().ok_or_else(|| {
            RunsError::Unavailable("git does not hold the base of the work".into())
        })?;
        let tier = self.tier_of(attempt).await;
        if tier == Tier::Words {
            return Ok(Witness::not_tried(WitnessWhy::OnlyWords));
        }
        let stands = StandsOn::of(check, &[], &[]).map_err(RunsError::BadScope)?;
        let (tests, rest): (Vec<String>, Vec<String>) =
            changed.into_iter().partition(|path| stands.tests_in(path));
        if tests.is_empty() && tier != Tier::Guarded {
            return Ok(Witness::not_tried(WitnessWhy::NoTestsOfTheWork));
        }
        // What the tests stand on stays as well: a run that misses a helper or a package fails
        // for that alone.
        let out = (rest.into_iter())
            .filter(|path| !TestFile::is(path) && !Policy::names_dependencies(path));
        let out: Vec<String> = out.collect();
        if out.is_empty() {
            return Ok(Witness::not_tried(WitnessWhy::NothingElseChanged));
        }
        let out = self.stand_ins(id, commit, out).await?;
        let tried = self
            .run_without(attempt, ground, id, (check, result), out, took)
            .await?;
        Ok(Witness { tests, ..tried })
    }

    /// Each of `files`, which differ between the base of the work `id` and its `commit`, with what
    /// stands in for it.
    async fn stand_ins(
        &self,
        id: &WorkspaceId,
        commit: &str,
        files: Vec<String>,
    ) -> Result<BTreeMap<String, Option<String>>, RunsError> {
        let modules = files.iter().map(String::as_str);
        let modules: Vec<&str> = modules.filter(|path| StandIn::knows(path)).collect();
        let works = &self.inner.workspaces;
        let texts = works.both_sides(id, commit, &modules).await?;
        let made = modules.iter().zip(&texts).filter_map(|(path, sides)| {
            let [now, before] = sides.each_ref().map(|side| {
                let text = side.as_deref().map(std::str::from_utf8);
                text.transpose().ok()
            });
            // One that is no text says no names.
            Some((path.to_string(), StandIn::of(path, now??, before?)?))
        });
        let mut made: BTreeMap<String, String> = made.collect();
        let out = files.into_iter().map(|path| {
            let made = made.remove(&path);
            (path, made)
        });
        Ok(out.collect())
    }

    /// Runs `check`, which passed as `result`, with `out` in place of the work's files.
    async fn run_without(
        &self,
        attempt: &Attempt,
        ground: &Ground,
        id: &WorkspaceId,
        (check, result): (&TaskCheck, &Finished),
        out: BTreeMap<String, Option<String>>,
        took: Duration,
    ) -> Result<Witness, RunsError> {
        let wanted = || Ok(Witness::could_not(WitnessWhy::AskedBack, Vec::new()));
        // Every turn of this executor starts under this lock, or after its row says that the
        // attempt went on: one that starts later finds the folder lent and waits for it.
        let lock = self.message_lock(&attempt.thread_id).await;
        let held = lock.lock().await;
        let Some(loan) = self.inner.workspaces.lend(id).await? else {
            return wanted();
        };
        if self.inner.store.continued(&attempt.id).await?
            || self.thread_busy(&attempt.thread_id).await?
        {
            return wanted();
        }
        drop(held);
        let values = self.check_values(&attempt.project_id).await;
        let (folder, own) = (ground.folder.clone(), check.clone());
        let (basis, commit) = (
            result.basis.clone(),
            result.head.clone().unwrap_or_default(),
        );
        let stood_in = out.iter().filter(|(_, text)| text.is_some());
        let stood_in: Vec<String> = stood_in.map(|(path, _)| path.clone()).collect();
        let stands_in = !stood_in.is_empty();
        let limit = match stands_in {
            true => check.timeout().min(LEAST.max(took * 3)),
            false => check.timeout(),
        };
        let start = Instant::now();
        let run = move |asked: AskedBack| async move {
            let run = |throws| {
                let trial = Trial {
                    asked: asked.clone(),
                    limit,
                    throws,
                };
                Self::execute_check(&folder, &own, &values, None, basis.clone(), Some(trial))
            };
            let idle = run(false).await;
            let thrown = match stands_in && Witness::is_open(&idle) && !asked.is_asked() {
                true => Some(run(true).await),
                false => None,
            };
            (!asked.is_asked()).then_some((idle, thrown))
        };
        let (ran, files) = match loan.without(&commit, out, run).await? {
            Without::Stays { why, files } => return Ok(Witness::could_not(why.into(), files)),
            Without::Ran { said, changed } => (said, changed),
        };
        let Some((idle, thrown)) = ran else {
            return wanted();
        };
        Ok(Witness {
            stood_in,
            files,
            millis: i64::try_from(start.elapsed().as_millis()).ok(),
            ..Witness::of_both(&idle, thrown.as_ref(), check)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Finished, Witness, WitnessSaid, WitnessWhy};
    use crate::CheckOutcome;
    use core_plans::TaskCheck;

    fn ran(outcome: CheckOutcome, output: &str) -> Finished {
        Finished {
            outcome,
            exit_code: None,
            head: None,
            output: output.into(),
            truncated: false,
            proved_nothing: false,
            foreign_leftovers: false,
            basis: None,
            witness: None,
        }
    }

    #[test]
    fn only_tests_that_ran_and_failed_tell_the_work_from_its_absence() {
        use CheckOutcome::{Failed, Passed, TimedOut};
        let check: TaskCheck =
            serde_json::from_value(serde_json::json!({ "id": "c1", "run": ["node", "--test"] }))
                .unwrap();
        let said = |idle: (CheckOutcome, &str), thrown: Option<(CheckOutcome, &str)>| {
            let thrown = thrown.map(|(outcome, output)| ran(outcome, output));
            let witness = Witness::of_both(&ran(idle.0, idle.1), thrown.as_ref(), &check);
            (witness.said, witness.why)
        };
        let fails = (WitnessSaid::FailsWithout, None);
        let could_not = |why| (WitnessSaid::CouldNotTry, Some(why));
        let assertion = "AssertionError: 404 !== 201";
        assert_eq!(said((Failed, assertion), None), fails);
        let missing = "Error: Cannot find module './orders.js'";
        assert_eq!(
            said((Failed, missing), None),
            could_not(WitnessWhy::SubjectIsNew)
        );
        assert_eq!(
            said((Passed, ""), Some((Passed, ""))),
            (WitnessSaid::PassesWithout, None)
        );
        let threw = "Error: create is out: this run is without the work";
        assert_eq!(
            said((Passed, ""), Some((Failed, threw))),
            could_not(WitnessWhy::OnlyCalled)
        );
        // It waited for something that does nothing.
        assert_eq!(said((TimedOut, ""), Some((Failed, threw))), fails);
        assert_eq!(
            said((TimedOut, ""), Some((TimedOut, ""))),
            could_not(WitnessWhy::TimedOut)
        );
    }
}
