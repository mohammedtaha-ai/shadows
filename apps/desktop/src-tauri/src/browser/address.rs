//! One job: which addresses a page in the browser pane may go to.
use url::{Host, Url};

/// The desktop's own pages and pipes, which Windows serves under these names.
const OWN: [&str; 3] = ["tauri.localhost", "ipc.localhost", "asset.localhost"];

/// Whether an address is this machine's.
pub fn here(url: &Url) -> bool {
    match url.host() {
        None => false,
        Some(Host::Domain(name)) => {
            let name = name.trim_end_matches('.');
            name == "localhost" || name.ends_with(".localhost")
        }
        Some(Host::Ipv4(ip)) => ip.is_loopback() || ip.is_unspecified(),
        Some(Host::Ipv6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|ip| ip.is_loopback() || ip.is_unspecified())
        }
    }
}

/// A page is on the web or on this machine, and is never Shadows itself: neither its window nor
/// `core`, the daemon that would take a request from its own origin as the person's.
pub fn allowed(url: &Url, core: Option<&str>) -> bool {
    match url.scheme() {
        // Frames a page writes itself.
        "about" | "blob" | "data" => return true,
        "http" | "https" => {}
        _ => return false,
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let name = host.trim_end_matches('.');
    if OWN.contains(&name) {
        return false;
    }
    let core_port = core
        .and_then(|origin| Url::parse(origin).ok())
        .and_then(|origin| origin.port_or_known_default());
    !(here(url) && core_port.is_some() && url.port_or_known_default() == core_port)
}

/// An address the person or a page asked for: the web or this machine only.
pub fn parse(raw: &str, core: Option<&str>) -> Result<Url, String> {
    if raw.len() > 8192 {
        return Err("browser_address_invalid".into());
    }
    let url = Url::parse(raw).map_err(|_| "browser_address_invalid")?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("browser_address_invalid".into());
    }
    if !allowed(&url, core) {
        return Err("browser_address_own".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_never_reaches_shadows_itself() {
        let core = Some("http://127.0.0.1:4318");
        for own in [
            "http://127.0.0.1:4318/api/projects",
            "http://localhost:4318/",
            "http://any.localhost:4318/",
            "http://[::1]:4318/",
            "http://[::ffff:127.0.0.1]:4318/",
            "http://0.0.0.0:4318/",
            "http://tauri.localhost/index.html",
            "http://ipc.localhost/open_external",
            "tauri://localhost/",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(&Url::parse(own).unwrap(), core), "{own}");
        }
        for page in [
            "https://example.com/",
            "http://localhost:3000/",
            "http://app.localhost:5173/",
            "about:blank",
        ] {
            assert!(allowed(&Url::parse(page).unwrap(), core), "{page}");
        }
    }
}
