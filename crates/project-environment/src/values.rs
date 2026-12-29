//! One job: a project's variables and secrets on their way to a process.
use crate::Redactor;

/// Names that would redirect or break the agent itself rather than serve the project: its
/// account, its configuration, its own runtime. The project's commands still get them.
const AGENT_OWNED_PREFIXES: [&str; 4] = ["ANTHROPIC_", "CLAUDE_", "CODEX_", "SHADOWS_"];
const AGENT_OWNED: [&str; 5] = [
    "CLAUDECODE",
    "HOME",
    "NODE_OPTIONS",
    "OPENAI_BASE_URL",
    "PATH",
];

/// Clear values, resolved for one start. Never stored, and never printed: `Debug` names nothing.
#[derive(Clone, Default)]
pub struct EnvironmentValues {
    pub(crate) variables: Vec<(String, String)>,
    pub(crate) secrets: Vec<(String, String)>,
    pub(crate) stamp: String,
}

impl std::fmt::Debug for EnvironmentValues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EnvironmentValues(..)")
    }
}

impl EnvironmentValues {
    /// Whether an agent's own session is opened without `name`.
    pub fn kept_from_agents(name: &str) -> bool {
        let upper = name.to_ascii_uppercase();
        AGENT_OWNED.contains(&upper.as_str())
            || AGENT_OWNED_PREFIXES.iter().any(|p| upper.starts_with(p))
    }

    /// For the project's own programs: the variables, then the secrets over them.
    pub fn for_commands(&self) -> Vec<(String, String)> {
        self.variables
            .iter()
            .chain(&self.secrets)
            .cloned()
            .collect()
    }

    /// For an agent's session, whose shell inherits them.
    pub fn for_agents(&self) -> Vec<(String, String)> {
        let mut values = self.for_commands();
        values.retain(|(name, _)| !Self::kept_from_agents(name));
        values
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.secrets
            .iter()
            .chain(&self.variables)
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Changes whenever a value does, and says nothing of it: a session opened under another
    /// stamp holds old values.
    pub fn stamp(&self) -> &str {
        &self.stamp
    }

    /// Takes the secrets out of what a program prints.
    pub fn redactor(&self) -> Redactor {
        Redactor::new(&self.secrets)
    }
}
