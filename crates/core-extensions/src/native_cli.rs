use super::{
    hash,
    native_catalog::{NativeCli, NativeStatus},
};
use shadows_process::{ProcessSpec, spawn};
use std::{path::PathBuf, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt};

#[derive(Default)]
pub struct NativeProfiles {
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
            claude: Some(claude),
            claude_home: std::env::var_os("CLAUDE_CONFIG_DIR")
                .map(PathBuf::from)
                .or_else(|| std::env::home_dir().map(|p| p.join(".claude"))),
            codex,
        }
    }

    pub fn with_claude_home(mut self, home: PathBuf) -> Self {
        self.claude_home = Some(home);
        self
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

    pub(super) async fn run(
        &self,
        cli: NativeCli,
        request: NativeRequest,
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
        let args = match request {
            NativeRequest::Marketplace => vec!["plugin", "list", "--available", "--json"],
            NativeRequest::Installed => vec!["plugin", "list", "--json"],
        };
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
        let result = tokio::time::timeout(Duration::from_secs(15), async {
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
