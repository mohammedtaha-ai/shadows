//! One job: running an item's check when the person asks, and keeping what it answered.
//!
//! Only a person's route reaches `try_item`: no agent has a tool for it.
use crate::files::Content;
use crate::store::TrialResult;
use crate::tool_list::LISTING_ENV;
use crate::{ExtensionKind, ExtensionLibrary, Extensions, ExtensionsError, Trial};
use core_db::{CommandContext, Storage};
use serde::{Deserialize, Serialize};
use shadows_process::ProcessSpec;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::watch;

/// How much of the end of what a check printed is searched for secrets, and how much of that is
/// kept. The searched part may begin in the middle of a secret, which no search finds, so the
/// kept part is far shorter.
const READ: usize = 64 * 1024;
const KEPT: usize = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TriedState {
    Passed,
    Failed,
    CouldNotRun,
    /// Tried here, but the item's content changed since.
    EarlierVersion,
}

/// Why a check gave no answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum NotRun {
    /// This computer has no such program.
    NoProgram { program: String },
    /// It had not ended after its own limit, and was stopped.
    TimedOut { seconds: u64 },
    /// The computer refused to start it.
    NotStarted { error: String },
    /// Something else ended it.
    Stopped,
}

/// What trying an item here gave. An item without one was not tried here.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct Tried {
    pub state: TriedState,
    pub at: String,
    pub took_ms: i64,
    /// The operating system and processor it ran on.
    pub system: String,
    pub reason: Option<NotRun>,
}

/// An item's trial and what running it here gave.
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct ItemTrial {
    /// Names the content this view shows. A run names it too, so what runs is what was shown.
    pub digest: String,
    pub trial: Option<Trial>,
    /// Why the trial the item carries cannot be used.
    pub problem: Option<String>,
    pub running: bool,
    pub tried: Option<Tried>,
    /// The end of what the check printed. `None` beside a result: it was not kept, because the
    /// saved secrets could not be read to take them out.
    pub output: Option<String>,
}

/// The item whose check runs now: one at a time on this computer.
pub(super) struct Trials(watch::Sender<Option<String>>);

impl Default for Trials {
    fn default() -> Self {
        Self(watch::Sender::new(None))
    }
}

/// Held while a check runs; dropping it lets the next one start.
struct Running<'a>(&'a Trials);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.0.send_replace(None);
    }
}

enum Turn<'a> {
    Mine(Running<'a>),
    /// This item's check ran for another press, and ended.
    Shared,
    Busy,
}

impl Trials {
    fn runs(&self, id: &str) -> bool {
        self.0.borrow().as_deref() == Some(id)
    }

    async fn turn(&self, id: &str) -> Turn<'_> {
        let mut same = false;
        let mine = self.0.send_if_modified(|now| match now {
            None => {
                *now = Some(id.to_owned());
                true
            }
            Some(running) => {
                same = running == id;
                false
            }
        });
        if mine {
            return Turn::Mine(Running(self));
        }
        if !same {
            return Turn::Busy;
        }
        let ended = |now: &Option<String>| now.as_deref() != Some(id);
        let _ = self.0.subscribe().wait_for(ended).await;
        Turn::Shared
    }
}

impl Extensions {
    /// An item's trial, and what running it here gave. It runs nothing.
    pub async fn item_trial(
        &self,
        kind: ExtensionKind,
        id: &str,
    ) -> Result<ItemTrial, ExtensionsError> {
        let (name, content, digest) = self.content(kind, id).await?;
        let results = self.store.trials(Some((kind, &name))).await?;
        let output = results.iter().find(|result| result.digest == digest);
        let (trial, problem) = match Trial::read(&content) {
            Ok(trial) => (trial, None),
            Err(problem) => (None, Some(problem)),
        };
        Ok(ItemTrial {
            trial,
            problem,
            running: self.trials.runs(id),
            output: output.and_then(|result| result.output.clone()),
            tried: Self::tried(&results, Some(&digest)),
            digest,
        })
    }

