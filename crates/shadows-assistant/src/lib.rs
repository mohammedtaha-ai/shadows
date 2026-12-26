//! Shadows' own assistant engine: an ACP agent that talks to the model itself.
//!
//! The daemon starts it as `shadows assistant` and speaks ACP with it over its standard
//! streams, as it does with Claude Code's adapter. Here are the loop between the model and its
//! tools, the conversation on disk, and which tool asks the person first.
mod agent;
mod model;
mod prompt;
mod session;
#[cfg(test)]
mod tests;
mod tools;
mod turn;

pub use agent::serve;
