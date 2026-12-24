//! One job: the terminals a person has open in a project's folder.
//!
//! A terminal lives here, not in the page that shows it: a page that comes back finds the
//! same shell and what it last printed. It ends when its shell does, when the person closes
//! it, with its project and with the daemon. Its bytes go to its viewers only: never to a
//! log, an event or an agent.
use crate::{Environment, EnvironmentError, TerminalView};
use core_db::Storage;
use core_projects::ProjectId;
use shadows_process::{ProcessSpec, Terminal, TerminalOutput};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::{broadcast, watch};

/// What a page that opens again is given of what was printed.
const SCROLLBACK: usize = 262_144;
const MOST: usize = 16;

#[derive(Default)]
pub(crate) struct Terminals {
    open: Mutex<HashMap<String, Arc<Held>>>,
}

struct Held {
    project: ProjectId,
    view: TerminalView,
    terminal: Terminal,
    printed: Mutex<Printed>,
    /// The shell's exit code once it ended.
    ended: watch::Sender<Option<u32>>,
}

struct Printed {
    last: VecDeque<u8>,
    live: broadcast::Sender<Arc<[u8]>>,
}

/// One viewer of a terminal: what it last printed, then what it prints.
pub struct TerminalViewer {
    held: Arc<Held>,
    pub backlog: Vec<u8>,
    live: broadcast::Receiver<Arc<[u8]>>,
    ended: watch::Receiver<Option<u32>>,
}

/// What a viewer hears next.
pub enum TerminalFrame {
    Bytes(Arc<[u8]>),
    /// The viewer fell behind and must open the terminal again to see it whole.
    Lost,
    Ended(u32),
}

impl TerminalViewer {
    pub async fn next(&mut self) -> TerminalFrame {
        tokio::select! {
            biased;
            bytes = self.live.recv() => match bytes {
                Ok(bytes) => TerminalFrame::Bytes(bytes),
                Err(_) => TerminalFrame::Lost,
            },
            code = self.ended.wait_for(Option::is_some) => {
                TerminalFrame::Ended(code.ok().and_then(|code| *code).unwrap_or(1))
            }
        }
    }

    pub async fn write(&self, bytes: Vec<u8>) -> std::io::Result<()> {
        self.held.terminal.write(bytes).await
    }

    pub fn resize(&self, cols: u16, rows: u16) -> std::io::Result<()> {
        self.held.terminal.resize(cols, rows)
    }
}

impl Terminals {
    fn open(&self) -> MutexGuard<'_, HashMap<String, Arc<Held>>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn of(&self, project: &ProjectId) -> Vec<Arc<Held>> {
        let mut held: Vec<_> = self
            .open()
            .values()
            .filter(|held| held.project == *project)
            .cloned()
            .collect();
        held.sort_by(|a, b| a.view.opened_at.cmp(&b.view.opened_at));
        held
    }
}

impl Environment {
    /// The project's open terminals, oldest first.
    pub fn terminals(&self, project: &ProjectId) -> Vec<TerminalView> {
        let held = self.inner.terminals.of(project);
        held.iter().map(|held| held.view.clone()).collect()
    }

