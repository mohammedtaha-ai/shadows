//! The `Workspaces` service on real repositories, by the real Git, in temporary folders.
mod applying;
mod brought_in;
mod changes;
mod combining;
mod commands;
mod deleting;
mod edits;
#[cfg(windows)]
mod held_files;
mod hooks;
mod line_ends;
mod opening;
mod overruled;
mod own_programs;
mod prepared;
mod recovery;
mod settings;
mod support;
mod taken_over;
mod without;
