//! One job: putting new bytes in a file's place, whole or not at all.
//!
//! The bytes are written to a draft beside the file, which then takes its name
//! in one step, so the file is the old one or the new one at every moment,
//! whatever stops in between. The draft carries what the file had besides its
//! bytes: its mode, its attributes and, on Windows, who may use it.

use std::io::{Error, Write};
use std::path::Path;

use tempfile::TempPath;

use crate::Codebase;

/// How a draft's name begins: one left by a killed process is told by it.
const DRAFT: &str = ".shadows-save-";

/// Why the bytes did not take the file's place.
#[derive(Debug)]
pub(crate) enum NotReplaced {
    /// The file is no longer the one the caller read.
    Changed,
    Failed(Error),
}

impl From<Error> for NotReplaced {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

/// New bytes written and flushed beside the file they are for; dropping it
/// removes them.
pub(crate) struct Draft(TempPath);

impl Draft {
    /// A draft that will replace the file at `real`.
    pub(crate) fn over(real: &Path, bytes: &[u8]) -> Result<Self, Error> {
        writable(real)?;
        let draft = named(real)?.into_temp_path();
        // The copy brings the mode and the attributes; its bytes then go.
        std::fs::copy(real, &draft)?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&draft)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        #[cfg(windows)]
        access::copy(real, &draft)?;
        Ok(Self(draft))
    }

    /// Takes the name of the file at `real`, if that file's bytes still have `hash`.
    pub(crate) fn replace(self, real: &Path, hash: &str) -> Result<(), NotReplaced> {
        if Codebase::hash(&std::fs::read(real)?) != hash {
            return Err(NotReplaced::Changed);
        }
        std::fs::rename(&self.0, real).map_err(|error| {
            // Windows answers "access denied" for a file held open: say which it is.
            NotReplaced::Failed(writable(real).err().unwrap_or(error))
        })
    }

    /// Makes the file at `target`, in a folder that is there, unless something
    /// stands there by now.
    pub(crate) fn create(target: &Path, bytes: &[u8]) -> Result<(), NotReplaced> {
        let mut draft = named(target)?;
        draft.write_all(bytes)?;
        draft.as_file().sync_all()?;
        match draft.into_temp_path().persist_noclobber(target) {
            Ok(()) => Ok(()),
            Err(refused) if refused.error.kind() == std::io::ErrorKind::AlreadyExists => {
                Err(NotReplaced::Changed)
            }
            Err(refused) => Err(refused.error.into()),
        }
    }
}

impl Codebase {
    /// Puts `bytes` in the place of the file at `real`, whole or not at all,
    /// while it still holds `was`. False when somebody wrote it meanwhile.
    pub fn replace_file(real: &Path, was: &[u8], bytes: &[u8]) -> Result<bool, Error> {
        match Draft::over(real, bytes)?.replace(real, &Codebase::hash(was)) {
            Ok(()) => Ok(true),
            Err(NotReplaced::Changed) => Ok(false),
            Err(NotReplaced::Failed(error)) => Err(error),
        }
    }
}

/// An empty draft beside `target`.
fn named(target: &Path) -> Result<tempfile::NamedTempFile, Error> {
    let folder = target
        .parent()
        .ok_or_else(|| Error::other("the file has no folder"))?;
    let mut draft = tempfile::Builder::new();
    // Made as any new file is: one of tempfile's own is private to its owner on
    // Unix and marked temporary on Windows, and the saved file would stay so.
    draft
        .prefix(DRAFT)
        .suffix(".tmp")
        .make_in(folder, |path| std::fs::File::create_new(path))
}

/// Whether this process may write the file at `real` now. A rename asks the
/// folder only, so without this it would replace a file the person may not
/// write; and Windows then names a file another program holds open.
fn writable(real: &Path) -> Result<(), Error> {
    let mut open = std::fs::OpenOptions::new();
    open.write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // To write it, and to remove it as the rename does.
        const GENERIC_WRITE: u32 = 0x4000_0000;
        const DELETE: u32 = 0x0001_0000;
        open.access_mode(GENERIC_WRITE | DELETE);
    }
    open.open(real).map(drop)
}

/// Who may use a file, on Windows: a copy takes its folder's rules, not the
/// ones a person set on the file itself.
#[cfg(windows)]
mod access {
    use std::io::Error;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, GetFileSecurityW, SetFileSecurityW,
    };

    /// Gives `to` the access list of `from`.
    #[allow(unsafe_code)] // Two calls std has no safe form of.
    pub(super) fn copy(from: &Path, to: &Path) -> Result<(), Error> {
        let wide =
            |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
        let (from, to) = (wide(from), wide(to));
        let mut needed = 0;
        // SAFETY: `from` ends with a zero and outlives the call; no buffer is given, so the
        // call writes `needed` only.
        unsafe {
            GetFileSecurityW(
                from.as_ptr(),
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                0,
                &mut needed,
            );
        }
        if needed == 0 {
            return unless_unsupported();
        }
        // Whole words, since the descriptor holds aligned structures.
        let mut list = vec![0_u64; (needed as usize).div_ceil(8)];
        // SAFETY: `list` holds at least the `needed` bytes the call may write.
        let read = unsafe {
            GetFileSecurityW(
                from.as_ptr(),
                DACL_SECURITY_INFORMATION,
                list.as_mut_ptr().cast(),
                needed,
                &mut needed,
            )
        };
        // SAFETY: `list` is the descriptor the call above filled, checked first.
        if read == 0
            || unsafe {
                SetFileSecurityW(
                    to.as_ptr(),
                    DACL_SECURITY_INFORMATION,
                    list.as_mut_ptr().cast(),
                )
            } == 0
        {
            return unless_unsupported();
        }
        Ok(())
    }

    /// The last call's failure, but none on a disk that keeps no access lists
    /// (FAT, some network folders): there is nothing to carry over.
    fn unless_unsupported() -> Result<(), Error> {
        let error = Error::last_os_error();
        match error.raw_os_error() {
            Some(1 | 50) => Ok(()),
            _ => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DRAFT, Draft, NotReplaced};
    use crate::Codebase;

    /// A process killed after the draft is written and before it takes the
    /// file's name leaves the draft and the file as it was; the next save is
    /// not in its way.
    #[test]
    fn a_stop_before_the_rename_leaves_the_file_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("ملف.txt");
        std::fs::write(&file, "old").unwrap();
        std::mem::forget(Draft::over(&file, b"half").unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");

        let hash = Codebase::hash(b"old");
        let next = Draft::over(&file, b"new").unwrap();
        next.replace(&file, &hash).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        let left = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with(DRAFT)
            })
            .count();
        assert_eq!(left, 1, "only the killed one's draft is left");
    }

    /// Another program writes the file, or makes it, while the draft is made.
    #[test]
    fn a_file_written_meanwhile_is_not_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a.txt");
        std::fs::write(&file, "old").unwrap();
        let draft = Draft::over(&file, b"mine").unwrap();
        std::fs::write(&file, "theirs").unwrap();
        let refused = draft.replace(&file, &Codebase::hash(b"old"));
        assert!(matches!(refused, Err(NotReplaced::Changed)));
        let refused = Draft::create(&file, b"mine");
        assert!(matches!(refused, Err(NotReplaced::Changed)));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs");
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}
