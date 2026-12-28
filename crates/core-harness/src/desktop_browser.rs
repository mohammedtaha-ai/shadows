//! One job: the address of the browser the person has open in the desktop, for the agent's
//! browser tools to drive the same pages.
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Mutex;
use std::time::Duration;

/// Lives as long as the desktop's pane: nothing of it is stored.
#[derive(Default)]
pub(crate) struct DesktopBrowser(Mutex<Option<u16>>);

impl DesktopBrowser {
    /// Takes `http://127.0.0.1:<port>` only: a browser on this machine.
    pub(crate) fn set(&self, endpoint: Option<&str>) -> bool {
        let port = match endpoint {
            None => None,
            Some(raw) => match raw
                .strip_prefix("http://127.0.0.1:")
                .and_then(|port| port.parse::<u16>().ok())
                .filter(|port| *port > 0)
            {
                Some(port) => Some(port),
                None => return false,
            },
        };
        *self.0.lock().unwrap_or_else(|held| held.into_inner()) = port;
        true
    }

    /// The Chrome DevTools address, when a browser still listens there: a desktop that was
    /// killed never said that its pane closed.
    pub(crate) async fn endpoint(&self) -> Option<String> {
        let port = (*self.0.lock().unwrap_or_else(|held| held.into_inner()))?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let opened = tokio::net::TcpStream::connect(address);
        tokio::time::timeout(Duration::from_millis(300), opened)
            .await
            .ok()?
            .ok()?;
        Some(format!("http://127.0.0.1:{port}"))
    }
}
