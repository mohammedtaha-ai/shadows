//! One job: a shell on a terminal of its own, for a person to type in.
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{self, Read, Write};
use std::sync::Mutex;
use tokio::sync::{mpsc, oneshot};

use crate::ProcessSpec;

/// An open terminal. Dropping it hangs up, which ends the shell and what it started.
pub struct Terminal {
    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    input: mpsc::Sender<Vec<u8>>,
    pid: Option<u32>,
}

/// What the shell writes, and its exit code once it ended.
pub struct TerminalOutput {
    pub bytes: mpsc::Receiver<Vec<u8>>,
    pub ended: oneshot::Receiver<u32>,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.clamp(2, 500),
        cols: cols.clamp(2, 1000),
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn failed(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

/// Starts `spec`'s program on a new terminal; its two pipe settings mean nothing here.
pub fn open_terminal(
    spec: &ProcessSpec,
    cols: u16,
    rows: u16,
) -> io::Result<(Terminal, TerminalOutput)> {
    let pair = native_pty_system()
        .openpty(size(cols, rows))
        .map_err(failed)?;
    let mut command = CommandBuilder::new(&spec.executable);
    command.args(&spec.args);
    command.cwd(&spec.cwd);
    command.env_clear();
    for (name, value) in &spec.env {
        command.env(name, value);
    }
    let mut child = pair.slave.spawn_command(command).map_err(failed)?;
    // The shell holds the only other end, so its exit ends the reading below.
    drop(pair.slave);
    let pid = child.process_id();
    let killer = child.clone_killer();
    let mut reader = pair.master.try_clone_reader().map_err(failed)?;
    let mut writer = pair.master.take_writer().map_err(failed)?;
    let (output, bytes) = mpsc::channel(256);
    let (input, mut typed) = mpsc::channel::<Vec<u8>>(256);
    let (exit, ended) = oneshot::channel();
    // The library reads, writes and waits by blocking, so each has a thread of its own.
    std::thread::spawn(move || {
        let mut buffer = [0; 16 * 1024];
        while let Ok(read @ 1..) = reader.read(&mut buffer) {
            if output.blocking_send(buffer[..read].to_vec()).is_err() {
                return;
            }
        }
    });
    std::thread::spawn(move || {
        while let Some(bytes) = typed.blocking_recv() {
            if writer
                .write_all(&bytes)
                .and_then(|()| writer.flush())
                .is_err()
            {
                return;
            }
        }
    });
    std::thread::spawn(move || {
        let code = child.wait().map_or(1, |status| status.exit_code());
        let _ = exit.send(code);
    });
    tracing::info!(pid, cwd = %spec.cwd.display(), "process.terminal_opened");
    let terminal = Terminal {
        master: Mutex::new(pair.master),
        killer: Mutex::new(killer),
        input,
        pid,
    };
    Ok((terminal, TerminalOutput { bytes, ended }))
}

impl Terminal {
    pub async fn write(&self, bytes: Vec<u8>) -> io::Result<()> {
        self.input
            .send(bytes)
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))
    }

    pub fn resize(&self, cols: u16, rows: u16) -> io::Result<()> {
        self.master
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .resize(size(cols, rows))
            .map_err(failed)
    }

    /// Hangs up: an interactive shell passes it on to its jobs. What ignores it in the
    /// shell's own group is killed.
    pub fn close(&self) {
        let _ = self
            .killer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .kill();
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            crate::launch::Launch::kill_group(pid);
        }
        tracing::info!(pid = self.pid, "process.terminal_closed");
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self
            .killer
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .kill();
    }
}
