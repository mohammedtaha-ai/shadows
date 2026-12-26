//! One job: the commands of each project that are running, from their start to their end.
//!
//! A run belongs to the daemon: it ends with it, and what a killed daemon left is ended by
//! the next. Its output is held in memory only, with every secret's value taken out.
use crate::output::{Lines, Ring, printed_url};
use crate::{
    CommandLine, Environment, EnvironmentError, EnvironmentEvent, Redactor, RunCommand, RunOutput,
    RunState, RunView,
};
use core_db::Storage;
use core_projects::ProjectId;
use shadows_process::{ProcessHandle, ProcessSpec};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::{broadcast, watch};

/// The setup script, run and watched as a command.
pub(crate) const SETUP: &str = "setup";
/// How long a command has to end by itself once asked: `docker compose` needs up to ten
/// seconds to stop its containers.
const END_WAIT: Duration = Duration::from_secs(10);
/// How long an executor waits for the setup script.
const SETUP_WAIT: Duration = Duration::from_secs(15 * 60);
/// How many lines a watcher is given of what was printed before it came.
const BACKLOG: usize = 1_000;
const MAX_OUTPUT_LINES: usize = 2_000;

type Key = (ProjectId, String);

#[derive(Default)]
pub(crate) struct Runs {
    entries: Mutex<HashMap<Key, Entry>>,
    watchers: Mutex<HashMap<ProjectId, broadcast::Sender<EnvironmentEvent>>>,
    /// One start at a time, so two askers cannot start one command twice.
    starting: tokio::sync::Mutex<()>,
    closed: std::sync::atomic::AtomicBool,
}

struct Entry {
    view: RunView,
    output: Ring,
    stop: watch::Sender<bool>,
    ended: watch::Receiver<bool>,
}

/// A watcher of one project: what is running and what it printed, then everything new.
pub struct EnvironmentWatch {
    backlog: VecDeque<EnvironmentEvent>,
    live: broadcast::Receiver<EnvironmentEvent>,
}

impl EnvironmentWatch {
    pub async fn next(&mut self) -> Option<EnvironmentEvent> {
        if let Some(event) = self.backlog.pop_front() {
            return Some(event);
        }
        match self.live.recv().await {
            Ok(event) => Some(event),
            Err(broadcast::error::RecvError::Lagged(_)) => Some(EnvironmentEvent::Lagged),
            Err(broadcast::error::RecvError::Closed) => None,
        }
    }
}

impl Runs {
    fn entries(&self) -> MutexGuard<'_, HashMap<Key, Entry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sender(&self, project: &ProjectId) -> broadcast::Sender<EnvironmentEvent> {
        self.watchers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(project.clone())
            .or_insert_with(|| broadcast::channel(1024).0)
            .clone()
    }

    pub(crate) fn tell(&self, project: &ProjectId, event: EnvironmentEvent) {
        let _ = self.sender(project).send(event);
    }

    fn view(&self, key: &Key) -> Option<RunView> {
        self.entries().get(key).map(|entry| entry.view.clone())
    }

    /// Adds what a command printed, and the address when this is the first it named.
    fn printed(&self, key: &Key, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        let sender = self.sender(&key.0);
        // Sent under the lock, so a watcher's backlog and its live lines neither overlap
        // nor leave a gap.
        let mut entries = self.entries();
        let Some(entry) = entries.get_mut(key) else {
            return;
        };
        let first = entry.output.add(&lines);
        if first < 200
            && let Some(url) = lines.iter().find_map(|line| printed_url(line))
            && !entry
                .view
                .url
                .as_deref()
                .is_some_and(|known| known.starts_with(&url))
        {
            entry.view.url = Some(url);
            let _ = sender.send(EnvironmentEvent::Run {
                run: entry.view.clone(),
            });
        }
        let _ = sender.send(EnvironmentEvent::Lines {
            command_id: key.1.clone(),
            first,
            lines,
        });
    }
}

impl Environment {
    /// Starts a command, or the setup script as `setup`, with the project's values. A running
    /// one is left alone and answered, unless `restart` asks for a new start.
    pub async fn run(
        &self,
        project: &ProjectId,
        command: &str,
        restart: bool,
    ) -> Result<RunView, EnvironmentError> {
        self.run_in(project, command, restart, None).await
    }

