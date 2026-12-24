//! The OS random generator behind the verifier and the pending store file name.
use std::io;

pub(super) fn bytes() -> io::Result<[u8; 32]> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("OS random generator failed"))?;
    Ok(bytes)
}
