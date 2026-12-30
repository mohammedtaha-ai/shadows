//! One job: from a place a page tells to the line of the source it was written on. All a page
//! tells is its own word, so only a server of this machine that the tab already shows is read,
//! and whatever fails leaves the file alone as the answer.
use super::address;
use serde::Deserialize;
use std::time::Duration;
use url::Url;

/// The most of a served file that is read for its map.
const MOST_READ: usize = 4 * 1024 * 1024;

/// One place, as `component.js` tells it: the words of the page's own tools, or a call's stack.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Place {
    Text(String),
    Stack(String),
}

/// A line and a column of a served file, both counted from 1.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    url: Url,
    line: u32,
    column: u32,
}

#[derive(Debug, PartialEq)]
enum Said {
    Text(String),
    Frame(Frame),
}

/// The first call of a stack that is the project's own and not a library's.
fn frame(stack: &str) -> Option<Frame> {
    const NOT_OURS: [&str; 5] = [
        "node_modules",
        "/.vite/",
        "jsx-runtime",
        "jsx-dev-runtime",
        "react-stack-top-frame",
    ];
    let (line, at) = stack
        .lines()
        .filter(|line| !NOT_OURS.iter().any(|not| line.contains(not)))
        .find_map(|line| {
            let starts = ["http://", "https://"].map(|scheme| line.find(scheme));
            Some((line, starts.into_iter().flatten().min()?))
        })?;
    let place = line[at..].trim_end();
    let place = place.strip_suffix(')').unwrap_or(place);
    let (place, column) = place.rsplit_once(':')?;
    let (url, line) = place.rsplit_once(':')?;
    let (line, column) = (line.parse().ok()?, column.parse().ok()?);
    if line == 0 || column == 0 {
        return None;
    }
    let url = Url::parse(url).ok()?;
    Some(Frame { url, line, column })
}

/// Only the server the tab already shows, only on this machine, and never Shadows itself.
fn may_read(url: &Url, page: &Url, core: Option<&str>) -> bool {
    url.origin() == page.origin() && address::here(url) && address::allowed(url, core)
}

async fn served(url: &Url) -> Option<String> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(1))
        .build()
        .ok()?;
    let mut answer = client.get(url.clone()).send().await.ok()?;
    if answer.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.ok()? {
        if body.len() + chunk.len() > MOST_READ {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).ok()
}

/// The file as the project names it: the address without the server and what follows the path.
fn file(url: &Url) -> &str {
    let path = url.path();
    path.strip_prefix('/').unwrap_or(path)
}

/// Where a line of a served file was written, by the map inside the file.
fn original(body: &str, url: &Url, line: u32, column: u32) -> Option<String> {
    const MAP: &str = "sourceMappingURL=";
    let map = body[body.rfind(MAP)? + MAP.len()..].lines().next()?.trim();
    // Reads a `data:` map only: a map in a file of its own is not looked for.
    let map = sourcemap::decode_data_url(map).ok()?;
    // The crate counts from 0.
    let token = map.lookup_token(line.checked_sub(1)?, column.checked_sub(1)?)?;
    let source = url.join(token.get_source()?).ok();
    let source = source.filter(|source| source.origin() == url.origin());
    let (line, column) = token.get_src();
    let (line, column) = (line.checked_add(1)?, column.checked_add(1)?);
    let file = file(source.as_ref().unwrap_or(url));
    Some(format!("{file}:{line}:{column}"))
}

async fn resolve(said: Option<Said>, page: &Url, core: Option<&str>) -> String {
    let Frame { url, line, column } = match said {
        None => return String::new(),
        Some(Said::Text(text)) => return text,
        Some(Said::Frame(frame)) => frame,
    };
    let alone = file(&url).to_owned();
    if !may_read(&url, page, core) {
        return alone;
    }
    let Some(body) = served(&url).await else {
        return alone;
    };
    // A page's map can be large, or made to break its reader: neither may stop the marks.
    tokio::task::spawn_blocking(move || original(&body, &url, line, column))
        .await
        .ok()
        .flatten()
        .unwrap_or(alone)
}