    /// `run` in `folder`, a plan's own; one that runs in another folder is moved only by
    /// `restart`.
    pub async fn run_in(
        &self,
        project: &ProjectId,
        command: &str,
        restart: bool,
        folder: Option<&Path>,
    ) -> Result<RunView, EnvironmentError> {
        let shown = folder.map(|folder| folder.to_string_lossy().into_owned());
        let runs = &self.inner.runs;
        let _one = runs.starting.lock().await;
        if runs.closed.load(std::sync::atomic::Ordering::Acquire) {
            return Err(EnvironmentError::Stopping);
        }
        let key = (project.clone(), command.to_owned());
        if let Some(view) = runs.view(&key)
            && view.state == RunState::Running
        {
            if !restart && view.folder == shown {
                return Ok(view);
            }
            if !restart {
                return Err(EnvironmentError::NotStarted(format!(
                    "`{command}` runs in {} now; ask with restart to run it here instead",
                    view.folder.as_deref().unwrap_or("the project's own folder")
                )));
            }
            self.end(&key).await;
        }
        let root = self.root(project).await?;
        let (content, _) = self.current(project, &root).await?;
        let root = match folder {
            Some(folder) => dunce::canonicalize(folder)
                .map_err(|_| EnvironmentError::NotStarted("the plan's folder is gone".into()))?,
            None => root,
        };
        let values = self.values(project).await?;
        // Values a repository's file suggests reach the command the person starts.
        let mut env = Self::base_env();
        env.extend(
            content
                .variables
                .iter()
                .map(|v| (v.name.clone(), v.value.clone())),
        );
        env.extend(values.for_commands());
        let mut digest = None;
        let (name, spec, url, script) = if command == SETUP {
            let script = content
                .setup
                .here()
                .ok_or_else(|| EnvironmentError::NoCommand(SETUP.into()))?;
            digest = Some(Self::digest(script));
            let (spec, file) = Self::script(script, &root, env)?;
            ("Setup".to_owned(), spec, None, file)
        } else {
            let found = content
                .commands
                .iter()
                .find(|c| c.id == command)
                .ok_or_else(|| EnvironmentError::NoCommand(command.into()))?;
            let url = found
                .url
                .clone()
                .or_else(|| found.port.map(|port| format!("http://localhost:{port}")));
            (
                found.name.clone(),
                Self::spec(found, &root, env)?,
                url,
                None,
            )
        };
        let mut handle = shadows_process::spawn(spec).map_err(|error| {
            EnvironmentError::NotStarted(format!("{name} did not start: {error}"))
        })?;
        let stdio = handle
            .take_stdio()
            .ok_or_else(|| EnvironmentError::NotStarted(format!("{name} gave no output")))?;
        let pid = handle.id();
        let view = RunView {
            command_id: command.to_owned(),
            name,
            state: RunState::Running,
            pid,
            exit_code: None,
            url,
            folder: shown,
            started_at: Storage::now(),
            ended_at: None,
        };
        let (stop, stopping) = watch::channel(false);
        let (finished, ended) = watch::channel(false);
        {
            let sender = runs.sender(project);
            runs.entries().insert(
                key.clone(),
                Entry {
                    view: view.clone(),
                    output: Ring::default(),
                    stop,
                    ended,
                },
            );
            let _ = sender.send(EnvironmentEvent::Run { run: view.clone() });
        }
        if let Some(pid) = pid
            && let Ok(Some(identity)) = shadows_process::inspect_process(pid)
            && let Err(error) = self
                .inner
                .store
                .remember_process(&key.0, &key.1, &identity)
                .await
        {
            tracing::warn!(%error, "environment.process_unrecorded");
        }
        tracing::info!(project_id = %project, command, pid, "environment.run_started");
        let environment = self.clone();
        let redactor = values.redactor();
        tokio::spawn(async move {
            environment
                .supervise(key.clone(), handle, stdio, stopping, redactor)
                .await;
            drop(script);
            if let Some(digest) = digest {
                environment.setup_ended(&key.0, digest).await;
            }
            finished.send_replace(true);
        });
        Ok(view)
    }

