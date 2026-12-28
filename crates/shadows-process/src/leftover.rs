//! One job: ending a managed tree whose daemon was killed before it could.
//!
//! On Windows the Job Object ends the tree with its owner. On Linux a killed daemon leaves
//! the session it started, so the next one ends it, once it has proved the session is still
//! the one recorded: the operating system reuses process ids.
use crate::ProcessIdentity;
use std::io;

impl ProcessIdentity {
    /// Ends the session this process leads, and says whether there was one to end.
    #[cfg(unix)]
    #[allow(unsafe_code)] // `getsid` and `kill` take plain integers and borrow nothing.
    pub fn end_left_behind(&self) -> io::Result<bool> {
        let Some(now) = crate::inspect_process(self.pid)? else {
            return Ok(false);
        };
        // The image may change after the start (`sh` runs its last command in place), so the
        // start time is the identity here.
        let Ok(pid) = libc::pid_t::try_from(self.pid) else {
            return Ok(false);
        };
        // SAFETY: both calls take integers only.
        let leads = unsafe { libc::getsid(pid) } == pid;
        if now.started_at != self.started_at || !leads {
            return Ok(false);
        }
        if unsafe { libc::kill(-pid, libc::SIGKILL) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(true)
    }

    #[cfg(not(unix))]
    pub fn end_left_behind(&self) -> io::Result<bool> {
        Ok(false)
    }
}
