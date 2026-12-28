//! Identity and private receipt for an explicitly configured desktop launch.
use axum::{
    Router,
    http::{HeaderMap, StatusCode, header},
    routing::post,
};
use serde::{Deserialize, Serialize};
use shadows_http::{DesktopToken, RuntimeIdentity};
use shadows_process::ProcessIdentity;
use std::{
    fs::File,
    io::Read,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The desktop's own page, as its web view names it.
pub const NATIVE_ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

#[derive(Clone, Debug)]
pub struct DesktopLaunch {
    pub record_path: PathBuf,
    pub configuration_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeReceipt {
    #[serde(flatten)]
    pub identity: RuntimeIdentity,
    pub origin: String,
    pub database: PathBuf,
    pub process: ProcessIdentity,
    /// Proves to this daemon that a request is its desktop's.
    #[serde(default)]
    pub desktop_token: String,
}

pub struct DesktopRuntime {
    _owner: File,
    path: PathBuf,
    identity: RuntimeIdentity,
    token: String,
}

impl DesktopRuntime {
    pub fn claim(launch: &DesktopLaunch, bind: SocketAddr) -> anyhow::Result<Self> {
        anyhow::ensure!(bind.ip().is_loopback(), "desktop runtime requires loopback");
        uuid::Uuid::parse_str(&launch.configuration_id)?;
        let owner = crate::runtime_record::claim(&launch.record_path)?;
        Ok(Self {
            _owner: owner,
            path: launch.record_path.clone(),
            identity: RuntimeIdentity {
                runtime_id: uuid::Uuid::new_v4().to_string(),
                configuration_id: launch.configuration_id.clone(),
            },
            token: format!(
                "{}{}",
                uuid::Uuid::new_v4().simple(),
                uuid::Uuid::new_v4().simple()
            ),
        })
    }
    pub fn identity(&self) -> RuntimeIdentity {
        self.identity.clone()
    }

    pub fn token(&self) -> DesktopToken {
        DesktopToken(self.token.clone())
    }

    /// `POST /api/desktop/stop`: the desktop asks this daemon to end as Ctrl-C does, which no
    /// signal can do on Windows for a program without a console. Only the desktop's native side
    /// calls it, so it stays out of the API's document and answers no other origin.
    pub fn stop_route(&self, asked: Arc<tokio::sync::Notify>) -> Router {
        let expected = format!("Bearer {}", self.token);
        Router::new().route(
            "/api/desktop/stop",
            post(async move |headers: HeaderMap| {
                let given = headers.get(header::AUTHORIZATION);
                if given.is_none_or(|given| given.as_bytes() != expected.as_bytes()) {
                    return StatusCode::FORBIDDEN;
                }
                asked.notify_one();
                StatusCode::ACCEPTED
            }),
        )
    }

    /// The desktop's page, and what the person named. Vite's default origins are left out: the
    /// desktop's browser opens the person's own projects there, and a page must not reach Core.
    pub fn allowed_origins(mut origins: Vec<String>) -> Vec<String> {
        if origins == crate::config::DEFAULT_ALLOWED_ORIGINS {
            origins.clear();
        }
        if !origins.iter().any(|origin| origin == NATIVE_ORIGIN) {
            origins.push(NATIVE_ORIGIN.into());
        }
        origins
    }

    /// Called only after the listener, Core and assistant project are ready.
    pub fn publish(&self, address: SocketAddr, database: &Path) -> anyhow::Result<()> {
        let process = shadows_process::inspect_process(std::process::id())?
            .ok_or_else(|| anyhow::anyhow!("runtime process identity unavailable"))?;
        crate::runtime_record::write(
            &self.path,
            &RuntimeReceipt {
                identity: self.identity(),
                origin: format!("http://{address}"),
                database: std::fs::canonicalize(database)?,
                process,
                desktop_token: self.token.clone(),
            },
        )
    }
}
impl Drop for DesktopRuntime {
    fn drop(&mut self) {
        let Ok(file) = File::open(&self.path) else {
            return;
        };
        let mut bytes = Vec::new();
        if file.take(16_385).read_to_end(&mut bytes).is_err() || bytes.len() > 16_384 {
            return;
        }
        if let Ok(receipt) = serde_json::from_slice::<RuntimeReceipt>(&bytes)
            && receipt.identity.runtime_id == self.identity.runtime_id
        {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