    /// Runs an item's check for the person who read it. `digest` is the content they were
    /// shown. A second press while it runs is answered by the same run.
    pub async fn try_item(
        &self,
        command_id: String,
        kind: ExtensionKind,
        id: &str,
        digest: &str,
    ) -> Result<ItemTrial, ExtensionsError> {
        let command = CommandContext::user(
            command_id,
            "extension.try",
            serde_json::json!({"kind": kind, "id": id, "digest": digest}),
        );
        if self.store.trial_replays(&command).await? {
            return self.item_trial(kind, id).await;
        }
        let running = match self.trials.turn(id).await {
            Turn::Mine(running) => running,
            Turn::Busy => {
                return Err(ExtensionsError::InvalidNative(
                    "Another item is being tried now. Try this one when it ends.".into(),
                ));
            }
            Turn::Shared => {
                self.store.save_trial(command, None).await?;
                return self.item_trial(kind, id).await;
            }
        };
        // The same command may have ended between the first look and this turn.
        if !self.store.trial_replays(&command).await? {
            let (name, content, now) = self.content(kind, id).await?;
            if now != digest {
                return Err(ExtensionsError::NativeConflict);
            }
            let trial = Trial::read(&content)
                .map_err(ExtensionsError::InvalidNative)?
                .ok_or_else(|| {
                    ExtensionsError::InvalidNative("This item carries no trial.".into())
                })?;
            let result = self.check(kind, name, now, content, trial).await;
            self.store.save_trial(command, Some(result)).await?;
        }
        drop(running);
        self.item_trial(kind, id).await
    }

    /// What each item of the library that was tried here gave, by its id.
    pub(super) async fn library_tried(
        &self,
        library: &ExtensionLibrary,
    ) -> Result<BTreeMap<String, Tried>, ExtensionsError> {
        let results = self.store.trials(None).await?;
        let mut tried = BTreeMap::new();
        for (kind, items) in [
            (ExtensionKind::Plugin, &library.plugins),
            (ExtensionKind::Skill, &library.skills),
        ] {
            for item in items {
                let of = |result: &&TrialResult| result.kind == kind && result.name == item.name;
                let own: Vec<_> = results.iter().filter(of).cloned().collect();
                if own.is_empty() {
                    continue;
                }
                // Read again each time, because a file may be changed where it lies. Content that
                // cannot be read is not the content that was tried.
                let digest = self.content(kind, &item.id).await.ok().map(|c| c.2);
                if let Some(answer) = Self::tried(&own, digest.as_deref()) {
                    tried.insert(item.id.clone(), answer);
                }
            }
        }
        Ok(tried)
    }

    /// `results` are one item's, the newest first.
    fn tried(results: &[TrialResult], digest: Option<&str>) -> Option<Tried> {
        let current = results
            .iter()
            .find(|result| Some(result.digest.as_str()) == digest);
        let result = current.or(results.first())?;
        Some(Tried {
            state: match current {
                Some(result) => result.outcome,
                None => TriedState::EarlierVersion,
            },
            at: result.started_at.clone(),
            took_ms: result.took_ms,
            system: result.system.clone(),
            reason: current.and_then(|result| result.reason.clone()),
        })
    }

    /// An item's name, its files as they lie now and their digest.
    async fn content(
        &self,
        kind: ExtensionKind,
        id: &str,
    ) -> Result<(String, Content, String), ExtensionsError> {
        let root = self.home_root.as_ref().ok_or(ExtensionsError::NotFound)?;
        let name = self.store.item_name(kind, id).await?;
        let folder = root.join("library").join(id);
        let (content, digest) = Self::blocking(move || {
            let content = Content::read(&folder)?;
            let digest = content.digest();
            Ok((content, digest))
        })
        .await?;
        Ok((name, content, digest))
    }