    fn digest(script: &str) -> String {
        core_db::CommandContext::fingerprint("environment.setup", &script.into())
    }

    async fn setup_ended(&self, project: &ProjectId, digest: String) {
        let view = self.inner.runs.view(&(project.clone(), SETUP.into()));
        if view.is_some_and(|v| v.state == RunState::Exited && v.exit_code == Some(0))
            && let Err(error) = self.inner.store.record_setup(project, digest).await
        {
            tracing::warn!(%error, "environment.setup_unrecorded");
        }
    }

    /// Runs the saved setup script unless this very script already ended well here, and
    /// waits for it. The text of the refusal carries its last lines.
    pub async fn ensure_setup(&self, project: &ProjectId) -> Result<(), EnvironmentError> {
        let Some((_, content)) = self.inner.store.saved(project).await? else {
            return Ok(());
        };
        let Some(script) = content.setup.here() else {
            return Ok(());
        };
        if self.inner.store.setup_done(project).await? == Some(Self::digest(script)) {
            return Ok(());
        }
        self.run(project, SETUP, false).await?;
        let output = self.output(project, SETUP, 15, SETUP_WAIT).await?;
        if output.run.state == RunState::Exited && output.run.exit_code == Some(0) {
            return Ok(());
        }
        let how = match (output.run.state, output.run.exit_code) {
            (RunState::Running, _) => "has not finished after 15 minutes".into(),
            (RunState::Stopped, _) => "was stopped".into(),
            (_, Some(code)) => format!("failed with exit code {code}"),
            (_, None) => "was killed".into(),
        };
        Err(EnvironmentError::NotStarted(format!(
            "the project's setup {how}:\n{}",
            output.lines.join("\n")
        )))
    }

    /// Prepares `folder`, a worktree of the project, with the saved setup script, unless `done`
    /// says this very script prepared it. Answers the script's digest once it ended well.
    pub async fn setup_in(
        &self,
        project: &ProjectId,
        folder: &Path,
        done: Option<&str>,
    ) -> Result<Option<String>, EnvironmentError> {
        let Some((_, content)) = self.inner.store.saved(project).await? else {
            return Ok(None);
        };
        let Some(script) = content.setup.here() else {
            return Ok(None);
        };
        let digest = Self::digest(script);
        if done == Some(digest.as_str()) {
            return Ok(None);
        }
        let values = self.values(project).await?;
        let mut env = Self::base_env();
        env.extend(values.for_commands());
        let (spec, _script) = Self::script(script, folder, env)?;
        let failed = |how: String| {
            EnvironmentError::NotStarted(format!("the setup of the plan's folder {how}"))
        };
        let mut handle =
            shadows_process::spawn(spec).map_err(|e| failed(format!("did not start: {e}")))?;
        let (stdin, stdout, stderr) =
            (handle.take_stdio()).ok_or_else(|| failed("gave no output".into()))?;
        drop(stdin);
        let out = tokio::spawn(last_output(stdout, values.redactor()));
        let err = tokio::spawn(last_output(stderr, values.redactor()));
        let ended = tokio::time::timeout(SETUP_WAIT, handle.wait()).await;
        if ended.is_err() {
            handle.end_tree(END_WAIT).await;
        }
        let printed = tokio::time::timeout(Duration::from_secs(2), async {
            let (out, err) = tokio::join!(out, err);
            [out.unwrap_or_default(), err.unwrap_or_default()].join("\n")
        });
        let printed = printed.await.unwrap_or_default();
        match ended {
            Ok(Ok(status)) if status.success() => Ok(Some(digest)),
            Ok(Ok(status)) => Err(failed(format!("failed, {status}:\n{}", printed.trim()))),
            Ok(Err(error)) => Err(failed(format!("was lost: {error}"))),
            Err(_) => Err(failed(format!(
                "has not finished after 15 minutes:\n{}",
                printed.trim()
            ))),
        }
    }

