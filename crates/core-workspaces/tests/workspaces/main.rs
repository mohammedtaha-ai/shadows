//! The `Workspaces` service on real repositories, by the real Git, in temporary folders.
mod applying;
mod changes;
mod combining;
mod commands;
mod deleting;
mod edits;
#[cfg(windows)]
mod held_files;
mod hooks;
mod opening;
mod overruled;
mod recovery;
mod settings;
mod support;
mod taken_over;
