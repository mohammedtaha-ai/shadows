use std::{collections::HashMap, path::PathBuf, sync::Arc};
use tauri::{
    utils::config::{Csp, CspDirectiveSources},
    WebviewUrl, WebviewWindowBuilder,
};

pub(super) fn build(
    app: &tauri::App,
    configured_origin: Arc<dyn Fn() -> Option<String> + Send + Sync>,
    data_directory: Option<PathBuf>,
    browser_args: Option<&str>,
) -> Result<tauri::WebviewWindow, tauri::Error> {
    #[cfg(not(windows))]
    let framed = configured_origin.clone();
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("AYLUL")
        .inner_size(1200., 800.)
        .min_inner_size(640., 400.)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .on_navigation(move |url| {
            // WebKit asks for a page's frames here too: a mockup is the one page that has any.
            #[cfg(not(windows))]
            if url.scheme() == "about"
                || (url.path().starts_with("/mockup/")
                    && framed().is_some_and(|core| url.origin().ascii_serialization() == core))
            {
                return true;
            }
            (matches!(url.scheme(), "tauri")
                || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost")))
                && matches!(url.path(), "/" | "/index.html")
        })
        // This page is Shadows itself, and it listens only after the person pressed for it. A
        // question here would go unseen: a call can start while this window is hidden.
        .on_permission_request(|_, kind| match kind {
            tauri::webview::PermissionKind::Microphone => tauri::webview::PermissionResponse::Allow,
            _ => tauri::webview::PermissionResponse::Default,
        })
        .on_web_resource_request(move |request, response| {
            reject_html_fallback(request.uri().path(), "/index.html", response);
            if let Some(header) = response.headers_mut().get_mut("Content-Security-Policy") {
                if let Ok(value) = header.to_str() {
                    let mut policy: HashMap<String, CspDirectiveSources> =
                        Csp::Policy(value.to_owned()).into();
                    let mut also = |directive: &str, source: &str| {
                        policy.entry(directive.into()).or_default().push(source);
                    };
                    // Pictures chosen or taken here are shown before they are sent.
                    also("img-src", "blob:");
                    also("img-src", "data:");
                    // A reply read aloud plays from memory.
                    also("media-src", "blob:");
                    // A live call's sound goes straight to the provider.
                    also("connect-src", "wss://generativelanguage.googleapis.com");
                    if let Some(origin) = configured_origin() {
                        // A terminal's socket goes to the same daemon.
                        also("connect-src", &origin.replacen("http", "ws", 1));
                        also("connect-src", &origin);
                        also("img-src", &origin);
                        // The Designer's mockups, each in a sandboxed frame of its own.
                        also("frame-src", &origin);
                    }
                    // Menus, motion and the terminal write their own style elements.
                    also("style-src-elem", "'self'");
                    also("style-src-elem", "'unsafe-inline'");
                    policy
                        .entry("style-src-attr".into())
                        .or_default()
                        .push("'unsafe-inline'");
                    if let Ok(value) = Csp::from(policy).to_string().parse() {
                        *header = value;
                    }
                }
            }
        });
    if let Some(directory) = data_directory {
        builder = builder.data_directory(directory);
    }
    if let Some(args) = browser_args {
        builder = builder.additional_browser_args(args);
    }
    builder.build()
}

/// Tauri's SPA fallback must not return main HTML for missing script/assets.
pub fn reject_html_fallback(
    path: &str,
    entry: &str,
    response: &mut tauri::http::Response<std::borrow::Cow<'static, [u8]>>,
) {
    let html = response
        .headers()
        .get(tauri::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));
    if html && path != entry && !(entry == "/index.html" && path == "/") {
        *response.status_mut() = tauri::http::StatusCode::NOT_FOUND;
        response.headers_mut().insert(
            tauri::http::header::CONTENT_TYPE,
            tauri::http::HeaderValue::from_static("text/plain"),
        );
        *response.body_mut() = std::borrow::Cow::Borrowed(b"Asset not found");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_asset_is_not_html_but_entry_remains_html() {
        for (path, status) in [("/missing.js", 404), ("/index.html", 200), ("/", 200)] {
            let mut response = tauri::http::Response::builder()
                .header("content-type", "text/html")
                .body(std::borrow::Cow::Borrowed(&b"<html>main</html>"[..]))
                .unwrap();
            reject_html_fallback(path, "/index.html", &mut response);
            assert_eq!(response.status().as_u16(), status);
        }
    }
}