    async fn supervise(
        &self,
        key: Key,
        mut handle: ProcessHandle,
        (stdin, stdout, stderr): (
            shadows_process::ChildIn,
            shadows_process::ChildOut,
            shadows_process::ChildErr,
        ),
        mut stopping: watch::Receiver<bool>,
        redactor: Redactor,
    ) {
        // Nobody types into a run: a command that asks for input reads its end instead of
        // waiting for ever. The terminal is for the others.
        drop(stdin);
        let out = tokio::spawn(self.clone().read(key.clone(), stdout, redactor.clone()));
        let err = tokio::spawn(self.clone().read(key.clone(), stderr, redactor));
        let mut stopped = false;
        while !handle.has_exited() {
            let asked =
                tokio::time::timeout(Duration::from_millis(100), stopping.wait_for(|stop| *stop));
            if asked.await.is_ok() {
                stopped = true;
                handle.end_tree(END_WAIT).await;
                break;
            }
        }
        let status = handle.wait().await;
        // The tree is gone, so both pipes are at their end, unless a program left the
        // session and still holds one.
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            let _ = tokio::join!(out, err);
        })
        .await;
        let exit_code = status.ok().and_then(|status| status.code());
        let sender = self.inner.runs.sender(&key.0);
        if let Some(entry) = self.inner.runs.entries().get_mut(&key) {
            entry.view.state = if stopped {
                RunState::Stopped
            } else {
                RunState::Exited
            };
            entry.view.pid = None;
            entry.view.exit_code = exit_code;
            entry.view.ended_at = Some(Storage::now());
            let _ = sender.send(EnvironmentEvent::Run {
                run: entry.view.clone(),
            });
        }
        if let Err(error) = self.inner.store.forget_process(&key.0, &key.1).await {
            tracing::warn!(%error, "environment.process_unforgotten");
        }
        let (project, command) = (&key.0, &key.1);
        tracing::info!(project_id = %project, command, stopped, exit_code, "environment.run_ended");
    }

    async fn read(self, key: Key, mut stream: impl AsyncRead + Unpin, mut redactor: Redactor) {
        let mut buffer = vec![0; 16 * 1024];
        let mut lines = Lines::default();
        while let Ok(read @ 1..) = stream.read(&mut buffer).await {
            let safe = redactor.push(&buffer[..read]);
            self.inner.runs.printed(&key, lines.push(&safe));
        }
        let rest = redactor.finish();
        let mut last = lines.push(&rest);
        last.extend(lines.finish());
        self.inner.runs.printed(&key, last);
    }

    /// Stops a command and answers once its whole tree is gone. One that is not running
    /// answers how it ended.
    pub async fn stop(
        &self,
        project: &ProjectId,
        command: &str,
    ) -> Result<RunView, EnvironmentError> {
        let key = (project.clone(), command.to_owned());
        self.end(&key).await;
        self.inner
            .runs
            .view(&key)
            .ok_or_else(|| EnvironmentError::Invalid(format!("`{command}` is not running")))
    }

    /// Stops what runs in `folder`, a plan's own, before the folder goes.
    pub async fn stop_in(&self, project: &ProjectId, folder: &Path) {
        let shown = folder.to_string_lossy();
        for run in self.runs(project) {
            if run.state == RunState::Running && run.folder.as_deref() == Some(&*shown) {
                self.end(&(project.clone(), run.command_id)).await;
            }
        }
    }

    async fn end(&self, key: &Key) {
        let ended = {
            let entries = self.inner.runs.entries();
            let Some(entry) = entries.get(key) else {
                return;
            };
            entry.stop.send_replace(true);
            entry.ended.clone()
        };
        let mut ended = ended;
        let _ = ended.wait_for(|done| *done).await;
    }

    /// The project's runs, running and ended, in the order of their names.
    pub fn runs(&self, project: &ProjectId) -> Vec<RunView> {
        let mut views: Vec<_> = self
            .inner
            .runs
            .entries()
            .iter()
            .filter(|((of, _), _)| of == project)
            .map(|(_, entry)| entry.view.clone())
            .collect();
        views.sort_by(|a, b| a.command_id.cmp(&b.command_id));
        views
    }

    /// The last `lines` lines a command printed in its latest run. With `wait`, answers
    /// earlier only when the run ends: for a command that finishes, such as a test.
    pub async fn output(
        &self,
        project: &ProjectId,
        command: &str,
        lines: usize,
        wait: Duration,
    ) -> Result<RunOutput, EnvironmentError> {
        let key = (project.clone(), command.to_owned());
        let missing =
            || EnvironmentError::Invalid(format!("`{command}` has not run since Shadows started"));
        if !wait.is_zero() {
            let mut ended = {
                let entries = self.inner.runs.entries();
                entries.get(&key).ok_or_else(missing)?.ended.clone()
            };
            let _ = tokio::time::timeout(wait, ended.wait_for(|done| *done)).await;
        }
        let entries = self.inner.runs.entries();
        let entry = entries.get(&key).ok_or_else(missing)?;
        let (first, lines) = entry.output.last(lines.clamp(1, MAX_OUTPUT_LINES));
        Ok(RunOutput {
            run: entry.view.clone(),
            first,
            lines,
        })
    }

    /// Watches a project's environment: each run and its last lines, then everything new.
    pub async fn watch(&self, project: &ProjectId) -> Result<EnvironmentWatch, EnvironmentError> {
        self.require_live(project).await?;
        let entries = self.inner.runs.entries();
        let live = self.inner.runs.sender(project).subscribe();
        let mut backlog = VecDeque::new();
        for ((_, id), entry) in entries.iter().filter(|((of, _), _)| of == project) {
            backlog.push_back(EnvironmentEvent::Run {
                run: entry.view.clone(),
            });
            let (first, lines) = entry.output.last(BACKLOG);
            if entry.output.end() > 0 {
                backlog.push_back(EnvironmentEvent::Lines {
                    command_id: id.clone(),
                    first,
                    lines,
                });
            }
        }
        Ok(EnvironmentWatch { backlog, live })
    }

    /// Ends what a daemon that was killed left running, then starts the commands a person
    /// asked to have started. Called once, before anything is served.
    pub async fn start(&self) -> Result<(), EnvironmentError> {
        for (project, command, identity) in self.inner.store.remembered_processes().await? {
            match identity.end_left_behind() {
                Ok(true) => {
                    tracing::info!(project_id = %project, command, "environment.leftover_ended");
                }
                Ok(false) => {}
                Err(error) => tracing::warn!(%error, command, "environment.leftover_kept"),
            }
        }
        self.inner.store.forget_processes().await?;
        for (project, content) in self.inner.store.every().await? {
            for command in content.commands.iter().filter(|c| c.auto_start) {
                if let Err(error) = self.run(&project, &command.id, false).await {
                    tracing::warn!(%error, project_id = %project, command = command.id,
                        "environment.auto_start_failed");
                }
            }
        }
        Ok(())
    }

    /// Ends the runs of a project that was removed.
    pub async fn forget(&self, project: &ProjectId) {
        self.close_terminals(Some(project));
        let _one = self.inner.runs.starting.lock().await;
        for view in self.runs(project) {
            self.end(&(project.clone(), view.command_id)).await;
        }
        self.inner.runs.entries().retain(|(of, _), _| of != project);
    }

    pub(crate) fn is_closed(&self) -> bool {
        let closed = &self.inner.runs.closed;
        closed.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Ends every run. No run starts after it.
    pub async fn shut_down(&self) {
        let runs = &self.inner.runs;
        runs.closed
            .store(true, std::sync::atomic::Ordering::Release);
        self.close_terminals(None);
        // Waits for a start in progress, whose process must be ended too.
        let _one = runs.starting.lock().await;
        let keys: Vec<Key> = runs.entries().keys().cloned().collect();
        let mut ending = tokio::task::JoinSet::new();
        for key in keys {
            let environment = self.clone();
            ending.spawn(async move { environment.end(&key).await });
        }
        ending.join_all().await;
    }

    /// What a command inherits from the daemon: its environment, less whatever looks like a
    /// credential and what Claude Code sets for its own children.
    fn base_env() -> Vec<(String, String)> {
        std::env::vars()
            .filter(|(name, _)| {
                let name = name.to_ascii_uppercase();
                !["KEY", "TOKEN", "SECRET", "PASSWORD", "CREDENTIAL"]
                    .iter()
                    .any(|part| name.contains(part))
                    && !name.starts_with("CLAUDE")
                    && !name.starts_with("ANTHROPIC_")
                    && !name.starts_with("SHADOWS_")
            })
            .collect()
    }

    fn spec(
        command: &RunCommand,
        root: &Path,
        mut env: Vec<(String, String)>,
    ) -> Result<ProcessSpec, EnvironmentError> {
        let folder = root.join(command.folder.as_deref().unwrap_or("."));
        let cwd = dunce::canonicalize(&folder)
            .ok()
            .filter(|folder| folder.starts_with(root) && folder.is_dir())
            .ok_or_else(|| {
                EnvironmentError::NotStarted(format!(
                    "{}: its folder is missing or outside the project",
                    command.name
                ))
            })?;
        if let Some(port) = command.port
            && !env.iter().any(|(name, _)| name == "PORT")
        {
            env.push(("PORT".into(), port.to_string()));
        }
        let (executable, args) = match &command.run {
            CommandLine::Program { program, args } => {
                (Self::program(program, &cwd, &env)?, args.clone())
            }
            CommandLine::Shell { line } => Self::shell(line, &mut env),
        };
        Ok(ProcessSpec {
            executable,
            args,
            cwd,
            env,
            capture_stdout: true,
            pipe_stdin: true,
        })
    }

    /// `./tool` is the project's own; a bare name is looked for on the command's `PATH`.
    fn program(
        program: &str,
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<PathBuf, EnvironmentError> {
        let named = Path::new(program);
        let wanted = if named.components().count() > 1 && named.is_relative() {
            cwd.join(named).to_string_lossy().into_owned()
        } else {
            program.to_owned()
        };
        let path = env
            .iter()
            .rev()
            .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
            .map(|(_, value)| OsString::from(value))
            .unwrap_or_default();
        shadows_process::find_command(&wanted, &path).ok_or_else(|| {
            EnvironmentError::NotStarted(format!("`{program}` was not found on this machine"))
        })
    }

    fn shell(line: &str, env: &mut Vec<(String, String)>) -> (PathBuf, Vec<String>) {
        if cfg!(windows) {
            // `cmd` expands the variable before it parses the line, so the person's quotes
            // reach it as they were written.
            env.push(("SHADOWS_LINE".into(), line.into()));
            let args = ["/D", "/S", "/C", "%SHADOWS_LINE%"].map(String::from);
            return ("cmd.exe".into(), args.to_vec());
        }
        ("/bin/sh".into(), vec!["-c".into(), line.into()])
    }

    fn script(
        script: &str,
        root: &Path,
        env: Vec<(String, String)>,
    ) -> Result<(ProcessSpec, Option<tempfile::TempPath>), EnvironmentError> {
        let (executable, args, file) = if cfg!(windows) {
            let failed = |error: std::io::Error| EnvironmentError::NotStarted(error.to_string());
            let file = tempfile::Builder::new()
                .prefix("shadows-setup-")
                .suffix(".cmd")
                .tempfile()
                .map_err(failed)?
                .into_temp_path();
            std::fs::write(&file, script.replace("\r\n", "\n").replace('\n', "\r\n"))
                .map_err(failed)?;
            let path = file.to_string_lossy().into_owned();
            ("cmd.exe", vec!["/D".into(), "/C".into(), path], Some(file))
        } else {
            let args = ["-e", "-c", script].map(String::from).to_vec();
            ("/bin/sh", args, None)
        };
        Ok((
            ProcessSpec {
                executable: executable.into(),
                args,
                cwd: root.to_path_buf(),
                env,
                capture_stdout: true,
                pipe_stdin: true,
            },
            file,
        ))
    }
}

/// The last lines a script printed, its secrets taken out.
async fn last_output(mut stream: impl AsyncRead + Unpin, mut redactor: Redactor) -> String {
    const KEPT: usize = 4 * 1024;
    let mut kept = Vec::new();
    let mut buffer = vec![0; 16 * 1024];
    while let Ok(read @ 1..) = stream.read(&mut buffer).await {
        kept.extend(redactor.push(&buffer[..read]));
        if kept.len() > KEPT * 4 {
            kept.drain(..kept.len() - KEPT);
        }
    }
    kept.extend(redactor.finish());
    let from = kept.len().saturating_sub(KEPT);
    String::from_utf8_lossy(&kept[from..]).into_owned()
}
