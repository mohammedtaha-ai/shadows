mod account;
pub mod acp;
pub mod choices;
pub mod claude;
pub mod codex;
pub mod connection;
pub mod events;
pub mod policy;
pub mod profile;
mod signed_out;
pub mod transcript;
pub use account::{AccountKey, CliAccount, SignInMethod};
pub use signed_out::SignedOut;
pub use transcript::{Spent, Tokens, ToolCallDetail, Transcript, TranscriptKind};

/// What a CLI and the commands it runs inherit from the daemon, by name: finding programs, the
/// person's home and shell, and reaching the network behind a proxy or a private certificate.
/// A key or a token in the daemon's environment is never among them.
pub(crate) fn inherited() -> Vec<(String, String)> {
    const NAMES: &[&str] = &[
        "PATH",
        "HOME",
        "USER",
        "LOGNAME",
        "SHELL",
        "LANG",
        "LC_ALL",
        "TZ",
        "TMPDIR",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "SSH_AUTH_SOCK",
        "LOCALAPPDATA",
        "PROGRAMDATA",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "NO_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "no_proxy",
        "all_proxy",
        "NODE_EXTRA_CA_CERTS",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "REQUESTS_CA_BUNDLE",
        "CURL_CA_BUNDLE",
        "GIT_SSL_CAINFO",
    ];
    NAMES
        .iter()
        .filter_map(|key| {
            std::env::var(key)
                .ok()
                .map(|value| (key.to_string(), value))
        })
        .collect()
}

/// The settings a turn runs with. `effort` is `None` exactly
/// when the model offers none.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct TurnSettings {
    pub model: String,
    pub mode: String,
    #[schema(required)]
    pub effort: Option<String>,
}

mod usage;
