//! Explicit child environments and lifetime containment.
use crate::ProcessSpec;
use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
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

    fn command(spec: &ProcessSpec, persistent: bool) -> Command {
        let mut command = Command::new(&spec.executable);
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
        {
            use process_wrap::tokio::{CreationFlags, JobObject};
            // Asked for by us, so that the job leaves waking the child to `wake`.
            let mut suspended = CreationFlags(Default::default());
            suspended.0.0 = windows_sys::Win32::System::Threading::CREATE_SUSPENDED;
            wrapped.wrap(suspended);
            wrapped.wrap(JobObject);
        }
        #[cfg(unix)]
        wrapped.wrap(process_wrap::tokio::ProcessSession);
        wrapped
    }

    /// Starts a managed child. What ends its whole tree holds it before it runs.
    pub(super) fn start(spec: &ProcessSpec) -> std::io::Result<Box<dyn ChildWrapper>> {
        let child = Self::managed(spec).spawn()?;
        #[cfg(windows)]
        Self::wake(child.as_ref())?;
        Ok(child)
    }

    /// Lets a child run that was made suspended, with one call on that child. Left to itself,
    /// `JobObject` finds the child's thread by reading every thread of the machine, and Windows
    /// answers one such reader at a time: with 13,000 threads, all of Shadows together could
    /// start no more than 7 commands a second.
    #[cfg(windows)]
    #[allow(unsafe_code)] // Neither std nor windows-sys has this call.
    fn wake(child: &dyn ChildWrapper) -> std::io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{HANDLE, NTSTATUS};
        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn NtResumeProcess(process: HANDLE) -> NTSTATUS;
        }
        let handle = child
            .process_handle()
            .ok_or_else(|| std::io::Error::other("the new program ended before it ran"))?;
        // SAFETY: the handle is borrowed from the child for this call, and std opened it with
        // every right. No other pointer is passed.
        let status = unsafe { NtResumeProcess(handle.as_raw_handle()) };
        if status < 0 {
            // Dropping the child ends it, so nothing stays behind suspended.
            return Err(std::io::Error::other(format!(
                "the new program could not be let run: {status:#x}"
            )));
        }
        Ok(())
    }

    pub(super) fn persistent(spec: &ProcessSpec) -> Command {
        let mut command = Self::command(spec, true);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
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