    /// Opens the person's own shell in the project's folder, with the project's values.
    pub async fn open_terminal(
        &self,
        project: &ProjectId,
        cols: u16,
        rows: u16,
    ) -> Result<TerminalView, EnvironmentError> {
        if self.is_closed() {
            return Err(EnvironmentError::Stopping);
        }
        let cwd = self.root(project).await?;
        let taken = self.inner.terminals.of(project);
        if taken.len() >= MOST {
            return Err(EnvironmentError::Invalid(format!(
                "{MOST} terminals are open; close one first"
            )));
        }
        let (program, args) = Self::login_shell();
        let mut env: Vec<_> = std::env::vars()
            .filter(|(name, _)| !name.starts_with("CLAUDE") && !name.starts_with("SHADOWS_"))
            .collect();
        env.push(("TERM".into(), "xterm-256color".into()));
        env.push(("COLORTERM".into(), "truecolor".into()));
        env.extend(self.values(project).await?.for_commands());
        let spec = ProcessSpec {
            executable: program.into(),
            args,
            cwd,
            env,
            capture_stdout: true,
            pipe_stdin: true,
        };
        let (terminal, output) = shadows_process::open_terminal(&spec, cols, rows)
            .map_err(|error| EnvironmentError::NotStarted(format!("no terminal: {error}")))?;
        // The smallest number no open one has, so closing the first does not rename the rest.
        let number = (1..)
            .find(|n| !taken.iter().any(|held| held.view.number == *n))
            .unwrap_or(1);
        let view = TerminalView {
            id: uuid::Uuid::new_v4().to_string(),
            number,
            opened_at: Storage::now(),
        };
        let held = Arc::new(Held {
            project: project.clone(),
            view: view.clone(),
            terminal,
            printed: Mutex::new(Printed {
                last: VecDeque::new(),
                live: broadcast::channel(1024).0,
            }),
            ended: watch::channel(None).0,
        });
        self.inner
            .terminals
            .open()
            .insert(view.id.clone(), held.clone());
        // A daemon that began to stop meanwhile has already closed what it saw.
        if self.is_closed() {
            self.close_terminal(project, &view.id);
            return Err(EnvironmentError::Stopping);
        }
        tokio::spawn(self.clone().follow(held, output));
        Ok(view)
    }

    async fn follow(self, held: Arc<Held>, mut output: TerminalOutput) {
        let code = loop {
            tokio::select! {
                biased;
                Some(bytes) = output.bytes.recv() => held.print(&bytes),
                code = &mut output.ended => break code.unwrap_or(1),
            }
        };
        // What the shell printed last may still be on its way.
        let rest = async {
            while let Some(bytes) = output.bytes.recv().await {
                held.print(&bytes);
            }
        };
        let _ = tokio::time::timeout(std::time::Duration::from_millis(300), rest).await;
        self.inner.terminals.open().remove(&held.view.id);
        held.ended.send_replace(Some(code));
    }

    /// Closes a terminal and what runs in it; one already gone is closed.
    pub fn close_terminal(&self, project: &ProjectId, id: &str) {
        let held = {
            let mut open = self.inner.terminals.open();
            match open.get(id) {
                Some(held) if held.project == *project => open.remove(id),
                _ => None,
            }
        };
        if let Some(held) = held {
            held.terminal.close();
        }
    }

    pub(crate) fn close_terminals(&self, project: Option<&ProjectId>) {
        let ids: Vec<_> = self
            .inner
            .terminals
            .open()
            .values()
            .filter(|held| project.is_none_or(|project| held.project == *project))
            .map(|held| (held.project.clone(), held.view.id.clone()))
            .collect();
        for (project, id) in ids {
            self.close_terminal(&project, &id);
        }
    }

    /// Joins an open terminal; `None` when the project has none of that id.
    pub fn view_terminal(&self, project: &ProjectId, id: &str) -> Option<TerminalViewer> {
        let held = self.inner.terminals.open().get(id).cloned()?;
        if held.project != *project {
            return None;
        }
        let (backlog, live) = {
            let printed = held.printed();
            (
                printed.last.iter().copied().collect(),
                printed.live.subscribe(),
            )
        };
        Some(TerminalViewer {
            backlog,
            live,
            ended: held.ended.subscribe(),
            held,
        })
    }

    fn login_shell() -> (String, Vec<String>) {
        if cfg!(windows) {
            return ("powershell.exe".into(), vec!["-NoLogo".into()]);
        }
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|shell| std::path::Path::new(shell).is_file());
        (shell.unwrap_or_else(|| "/bin/sh".into()), vec!["-l".into()])
    }
}

impl Held {
    fn printed(&self) -> MutexGuard<'_, Printed> {
        self.printed.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn print(&self, bytes: &[u8]) {
        let mut printed = self.printed();
        printed.last.extend(bytes);
        let over = printed.last.len().saturating_sub(SCROLLBACK);
        printed.last.drain(..over);
        let _ = printed.live.send(bytes.into());
    }
}
