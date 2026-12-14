use super::{
    hash,
    native_catalog::{NativeCli, NativeStatus},
};
use shadows_process::{ProcessSpec, spawn};
use std::{path::PathBuf, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt};

#[derive(Default)]
pub struct NativeProfiles {
    #[cfg(feature = "test-support")]
    isolated: bool,
    #[cfg(feature = "test-support")]
    codex_read_seconds: Option<u64>,
    claude: Option<PathBuf>,
    claude_home: Option<PathBuf>,
    codex: Option<(PathBuf, PathBuf)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum NativeRequest {
    Marketplace,
    Installed,
}

impl NativeProfiles {
    pub fn new(claude: PathBuf, codex: Option<(PathBuf, PathBuf)>) -> Self {
        Self {
            #[cfg(feature = "test-support")]
            isolated: false,
            #[cfg(feature = "test-support")]
            codex_read_seconds: None,
            claude: Some(claude),
            claude_home: std::env::var_os("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .or_else(|| std::env::home_dir().map(|p| p.join(".claude"))),
            codex,
        }
    }

    #[cfg(feature = "test-support")]
    pub fn isolated_fixture(mut self) -> Self {
        self.isolated = true;
        self
    }
    /// A shorter Codex read bound, so a test proves a stalled read times out
    /// without waiting the production two minutes.
    #[cfg(feature = "test-support")]
    pub fn with_codex_read_seconds(mut self, seconds: u64) -> Self {
        self.codex_read_seconds = Some(seconds);
        self
    }
    fn codex_read_seconds(&self) -> u64 {
        // Codex pages OpenAI's remote catalog before it answers a list.
        const CODEX_READ_SECONDS: u64 = 120;
        #[cfg(feature = "test-support")]
        {
            self.codex_read_seconds.unwrap_or(CODEX_READ_SECONDS)
        }
        #[cfg(not(feature = "test-support"))]
        {
            CODEX_READ_SECONDS
        }
    }
    pub(super) fn isolated(&self) -> bool {
        #[cfg(feature = "test-support")]
        {
            self.isolated
        }
        #[cfg(not(feature = "test-support"))]
        {
            false
        }
    }
    pub fn with_claude_home(mut self, home: PathBuf) -> Self {
        self.claude_home = Some(home);
        self
    }

    /// The scoped provider an isolated test fixture stands for. No real launch has
    /// proved isolated delivery yet, so a build without `test-support` grants nothing.
    pub(super) fn synthetic(&self, item: &super::NativeItem, role: super::NativeRole) -> bool {
        #[cfg(feature = "test-support")]
        {
            self.isolated
                && role == super::NativeRole::UiUx
                && item.kind == super::NativeKind::Skill
        }
        #[cfg(not(feature = "test-support"))]
        {
            let _ = (item, role);
            false
        }
    }

    pub(super) fn resolve(&self, cli: NativeCli) -> Option<(&PathBuf, &PathBuf)> {
        match cli {
            NativeCli::ClaudeCode => self.claude.as_ref().zip(self.claude_home.as_ref()),
            NativeCli::Codex => self.codex.as_ref().map(|(p, h)| (p, h)),
        }
        .filter(|(_, home)| home.is_absolute() && home.to_str().is_some())
    }

    pub(super) fn id(&self, cli: NativeCli) -> String {
        hash(&(cli, self.resolve(cli).map(|(_, h)| h)))
    }

    pub(super) fn codex_change_allowed(&self) -> bool {
        self.resolve(NativeCli::Codex).is_some()
    }

    pub(super) async fn verify_codex_change(
        &self,
        action: super::NativeAction,
    ) -> Result<(), NativeStatus> {
        let bytes = self
            .invoke(
                NativeCli::Codex,
                vec!["plugin", codex_verb(action), "--help"],
                15,
            )
            .await?;
        let help = std::str::from_utf8(&bytes).map_err(|_| NativeStatus::InvalidOutput)?;
        if !help.contains("PLUGIN[@MARKETPLACE]") || !help.contains("--json") {
            return Err(NativeStatus::Unsupported);
        }
        Ok(())
    }

    pub(super) async fn run(
        &self,
        cli: NativeCli,
        request: NativeRequest,
    ) -> Result<Vec<u8>, NativeStatus> {
        let args = match request {
            NativeRequest::Marketplace => vec!["plugin", "list", "--available", "--json"],
            NativeRequest::Installed => vec!["plugin", "list", "--json"],
        };
        let seconds = match cli {
            NativeCli::ClaudeCode => 15,
            NativeCli::Codex => self.codex_read_seconds(),
        };
        self.invoke(cli, args, seconds).await
    }

    pub(super) async fn change(
        &self,
        cli: NativeCli,
        action: super::NativeAction,
        selector: &str,
    ) -> Result<Vec<u8>, NativeStatus> {
        use super::NativeAction::{Install, Remove};
        let args = match (cli, action) {
            (NativeCli::ClaudeCode, Install) => {
                vec!["plugin", "install", selector, "--scope", "user", "--json"]
            }
            (NativeCli::ClaudeCode, Remove) => vec![
                "plugin",
                "uninstall",
                selector,
                "--scope",
                "user",
                "--keep-data",
                "--json",
            ],
            (NativeCli::Codex, action) => vec!["plugin", codex_verb(action), selector, "--json"],
        };
        self.invoke(cli, args, 90).await
    }

    async fn invoke(
        &self,
        cli: NativeCli,
        args: Vec<&str>,
        seconds: u64,
    ) -> Result<Vec<u8>, NativeStatus> {
        use NativeStatus::{SetupRequired, Timeout, Unavailable, Unsupported};
        let (exe, home) = self.resolve(cli).ok_or(Unavailable)?;
        let tmp = tempfile::tempdir().map_err(|_| Unavailable)?;
        let mut env: Vec<_> = [
            "SystemRoot",
            "SystemDrive",
            "ComSpec",
            "PATHEXT",
            "PATH",
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
            "APPDATA",
            "TEMP",
            "TMP",
            "TMPDIR",
            "LANG",
            "HOMEDRIVE",
            "HOMEPATH",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "CLAUDE_CODE_GIT_BASH_PATH",
        ]
        .into_iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
        .collect();
        let key = match cli {
            NativeCli::ClaudeCode => "CLAUDE_CONFIG_DIR",
            NativeCli::Codex => "CODEX_HOME",
        };
        env.push((key.into(), home.to_string_lossy().into_owned()));
        let mut child = spawn(ProcessSpec {
            executable: exe.clone(),
            args: args.into_iter().map(str::to_owned).collect(),
            env,
            cwd: tmp.path().into(),
            capture_stdout: true,
            pipe_stdin: true,
        })
        .map_err(|_| Unavailable)?;
        let (input, out, err) = child.take_stdio().ok_or(Unavailable)?;
        drop(input);
        let result = tokio::time::timeout(Duration::from_secs(seconds), async {
            let (bytes, errors, status) = tokio::try_join!(
                bounded(out, 16 * 1024 * 1024),
                bounded(err, 64 * 1024),
                async { child.wait().await.map_err(|_| Unavailable) }
            )?;
            if !status.success() {
                let msg = String::from_utf8_lossy(&errors).to_ascii_lowercase();
                return Err(
                    if ["login", "not authenticated", "sign in"]
                        .iter()
                        .any(|s| msg.contains(s))
                    {
                        SetupRequired
                    } else if msg.contains("unknown option") || msg.contains("unknown command") {
                        Unsupported
                    } else {
                        Unavailable
                    },
                );
            }
            Ok(bytes)
        })
        .await
        .unwrap_or(Err(Timeout));
        if result.is_err() && child.id().is_some() {
            let _ = child.terminate_tree();
            let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
        }
        result
    }
}

fn codex_verb(action: super::NativeAction) -> &'static str {
    match action {
        super::NativeAction::Install => "add",
        super::NativeAction::Remove => "remove",
    }
}

async fn bounded(stream: impl AsyncRead + Unpin, max: u64) -> Result<Vec<u8>, NativeStatus> {
    let mut buf = Vec::new();
    stream
        .take(max + 1)
        .read_to_end(&mut buf)
        .await
        .map_err(|_| NativeStatus::InvalidOutput)?;
    if buf.len() as u64 > max {
        return Err(NativeStatus::InvalidOutput);
    }
    Ok(buf)
}
