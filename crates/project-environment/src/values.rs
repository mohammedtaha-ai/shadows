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

#[cfg(test)]
mod tests {
    use super::EnvironmentValues;
    use core_secrets::Secrets;

    /// The names that route an agent's session are refused in an agent's own environment;
    /// a project may save them, so its values must drop every one on the way to a session.
    #[test]
    fn a_project_never_hands_an_agent_a_routing_name() {
        let routing = [
            "CLAUDE_CONFIG_DIR",
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "ANTHROPIC_MODEL",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
            "ANTHROPIC_SMALL_FAST_MODEL",
            "ANTHROPIC_CUSTOM_MODEL_OPTION",
            "CLAUDE_CODE_MAX_CONTEXT_TOKENS",
            "CLAUDE_CODE_AUTO_COMPACT_WINDOW",
        ];
        for name in routing {
            assert!(Secrets::reserved_env_name(name), "{name}");
            // Windows reads a variable's name in any case.
            for name in [name.to_owned(), name.to_ascii_lowercase()] {
                let values = EnvironmentValues {
                    variables: vec![
                        (name.clone(), "synthetic".into()),
                        ("PORT".into(), "1".into()),
                    ],
                    secrets: vec![(name.clone(), "synthetic".into())],
                    stamp: String::new(),
                };
                assert_eq!(values.for_agents(), [("PORT".into(), "1".into())], "{name}");
                assert_eq!(values.for_commands().len(), 3, "{name}");
            }
        }
    }
}