    async fn blocking<T: Send + 'static>(
        work: impl FnOnce() -> Result<T, ExtensionsError> + Send + 'static,
    ) -> Result<T, ExtensionsError> {
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|_| core_db::StorageError::Unavailable("extension files".into()))?
    }

    async fn check(
        &self,
        kind: ExtensionKind,
        name: String,
        digest: String,
        content: Content,
        trial: Trial,
    ) -> TrialResult {
        let started_at = Storage::now();
        let clock = Instant::now();
        let printed = Printed::default();
        let answer = Self::run(content, trial, &printed).await;
        let took_ms = clock.elapsed().as_millis().try_into().unwrap_or(i64::MAX);
        let (outcome, reason) = match answer {
            Ok(true) => (TriedState::Passed, None),
            Ok(false) => (TriedState::Failed, None),
            Err(reason) => (TriedState::CouldNotRun, Some(reason)),
        };
        // It was given no secret, but it may have read one from a file.
        let output = self.secrets.hide_saved(&printed.text()).await.ok();
        TrialResult {
            kind,
            name,
            digest,
            outcome,
            reason,
            output: output.map(|text| Printed::end_of(&text).to_owned()),
            system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            started_at,
            took_ms,
        }
    }

    /// Whether the check passed over a copy of the item, in a folder that goes with it.
    async fn run(content: Content, trial: Trial, printed: &Printed) -> Result<bool, NotRun> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let program = trial.command[0].clone();
        let Some(executable) = shadows_process::find_command(&program, &path) else {
            return Err(NotRun::NoProgram { program });
        };
        let refused = |error: String| NotRun::NotStarted { error };
        let scratch = tempfile::Builder::new()
            .prefix("shadows-trial-")
            .tempdir()
            .map_err(|error| refused(error.to_string()))?;
        let (item, temporary) = (scratch.path().join("item"), scratch.path().join("tmp"));
        let (to, beside) = (item.clone(), temporary.clone());
        Self::blocking(move || {
            content.write(&to)?;
            std::fs::create_dir_all(beside)
                .map_err(|error| ExtensionsError::InvalidNative(error.to_string()))
        })
        .await
        .map_err(|error| refused(error.to_string()))?;
        let mut child = shadows_process::spawn(ProcessSpec {
            executable,
            args: trial.command[1..].to_vec(),
            env: Self::check_env(&temporary),
            cwd: item,
            capture_stdout: true,
            pipe_stdin: true,
        })
        .map_err(|error| refused(error.to_string()))?;
        let Some((input, out, err)) = child.take_stdio() else {
            return Err(refused("it gave no output".into()));
        };
        // Nobody types into a check: one that asks reads the end of its input.
        drop(input);
        let (out, err) = (printed.clone().keep(out), printed.clone().keep(err));
        let reading = tokio::spawn(async move { tokio::join!(out, err) });
        let limit = Duration::from_secs(trial.seconds);
        let ended = tokio::time::timeout(limit, child.wait()).await;
        let grace = Duration::from_secs(2);
        if ended.is_err() {
            let _ = child.terminate_tree();
            let _ = tokio::time::timeout(grace, child.wait()).await;
        }
        // The tree is gone, so both pipes are at their end, unless a program left it and still
        // holds one.
        let _ = tokio::time::timeout(grace, reading).await;
        match ended {
            Err(_) => Err(NotRun::TimedOut {
                seconds: trial.seconds,
            }),
            Ok(Ok(status)) => match status.code() {
                Some(code) => Ok(code == 0),
                None => Err(NotRun::Stopped),
            },
            Ok(Err(_)) => Err(NotRun::Stopped),
        }
    }

    /// Enough for a program to start, and its temporary files beside the item's copy.
    fn check_env(temporary: &std::path::Path) -> Vec<(String, String)> {
        let folder = temporary.to_string_lossy().into_owned();
        let own = |name: &str| matches!(name, "TEMP" | "TMP" | "TMPDIR");
        LISTING_ENV
            .iter()
            .filter_map(|name| {
                let value = if own(name) {
                    folder.clone()
                } else {
                    std::env::var(name).ok()?
                };
                Some(((*name).to_owned(), value))
            })
            .collect()
    }
}

/// The end of what a check printed, on either stream, in the order it came.
#[derive(Clone, Default)]
struct Printed(Arc<Mutex<Vec<u8>>>);

impl Printed {
    async fn keep(self, mut stream: impl AsyncRead + Unpin) {
        let mut buffer = vec![0; 8 * 1024];
        while let Ok(read @ 1..) = stream.read(&mut buffer).await {
            let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            kept.extend_from_slice(&buffer[..read]);
            let over = kept.len().saturating_sub(READ);
            kept.drain(..over);
        }
    }

    fn text(&self) -> String {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&kept).trim_end().to_owned()
    }

    fn end_of(text: &str) -> &str {
        let mut from = text.len().saturating_sub(KEPT);
        while !text.is_char_boundary(from) {
            from += 1;
        }
        &text[from..]
    }
}
