//! Starts AYLUL's Node sidecar, relays the window's calls over stdio, stops it on exit.
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

/// The stdio protocol this window speaks to the sidecar; it rises only when a method breaks.
const SIDECAR_PROTOCOL: u32 = 1;

/// The only methods the window may call (sidecar `makeHandlers`).
pub const METHODS: &[&str] = &[
    "hello",
    "state",
    "steps",
    "request.answer",
    "refusal.preview",
    "refusal.approve",
    "refusal.dismiss",
    "hooks.preview",
    "hooks.install",
];

/// How long a call waits, for the sidecar to be ready and then for its answer.
const PATIENCE: Duration = Duration::from_secs(10);

/// The calls without an answer yet; `None` once the sidecar's output has ended.
type Waiting = Arc<Mutex<Option<HashMap<u64, Sender<Value>>>>>;

pub struct Sidecar {
    child: Mutex<Child>,
    /// `None` once `stop` has closed it.
    stdin: Mutex<Option<ChildStdin>>,
    waiting: Waiting,
    next: AtomicU64,
}

impl Sidecar {
    /// Starts the program. It takes calls once `agree` has succeeded.
    fn spawn(node: &Path, script: &Path, hook_exe: &Path) -> std::io::Result<Self> {
        let mut command = Command::new(node);
        command
            .arg(script)
            .env("AYLUL_HOOK_EXE", hook_exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn()?;
        let stdin = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let stdout = child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let readers = waiting.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let Ok(reply) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let Some(id) = reply.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                let sender = readers
                    .lock()
                    .unwrap()
                    .as_mut()
                    .and_then(|waiting| waiting.remove(&id));
                if let Some(sender) = sender {
                    let _ = sender.send(reply);
                }
            }
            // Nobody answers any more: dropping the senders wakes every caller now.
            readers.lock().unwrap().take();
        });
        Ok(Self {
            child: Mutex::new(child),
            stdin: Mutex::new(Some(stdin)),
            waiting,
            next: AtomicU64::new(1),
        })
    }

    /// A sidecar that does not speak this window's version answers with its error code.
    fn agree(&self) -> Result<(), String> {
        self.call("hello", json!({ "protocol": SIDECAR_PROTOCOL }))
            .map(|_| ())
    }

    fn forget(&self, id: u64) {
        if let Some(waiting) = self.waiting.lock().unwrap().as_mut() {
            waiting.remove(&id);
        }
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        if !METHODS.contains(&method) {
            return Err("unknown_method".into());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = channel();
        match self.waiting.lock().unwrap().as_mut() {
            Some(waiting) => waiting.insert(id, sender),
            None => return Err("sidecar_unavailable".into()),
        };
        let mut line = json!({ "id": id, "method": method, "params": params }).to_string();
        line.push('\n');
        let sent = match self.stdin.lock().unwrap().as_mut() {
            Some(stdin) => stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()),
            None => Err(std::io::ErrorKind::BrokenPipe.into()),
        };
        if sent.is_err() {
            self.forget(id);
            return Err("sidecar_unavailable".into());
        }
        let reply = receiver
            .recv_timeout(PATIENCE)
            .map_err(|error| match error {
                RecvTimeoutError::Timeout => {
                    self.forget(id);
                    "sidecar_timeout"
                }
                RecvTimeoutError::Disconnected => "sidecar_unavailable",
            })?;
        match reply.get("error").and_then(Value::as_str) {
            Some(code) => Err(code.to_string()),
            None => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
        }
    }

    /// Closes stdin, so the sidecar removes hook.json and exits by itself;
    /// kills it only if it is still running 3 s later.
    pub fn stop(&self) {
        drop(self.stdin.lock().unwrap().take());
        let mut child = self.child.lock().unwrap();
        for _ in 0..60 {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

enum Phase {
    /// Being started. The program is here from the moment it runs, so that an exit ends it.
    Starting(Option<Arc<Sidecar>>),
    Ready(Arc<Sidecar>),
    /// It could not start, or the app is ending; the rest of the app does without it.
    Off,
}

/// Managed state: the sidecar starts on its own thread, so that no window waits for it.
pub struct SidecarState {
    phase: Mutex<Phase>,
    changed: Condvar,
}

impl SidecarState {
    pub fn off() -> Arc<Self> {
        Self::at(Phase::Off)
    }

    fn at(phase: Phase) -> Arc<Self> {
        Arc::new(Self {
            phase: Mutex::new(phase),
            changed: Condvar::new(),
        })
    }

    fn start(node: PathBuf, script: PathBuf, hook_exe: PathBuf) -> Arc<Self> {
        let state = Self::at(Phase::Starting(None));
        let owner = state.clone();
        std::thread::spawn(move || {
            if let Err(error) = owner.bring_up(&node, &script, &hook_exe) {
                eprintln!("aylul: sidecar did not start: {error}");
            }
        });
        state
    }

    fn bring_up(&self, node: &Path, script: &Path, hook_exe: &Path) -> Result<(), String> {
        let sidecar = {
            // Held while the program starts: `stop` finds it running or not started at all.
            let mut phase = self.phase.lock().unwrap();
            if matches!(*phase, Phase::Off) {
                return Ok(());
            }
            match Sidecar::spawn(node, script, hook_exe) {
                Ok(sidecar) => {
                    let sidecar = Arc::new(sidecar);
                    *phase = Phase::Starting(Some(sidecar.clone()));
                    sidecar
                }
                Err(error) => {
                    *phase = Phase::Off;
                    self.changed.notify_all();
                    return Err(error.to_string());
                }
            }
        };
        let agreed = sidecar.agree();
        let mut phase = self.phase.lock().unwrap();
        if matches!(*phase, Phase::Off) {
            return Ok(());
        }
        *phase = match agreed {
            Ok(()) => Phase::Ready(sidecar.clone()),
            Err(_) => Phase::Off,
        };
        self.changed.notify_all();
        drop(phase);
        if agreed.is_err() {
            sidecar.stop();
        }
        agreed
    }

    /// A call made while the sidecar starts waits for it.
    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let sidecar = {
            let phase = self.phase.lock().unwrap();
            let (phase, _) = self
                .changed
                .wait_timeout_while(phase, PATIENCE, |phase| matches!(phase, Phase::Starting(_)))
                .unwrap();
            match &*phase {
                Phase::Ready(sidecar) => sidecar.clone(),
                _ => return Err("sidecar_unavailable".into()),
            }
        };
        sidecar.call(method, params)
    }

    pub fn stop(&self) {
        let phase = std::mem::replace(&mut *self.phase.lock().unwrap(), Phase::Off);
        self.changed.notify_all();
        if let Phase::Starting(Some(sidecar)) | Phase::Ready(sidecar) = phase {
            sidecar.stop();
        }
    }
}

/// Development locations; the installed app's locations are not decided yet.
pub fn start_default() -> Arc<SidecarState> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let node = std::env::var_os("AYLUL_NODE")
        .map(PathBuf::from)
        .unwrap_or_else(|| "node".into());
    let script = std::env::var_os("AYLUL_SIDECAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../sidecar/src/main.ts"));
    let hook_exe = std::env::var_os("AYLUL_HOOK_EXE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let target = std::env::var_os("CARGO_TARGET_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| manifest.join("../hook/target"));
            target.join("release").join("aylul-hook.exe")
        });
    SidecarState::start(node, script, hook_exe)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    fn echo() -> Sidecar {
        echo_on("unused.exe").expect("node on PATH")
    }

    /// The fixture speaks another protocol when started with `other-protocol.exe`.
    fn echo_on(hook: &str) -> Result<Sidecar, String> {
        let sidecar = Sidecar::spawn(Path::new("node"), &fixture(), Path::new(hook)).unwrap();
        sidecar.agree().map(|()| sidecar)
    }

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sidecar/echo-fixture.mjs")
    }

    fn starting(hook: &str) -> Arc<SidecarState> {
        SidecarState::start("node".into(), fixture(), hook.into())
    }

    #[test]
    fn a_call_reaches_the_sidecar_and_returns_its_result() {
        let sidecar = echo();
        assert_eq!(
            sidecar.call("state", json!({ "x": 1 })),
            Ok(json!({ "x": 1 }))
        );
        sidecar.stop();
    }

    #[test]
    fn a_sidecar_error_code_comes_back_as_the_error() {
        let sidecar = echo();
        assert_eq!(
            sidecar.call("request.answer", json!({})),
            Err("not_pending".to_string())
        );
        sidecar.stop();
    }

    #[test]
    fn an_unlisted_method_is_refused_before_it_reaches_the_sidecar() {
        let sidecar = echo();
        assert_eq!(
            sidecar.call("shell.exec", json!({})),
            Err("unknown_method".to_string())
        );
        sidecar.stop();
    }

    #[test]
    fn stop_lets_the_sidecar_exit_by_itself() {
        let sidecar = echo();
        sidecar.stop();
        // A killed process exits with code 1 on Windows; closing stdin lets it end with 0.
        let status = sidecar
            .child
            .lock()
            .unwrap()
            .try_wait()
            .unwrap()
            .expect("exited");
        assert!(status.success());
        assert_eq!(
            sidecar.call("state", json!({})),
            Err("sidecar_unavailable".to_string())
        );
    }

    #[test]
    fn a_sidecar_of_another_protocol_fails_start() {
        let refused = echo_on("other-protocol.exe");
        let error = refused.err().expect("start refused");
        assert_eq!(error, "protocol_unsupported");
    }

    #[test]
    fn a_call_made_while_the_sidecar_starts_waits_for_it() {
        let state = starting("unused.exe");
        assert_eq!(
            state.call("state", json!({ "x": 1 })),
            Ok(json!({ "x": 1 }))
        );
        state.stop();
    }

    #[test]
    fn stopping_while_it_starts_ends_the_program_and_wakes_its_callers() {
        let state = starting("never-ready.exe");
        let program = loop {
            if let Phase::Starting(Some(sidecar)) = &*state.phase.lock().unwrap() {
                break sidecar.clone();
            }
            std::thread::yield_now();
        };
        let caller = std::thread::spawn({
            let state = state.clone();
            move || state.call("state", json!({}))
        });
        let started = std::time::Instant::now();
        state.stop();
        assert_eq!(caller.join().unwrap(), Err("sidecar_unavailable".into()));
        assert!(started.elapsed() < PATIENCE / 2);
        assert!(program.child.lock().unwrap().try_wait().unwrap().is_some());
    }

    #[test]
    fn a_sidecar_that_dies_wakes_the_call_it_did_not_answer() {
        let sidecar = echo();
        let started = std::time::Instant::now();
        assert_eq!(
            sidecar.call("steps", json!({ "die": true })),
            Err("sidecar_unavailable".to_string())
        );
        assert!(started.elapsed() < PATIENCE / 2);
        sidecar.stop();
    }

    #[test]
    fn no_sidecar_answers_unavailable() {
        let state = SidecarState::off();
        assert_eq!(
            state.call("state", json!({})),
            Err("sidecar_unavailable".to_string())
        );
    }
}
