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
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("AYLUL")
        .inner_size(1200., 800.)
        .min_inner_size(640., 400.)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .on_navigation(|url| {
            (matches!(url.scheme(), "tauri")
                || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost")))
                && matches!(url.path(), "/" | "/index.html")
        })
        .on_web_resource_request(move |request, response| {
            reject_html_fallback(request.uri().path(), "/index.html", response);
            if let Some(header) = response.headers_mut().get_mut("Content-Security-Policy") {
                if let Ok(value) = header.to_str() {
                    let mut policy: HashMap<String, CspDirectiveSources> =
                        Csp::Policy(value.to_owned()).into();
                    if let Some(origin) = configured_origin() {
                        // A terminal's socket goes to the same daemon.
                        let socket = origin.replacen("http", "ws", 1);
                        let connect = policy.entry("connect-src".into()).or_default();
                        connect.push(origin);
                        connect.push(socket);
                    }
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
