//! One job: the daemon's entry point — bind, start the application, serve it.

pub mod args;
mod programs;

use std::sync::Arc;
use std::time::Duration;

use crate::config::Config;
use shadows_core::{AppCore, KeySource, StartConfig};
use shadows_http::{AppState, DeadlinePool};

/// Binds, prints exactly one address, and serves. It never opens a
/// browser. The user chooses which browser to use.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let desktop = config
        .desktop_launch
        .as_ref()
        .map(|launch| crate::desktop_runtime::DesktopRuntime::claim(launch, config.bind))
        .transpose()?;
    // Bound first: a grant's `claude mcp add` names the address
    // actually bound, which differs from `config.bind` when that asks for port
    // 0, and every Planner session opens with that `/mcp`. A daemon
    // that cannot bind stops here, before recovery touches anything.
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    let addr = listener.local_addr()?;
    let mcp_url = format!("http://{addr}/mcp");
    let prepared = match &config.aylul_config {
        Some(path) => crate::config::prepare(Some(crate::config::load(path)?))?,
        None => None,
    };
    let aylul = prepared;
    let start = StartConfig {
        secret_key: KeySource::Os,
        db_path: config.db_path.clone(),
        node_path: config.node_path.clone(),
        adapter_path: config.adapter_path.clone(),
        harness_path: config.harness_path.clone(),
        codex_path: config.codex_path.clone(),
        codex_home: config.codex_home.clone(),
        aylul: aylul.clone(),
    };
    let core = AppCore::start(&start, mcp_url).await?;

    let (stopping, shutdown) = tokio::sync::watch::channel(false);
    let state = AppState {
        core: core.clone(),
        allowed_origins: if desktop.is_some() {
            crate::desktop_runtime::DesktopRuntime::allowed_origins(config.allowed_origins.clone())
        } else {
            config.allowed_origins.clone()
        },
        shutdown,
    };

    println!("shadows serve listening on http://{addr}");
    if let Some(path) = &config.debug_log {
        println!("shadows serve debug log: {}", path.display());
    }

    // Shutdown reuses the cancellation path.
    // The listener keeps accepting until this future returns — axum stops
    // accepting only then — so a turn requested meanwhile is refused by the
    // closed registry, not by the socket.
    let pool = DeadlinePool::new();
    let mut routes = with_deadlines(state, pool.clone());
    let asked = Arc::new(tokio::sync::Notify::new());
    if let Some(desktop) = &desktop {
        desktop.publish(addr, &config.db_path)?;
        routes = routes
            .merge(desktop.stop_route(asked.clone()))
            .layer(axum::Extension(desktop.identity()))
            .layer(axum::Extension(desktop.token()));
    }
    let admission = pool.clone();
    axum::serve(listener, routes)
        .with_graceful_shutdown(async move {
            let signal = async {
                if let Err(error) = stop_signal().await {
                    // Stopping now would end a daemon nobody asked to end. Serve
                    // on; a killed daemon's turns are recovered at next startup.
                    tracing::error!(%error, "shutdown.signal_unavailable");
                    std::future::pending::<()>().await;
                }
            };
            tokio::select! {
                () = signal => {}
                () = asked.notified() => {}
            }
            tracing::info!("stop signal received; cancelling this runtime's operations");
            admission.close_admission();
            let second_signal = async {
                // An error here means no second signal can ever arrive, which
                // is the same as one that has not arrived yet.
                if stop_signal().await.is_err() {
                    std::future::pending::<()>().await;
                }
            };
            match core.shut_down(CONFIRMATION_BOUND, second_signal).await {
                Ok(kind) => tracing::info!(stop_kind = ?kind, "shutdown.recorded"),
                Err(error) => {
                    tracing::error!(%error, "shutdown.unrecorded: the stop could not be written")
                }
            }
            // Last: open live streams end here, so a graceful HTTP shutdown
            // is not left waiting on a response that never finishes.
            stopping.send_replace(true);
        })
        .await?;
    pool.drain(Duration::from_secs(10)).await;
    Ok(())
}

/// Ctrl-C, or the signal a service manager, a desktop or `kill` sends. Without the second one
/// the daemon would die at once and leave what it runs behind.
async fn stop_signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            pressed = tokio::signal::ctrl_c() => pressed,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}

/// The daemon's whole router: the HTTP routes with `/mcp` mounted. `/mcp` reaches the same
/// application as the HTTP routes, because
/// both are built from the `AppState`'s one `AppCore`. `serve` serves it, and
/// the tests drive it, so both run one wiring.
pub fn router(state: AppState) -> axum::Router {
    with_deadlines(state, DeadlinePool::new())
}
fn with_deadlines(state: AppState, pool: DeadlinePool) -> axum::Router {
    let mcp = shadows_mcp::service(Arc::clone(&state.core));
    shadows_http::router(state, mcp, pool)
}

/// How long shutdown waits for every owned operation to be confirmed terminal
/// before it records `Escalated` instead of `Graceful`. A terminated
/// tree is reaped, and its outcome written, in milliseconds; the bound exists
/// for the turn that never confirms, so a daemon told once to stop still ends.
const CONFIRMATION_BOUND: Duration = Duration::from_secs(10);
