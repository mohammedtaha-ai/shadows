//! One job: how the daemon starts Shadows' own assistant engine (`shadows-assistant`), and
//! what the engine is told as it starts.
//!
//! The engine is an ACP agent like the others, so a session on it is a `ManagedConnection::Acp`.
//! It holds a pass of the daemon's relay and never a provider's key.
use shadows_process::ProcessSpec;
use std::path::{Path, PathBuf};

/// The daemon's hidden subcommand that is the engine.
pub const SUBCOMMAND: &str = "assistant";
/// Holds the [`Launch`] as JSON.
pub const LAUNCH_ENV: &str = "SHADOWS_ASSISTANT";

/// Where the engine keeps a conversation in its agent's folder. `None` for an id it never gave.
pub fn conversation(home: &Path, session: &str) -> Option<PathBuf> {
    let id = uuid::Uuid::parse_str(session).ok()?;
    Some(home.join("conversations").join(format!("{id}.jsonl")))
}

/// Whether the engine has the conversation `session`.
pub fn holds(home: &Path, session: &str) -> bool {
    conversation(home, session).is_some_and(|file| file.is_file())
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Launch {
    /// The relay: `http://127.0.0.1:<port>/provider`.
    pub base_url: String,
    /// What the relay takes from this session, in place of a key.
    pub pass: String,
    /// The agent's own folder: its instructions, its skills and its conversations.
    pub home: PathBuf,
    pub models: Vec<LaunchModel>,
    pub model: String,
    /// The provider is Anthropic itself, so what only its API has may be sent.
    pub anthropic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LaunchModel {
    pub id: String,
    pub window: u32,
}

impl std::fmt::Debug for Launch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Launch")
            .field("base_url", &self.base_url)
            .field("home", &self.home)
            .field("models", &self.models)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

/// The program that holds the engine: the daemon's own.
#[derive(Debug, Clone)]
pub struct AssistantProgram(pub PathBuf);

impl AssistantProgram {
    /// `stored` are the agent's own variables, for the servers its tools run in.
    pub fn process_spec(
        &self,
        cwd: &Path,
        launch: &Launch,
        stored: &[(String, String)],
    ) -> ProcessSpec {
        let mut env = crate::inherited();
        env.extend_from_slice(stored);
        // The relay is on this machine: a proxy must not be asked for it.
        for name in ["NO_PROXY", "no_proxy"] {
            let held = env.iter().rev().find(|(key, _)| key == name);
            let value = match held {
                Some((_, value)) if !value.is_empty() => format!("{value},127.0.0.1,localhost"),
                _ => "127.0.0.1,localhost".into(),
            };
            env.push((name.into(), value));
        }
        env.push((
            LAUNCH_ENV.into(),
            serde_json::to_string(launch).expect("a launch is plain data"),
        ));
        ProcessSpec {
            executable: self.0.clone(),
            args: vec![SUBCOMMAND.into()],
            cwd: cwd.to_path_buf(),
            env,
            capture_stdout: true,
            pipe_stdin: true,
        }
    }
}
