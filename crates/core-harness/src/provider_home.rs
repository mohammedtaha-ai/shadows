//! One job: the configuration folder a CLI session on a saved provider reads.
//!
//! The person's own folder holds their account's sign-in, so a session on a provider never gets
//! it. It gets one of its own, made again before each opening: links to what the person wrote or
//! installed, and copies of the two files that mix that with the account, without the account.
//! The session's transcripts stay here, which is where a resume looks for them.
use crate::HarnessError;
use crate::profile_home::Homes;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// What a person writes or installs for every session. `plugins` is not linked: the CLI is told
/// where it is.
const SHARED: [&str; 8] = [
    "CLAUDE.md",
    "skills",
    "agents",
    "commands",
    "output-styles",
    "rules",
    "workflows",
    "hooks",
];

/// Settings that name an account, another way to sign in, or a model of the account.
const ACCOUNT_SETTINGS: [&str; 12] = [
    "apiKeyHelper",
    "awsAuthRefresh",
    "awsCredentialExport",
    "gcpAuthRefresh",
    "proxyAuthHelper",
    "forceLoginMethod",
    "forceLoginOrgUUID",
    "model",
    "modelOverrides",
    "fallbackModel",
    "advisorModel",
    "availableModels",
];

/// What of a project's entry in `.claude.json` is about the project and not the account.
const PROJECT_STATE: [&str; 5] = [
    "mcpServers",
    "enabledMcpjsonServers",
    "disabledMcpjsonServers",
    "hasTrustDialogAccepted",
    "allowedTools",
];

/// Where the person's own configuration is.
pub(super) struct PersonConfig {
    /// `~/.claude`.
    pub(super) dir: PathBuf,
    /// `~/.claude.json`.
    pub(super) state: PathBuf,
}

impl PersonConfig {
    pub(super) fn find() -> Option<Self> {
        let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let home = PathBuf::from(std::env::var_os(var)?);
        Some(Self {
            dir: home.join(".claude"),
            state: home.join(".claude.json"),
        })
    }
}

/// The folder every provider's home is in.
pub(super) fn root(data: &Path) -> PathBuf {
    data.join("provider-homes")
}

impl Homes {
    /// Makes `slug`'s home current and answers it.
    pub(super) async fn write_provider_home(
        &self,
        data: &Path,
        person: Option<PersonConfig>,
        slug: &str,
        models: &[String],
    ) -> Result<PathBuf, HarnessError> {
        let home = root(data).join(slug);
        std::fs::create_dir_all(&home).map_err(|_| unusable())?;
        // The person's MCP servers may hold a secret, as they do in their own folder.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700))
                .map_err(|_| unusable())?;
        }
        let _held = self.lock_home(&home).await?;
        let (settings, state) = match &person {
            Some(person) => {
                share(&person.dir, &home)?;
                (read(&person.dir.join("settings.json")), read(&person.state))
            }
            None => (Map::new(), Map::new()),
        };
        write(&home.join("settings.json"), &settings_for(settings, models))?;
        let own = home.join(".claude.json");
        write(&own, &state_for(read(&own), &state))?;
        Ok(home)
    }
}

fn unusable() -> HarnessError {
    HarnessError::ProfileInvalid("the provider's session folder cannot be written".into())
}

/// A file that is missing, or that the CLI would not read either, is empty.
fn read(path: &Path) -> Map<String, Value> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Written only when it changes: a session that is open watches these files.
fn write(path: &Path, value: &Map<String, Value>) -> Result<(), HarnessError> {
    if &read(path) == value && path.exists() {
        return Ok(());
    }
    let bytes = serde_json::to_vec_pretty(value).expect("JSON value serializes");
    Homes::replace_file(path, &bytes).map_err(|_| unusable())
}

fn settings_for(mut settings: Map<String, Value>, models: &[String]) -> Map<String, Value> {
    for name in ACCOUNT_SETTINGS {
        settings.remove(name);
    }
    if let Some(env) = settings.get_mut("env").and_then(Value::as_object_mut) {
        env.retain(|name, _| {
            !core_secrets::Secrets::reserved_env_name(name)
                && ![
                    "ANTHROPIC_",
                    "AWS_",
                    "CLAUDE_CODE_USE_",
                    "CLAUDE_CODE_OAUTH",
                ]
                .iter()
                .any(|prefix| name.starts_with(prefix))
        });
    }
    settings.insert("availableModels".into(), json!(models));
    // The CLI asks Anthropic about an address before it fetches it, whoever answers the session.
    settings.insert("skipWebFetchPreflight".into(), json!(true));
    settings
}

