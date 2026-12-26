//! Explicit child environments and lifetime containment.
use crate::ProcessSpec;
use process_wrap::tokio::{CommandWrap, KillOnDrop};
use std::process::{Command, Stdio};

pub(super) struct Launch;

impl Launch {
    /// Whether any process of the group a managed child leads is still there.
    #[cfg(unix)]
    #[allow(unsafe_code)] // `kill` with signal 0 only asks, and takes integers.
    pub(super) fn group_lives(pid: libc::pid_t) -> bool {
        // SAFETY: no pointer is passed and no signal is sent.
        unsafe { libc::kill(-pid, 0) == 0 }
    }

    #[cfg(unix)]
    #[allow(unsafe_code)] // `kill` takes integers and borrows nothing.
    pub(super) fn kill_group(pid: u32) {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return;
        };
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if Self::group_lives(pid) {
                // SAFETY: no pointer is passed. The group was led by the shell just hung up on,
                // and a group's id is not given out again while a member lives.
                unsafe {
                    libc::kill(-pid, libc::SIGKILL);
                }
            }
        });
    }

    /// Windows itself finds only an `.exe` by a bare name, so `npm`, `npx` and the other `.cmd`
    /// programs are looked up here, on the child's own PATH.
    #[cfg(windows)]
    fn program(spec: &ProcessSpec) -> std::path::PathBuf {
        let bare = spec.executable.components().count() == 1;
        let path = (spec.env.iter()).find(|(key, _)| key.eq_ignore_ascii_case("PATH"));
        let found = match (spec.executable.to_str(), path) {
            (Some(name), Some((_, path))) if bare => {
                crate::find_command(name, std::ffi::OsStr::new(path))
            }
            _ => None,
        };
        found.unwrap_or_else(|| spec.executable.clone())
    }

    #[cfg(not(windows))]
    fn program(spec: &ProcessSpec) -> &std::path::Path {
        &spec.executable
    }

    fn command(spec: &ProcessSpec, persistent: bool) -> Command {
        let mut command = Command::new(Self::program(spec));
        command.args(&spec.args).current_dir(&spec.cwd).env_clear();
        #[cfg(windows)]
        for key in WINDOWS_ESSENTIAL_ENV {
            // Managed children accept UTF-8 values; independent launches retain OS values.
            if persistent {
                if let Some(value) = std::env::var_os(key) {
                    command.env(key, value);
                }
            } else if let Ok(value) = std::env::var(key) {
                command.env(key, value);
            }
        }
        #[cfg(not(windows))]
        let _ = persistent;
        command.envs(spec.env.iter().map(|(key, value)| (key, value)));
        command
    }

    pub(super) fn managed(spec: &ProcessSpec) -> CommandWrap {
        let mut command = Self::command(spec, false);
        command
            .stdin(if spec.pipe_stdin {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(if spec.capture_stdout {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::piped());
        let mut wrapped = CommandWrap::from(tokio::process::Command::from(command));
        // JobObject enables kill-on-owner-close only when KillOnDrop is also registered.
        wrapped.wrap(KillOnDrop);
        #[cfg(windows)]
        wrapped.wrap(process_wrap::tokio::JobObject);
        #[cfg(unix)]
        wrapped.wrap(process_wrap::tokio::ProcessSession);
        wrapped
    }

    pub(super) fn persistent(spec: &ProcessSpec, log: Option<std::fs::File>) -> Command {
        let mut command = Self::command(spec, true);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log.map_or_else(Stdio::null, Stdio::from));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::{
                CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW,
            };
            command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        command
    }
}

/// Windows environment variables a child needs even under an otherwise
/// explicit environment. Losing any of these breaks the child in ways that
/// never reproduce on Linux.
#[cfg(windows)]
const WINDOWS_ESSENTIAL_ENV: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "ComSpec",
    "PATHEXT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
];