/// Where an element is written, and where the component that wrote it is used. Each is empty
/// when the page does not tell.
pub(super) async fn places(said: Vec<Place>, page: &Url, core: Option<&str>) -> (String, String) {
    let mut found = Vec::new();
    for place in said {
        let place = match place {
            Place::Text(text) => Some(Said::Text(text)),
            Place::Stack(stack) => frame(&stack).map(Said::Frame),
        };
        found.extend(place.filter(|place| !found.contains(place)));
    }
    let mut found = found.into_iter();
    let (written, used) = (found.next(), found.next());
    let (written, used) =
        futures_util::future::join(resolve(written, page, core), resolve(used, page, core)).await;
    let used = if used == written { String::new() } else { used };
    (written, used)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{http::StatusCode, routing::get, Router};

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    /// A served file whose line 5, column 25 was written on `line` and `column` of `source`.
    fn mapped(source: &str, line: u32, column: u32) -> String {
        let mut map = sourcemap::SourceMapBuilder::new(None);
        map.add(4, 24, line - 1, column - 1, Some(source), None, false);
        let map = map.into_sourcemap().to_data_url().unwrap();
        format!("const a = 1\n//# sourceMappingURL={map}\n")
    }

    #[test]
    fn the_first_call_of_the_projects_own_is_read_from_a_stack() {
        for (stack, address) in [
            (
                "Error: react-stack-top-frame\n    at Page (http://localhost:5173/src/a.tsx?t=17:5:25)",
                "http://localhost:5173/src/a.tsx?t=17",
            ),
            (
                "Page@http://localhost:5173/src/a.tsx:5:25",
                "http://localhost:5173/src/a.tsx",
            ),
            (
                "Error\n    at jsxDEV (http://localhost:5173/node_modules/react/index.js:1:2)\n    \
                 at b (http://localhost:5173/@fs/x/.vite/deps/c.js:3:4)\n    \
                 at Page (http://localhost:5173/src/a.tsx:5:25)\n    \
                 at App (http://localhost:5173/src/app.tsx:9:9)",
                "http://localhost:5173/src/a.tsx",
            ),
        ] {
            let expected = Frame {
                url: url(address),
                line: 5,
                column: 25,
            };
            assert_eq!(frame(stack), Some(expected), "{stack}");
        }
        assert_eq!(frame("Error\n    at Page (<anonymous>)"), None);
    }

    #[test]
    fn an_inline_map_gives_the_sources_line() {
        let served = url("http://localhost:5173/src/components/ui/page.tsx?t=17");
        assert_eq!(
            original(&mapped("page.tsx", 12, 5), &served, 5, 25).as_deref(),
            Some("src/components/ui/page.tsx:12:5")
        );
        assert_eq!(original("const a = 1\n", &served, 5, 25), None);
    }

    #[test]
    fn only_the_tabs_own_server_on_this_machine_is_read() {
        let core = Some("http://127.0.0.1:4318");
        let page = url("http://localhost:5173/login");
        assert!(may_read(
            &url("http://localhost:5173/src/a.tsx"),
            &page,
            core
        ));
        assert!(!may_read(
            &url("http://localhost:5174/src/a.tsx"),
            &page,
            core
        ));
        let own = url("http://127.0.0.1:4318/api/projects");
        assert!(!may_read(&own, &own, core));
        let web = url("https://example.com/a.js");
        assert!(!may_read(&web, &web, core));
    }

    #[tokio::test]
    async fn two_calls_give_two_lines_or_the_two_files_alone() {
        let app = Router::new()
            .route("/src/page.tsx", get(|| async { mapped("page.tsx", 12, 5) }))
            .route(
                "/src/SignIn.tsx",
                get(|| async { mapped("SignIn.tsx", 23, 5) }),
            )
            .fallback(|| async { StatusCode::NOT_FOUND });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let page = url(&format!("{origin}/login"));
        let stack = |file: &str| Place::Stack(format!("Error\n    at A ({origin}/{file}:5:25)"));

        let said = vec![
            stack("src/page.tsx"),
            stack("src/page.tsx"),
            stack("src/SignIn.tsx"),
        ];
        let found = places(said, &page, None).await;
        assert_eq!(found.0, "src/page.tsx:12:5");
        assert_eq!(found.1, "src/SignIn.tsx:23:5");

        let gone = vec![stack("gone/page.tsx"), stack("gone/SignIn.tsx")];
        let found = places(gone, &page, None).await;
        assert_eq!(found.0, "gone/page.tsx");
        assert_eq!(found.1, "gone/SignIn.tsx");
        server.abort();
    }
}