/// The CLI keeps its own state in the same file, so what it wrote there stays.
fn state_for(mut own: Map<String, Value>, person: &Map<String, Value>) -> Map<String, Value> {
    own.insert("hasCompletedOnboarding".into(), json!(true));
    match person.get("mcpServers") {
        Some(servers) => own.insert("mcpServers".into(), servers.clone()),
        None => own.remove("mcpServers"),
    };
    let Some(theirs) = person.get("projects").and_then(Value::as_object) else {
        return own;
    };
    let projects = own.entry("projects").or_insert_with(|| json!({}));
    let Some(projects) = projects.as_object_mut() else {
        return own;
    };
    for (path, theirs) in theirs {
        let kept: Map<_, _> = PROJECT_STATE
            .iter()
            .filter_map(|name| Some((name.to_string(), theirs.get(name)?.clone())))
            .collect();
        if kept.is_empty() {
            continue;
        }
        let ours = projects.entry(path.clone()).or_insert_with(|| json!({}));
        if let Some(ours) = ours.as_object_mut() {
            ours.extend(kept);
        }
    }
    own
}

fn share(from: &Path, home: &Path) -> Result<(), HarnessError> {
    for name in SHARED {
        let (source, target) = (from.join(name), home.join(name));
        if std::fs::read_link(&target).is_ok_and(|to| to == source) && source.exists() {
            continue;
        }
        clear(&target).map_err(|_| unusable())?;
        if source.exists() {
            link(&source, &target).map_err(|_| unusable())?;
        }
    }
    Ok(())
}

fn clear(target: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(target) {
        Err(_) => Ok(()),
        // Only a link or our own copy is ever here; a link is removed, never followed.
        Ok(meta) if meta.is_symlink() => {
            std::fs::remove_file(target).or_else(|_| std::fs::remove_dir(target))
        }
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(target),
        Ok(_) => std::fs::remove_file(target),
    }
}

#[cfg(unix)]
fn link(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

/// Windows lets only some accounts make links, so a refused one is a copy instead.
#[cfg(windows)]
fn link(source: &Path, target: &Path) -> std::io::Result<()> {
    let linked = if source.is_dir() {
        std::os::windows::fs::symlink_dir(source, target)
    } else {
        std::os::windows::fs::symlink_file(source, target)
    };
    linked.or_else(|_| copy(source, target))
}

#[cfg(windows)]
fn copy(source: &Path, target: &Path) -> std::io::Result<()> {
    if !source.is_dir() {
        return std::fs::copy(source, target).map(drop);
    }
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        copy(&entry.path(), &target.join(entry.file_name()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_home_has_the_persons_work_and_nothing_of_their_account() {
        let tmp = tempfile::tempdir().unwrap();
        let person = tmp.path().join("person/.claude");
        std::fs::create_dir_all(person.join("skills/mine")).unwrap();
        std::fs::write(person.join("skills/mine/SKILL.md"), "mine").unwrap();
        std::fs::write(person.join("CLAUDE.md"), "write short").unwrap();
        std::fs::write(person.join(".credentials.json"), "account-token").unwrap();
        std::fs::write(
            person.join("settings.json"),
            json!({"apiKeyHelper": "print-account-key", "model": "opus", "theme": "dark",
                "env": {"ANTHROPIC_AUTH_TOKEN": "account-token", "EDITOR": "vi"}})
            .to_string(),
        )
        .unwrap();
        let state = tmp.path().join("person/.claude.json");
        std::fs::write(
            &state,
            json!({"oauthAccount": {"emailAddress": "account-token"},
                "mcpServers": {"notes": {"command": "notes"}},
                "projects": {"/work": {"mcpServers": {}, "lastSessionId": "account-token"}}})
            .to_string(),
        )
        .unwrap();
        let open = || async {
            Homes::default()
                .write_provider_home(
                    tmp.path(),
                    Some(PersonConfig {
                        dir: person.clone(),
                        state: state.clone(),
                    }),
                    "minimax",
                    &["MiniMax-M3".into()],
                )
                .await
                .unwrap()
        };
        let home = open().await;
        let read = |name: &str| std::fs::read_to_string(home.join(name)).unwrap();
        assert_eq!(read("skills/mine/SKILL.md"), "mine");
        assert_eq!(read("CLAUDE.md"), "write short");
        let settings: Value = serde_json::from_str(&read("settings.json")).unwrap();
        assert_eq!(settings["theme"], "dark");
        assert_eq!(settings["env"], json!({"EDITOR": "vi"}));
        assert_eq!(settings["availableModels"], json!(["MiniMax-M3"]));
        assert!(!home.join(".credentials.json").exists());
        for name in ["settings.json", ".claude.json"] {
            let text = read(name);
            assert!(!text.contains("account-token"), "{text}");
        }
        assert!(read(".claude.json").contains("notes"));

        // Opened again after the person removed a skill folder: their files are untouched.
        std::fs::remove_dir_all(person.join("skills")).unwrap();
        let home = open().await;
        assert!(!home.join("skills").exists());
        assert!(person.join("CLAUDE.md").exists());
    }
}
