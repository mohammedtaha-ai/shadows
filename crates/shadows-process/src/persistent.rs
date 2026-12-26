//! Persistent top-level processes; managed harness children use the normal spawn.
use crate::ProcessSpec;
use std::{io, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub started_at: u64,
    pub executable: PathBuf,
}
impl ProcessIdentity {
    /// Compare an OS process instance, not merely a reusable pid.
    pub fn is_current(&self) -> io::Result<bool> {
        Ok(inspect_process(self.pid)?.as_ref() == Some(self))
    }

    /// Ends this very process, never another that was given its pid since. On Unix it is asked
    /// (`SIGTERM`) unless `force`; Windows has no such request, so there it always ends at once.
    /// `false` when it is already gone.
    #[cfg(unix)]
    #[allow(unsafe_code)] // `kill` takes integers and borrows nothing.
    pub fn end(&self, force: bool) -> io::Result<bool> {
        let pid = libc::pid_t::try_from(self.pid).map_err(io::Error::other)?;
        if !self.is_current()? {
            return Ok(false);
        }
        let signal = if force { libc::SIGKILL } else { libc::SIGTERM };
        // SAFETY: no pointer is passed, and the pid was just found to be this process.
        if unsafe { libc::kill(pid, signal) } == 0 {
            Ok(true)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    #[cfg(windows)]
    #[allow(unsafe_code)] // The handle is opened, used and closed here.
    pub fn end(&self, _force: bool) -> io::Result<bool> {
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };
        // SAFETY: OpenProcess receives no borrowed pointers; Handle owns the returned handle.
        let raw = unsafe { OpenProcess(PROCESS_TERMINATE, 0, self.pid) };
        if raw.is_null() {
            let error = io::Error::last_os_error();
            return if self.is_current()? {
                Err(error)
            } else {
                Ok(false)
            };
        }
        let handle = Handle(raw);
        // While the handle is open the pid is not given out again, so what is checked is what ends.
        if !self.is_current()? {
            return Ok(false);
        }
        // SAFETY: the handle is open and was opened with PROCESS_TERMINATE.
        if unsafe { TerminateProcess(handle.0, 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(true)
    }
}

#[cfg(windows)]
struct Handle(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Drop for Handle {
    #[allow(unsafe_code)] // Closes the one handle it owns.
    fn drop(&mut self) {
        // SAFETY: this guard owns the handle and closes it exactly once.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Start an independent process without pipe or kill-on-owner-close ownership.
pub fn spawn_persistent(spec: ProcessSpec) -> io::Result<ProcessIdentity> {
    spawn(spec, None)
}

/// The same, and what the process says on stderr is written to `log`.
pub fn spawn_persistent_logged(
    spec: ProcessSpec,
    log: std::fs::File,
) -> io::Result<ProcessIdentity> {
    spawn(spec, Some(log))
}

fn spawn(spec: ProcessSpec, log: Option<std::fs::File>) -> io::Result<ProcessIdentity> {
    if spec.capture_stdout
        || spec.pipe_stdin
        || !spec.executable.is_absolute()
        || !spec.cwd.is_absolute()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "persistent launch requires absolute paths and closed stdio",
        ));
    }
    let mut command = crate::launch::Launch::persistent(&spec, log);
    let mut child = command.spawn()?;
    let identity = match identify(child.id(), &spec.executable) {
        Ok(Some(identity)) => identity,
        result => {
            let _ = child.kill();
            let _ = child.wait();
            return match result {
                Err(error) => Err(error),
                _ => Err(io::Error::other(
                    "persistent process exited before identification",
                )),
            };
        }
    };
    // Reap when possible without imposing a lifetime on the independent process.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(identity)
}

/// Linux wakes a vfork parent before the child's exec installs its new image,
/// so `/proc/<pid>/exe` can still name the launcher for a moment. Wait until
/// the recorded image is the one launched; Windows creates it atomically.
fn identify(pid: u32, executable: &std::path::Path) -> io::Result<Option<ProcessIdentity>> {
    #[cfg(unix)]
    {
        let expected = std::fs::canonicalize(executable)?;
        for _ in 0..200 {
            match inspect_process(pid)? {
                Some(identity)
                    if std::fs::canonicalize(&identity.executable).ok().as_ref()
                        == Some(&expected) =>
                {
                    return Ok(Some(identity));
                }
                Some(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
                None => return Ok(None),
            }
        }
        Err(io::Error::other(
            "persistent process image did not match its executable",
        ))
    }
    #[cfg(not(unix))]
    {
        let _ = executable;
        inspect_process(pid)
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // OS identity inspection is isolated here; callers use a safe API.
pub fn inspect_process(pid: u32) -> io::Result<Option<ProcessIdentity>> {
    use windows_sys::Win32::{
        Foundation::{ERROR_INVALID_PARAMETER, FILETIME},
        System::Threading::{
            GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    };
    // SAFETY: OpenProcess receives no borrowed pointers; Handle owns the returned handle.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            return Ok(None);
        }
        return Err(error);
    }
    let handle = Handle(raw);
    let mut exit = 0;
    if unsafe { GetExitCodeProcess(handle.0, &mut exit) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if exit != 259 {
        return Ok(None);
    }
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut creation, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
    if unsafe { GetProcessTimes(handle.0, &mut creation, &mut ended, &mut kernel, &mut user) } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    if unsafe { QueryFullProcessImageNameW(handle.0, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let executable = PathBuf::from(
        String::from_utf16(&buffer[..length as usize])
            .map_err(|_| io::Error::other("process image path is not valid UTF-16"))?,
    );
    Ok(Some(ProcessIdentity {
        pid,
        executable,
        started_at: (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime),
    }))
}

#[cfg(unix)]
pub fn inspect_process(pid: u32) -> io::Result<Option<ProcessIdentity>> {
    let root = PathBuf::from(format!("/proc/{pid}"));
    let stat = match std::fs::read_to_string(root.join("stat")) {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let rest = stat
        .rsplit_once(") ")
        .ok_or_else(|| io::Error::other("invalid process stat"))?
        .1;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if fields.first() == Some(&"Z") {
        return Ok(None);
    }
    let started_at = fields
        .get(19)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| io::Error::other("invalid process creation time"))?;
    let executable = match std::fs::read_link(root.join("exe")) {
        // Linux says so when the file was replaced, as every new build does. The process is still
        // the one started from that path.
        Ok(value) => match value
            .to_str()
            .and_then(|path| path.strip_suffix(" (deleted)"))
        {
            Some(path) => PathBuf::from(path),
            None => value,
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    Ok(Some(ProcessIdentity {
        pid,
        started_at,
        executable,
    }))
}
