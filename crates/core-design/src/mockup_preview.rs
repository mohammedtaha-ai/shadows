//! What a mockup's pages need to run in the preview: the checks at save, and the script each
//! served page starts with.

use std::cell::RefCell;

use cssparser::{ParseError, Parser, ParserInput, Token};
use lol_html::{RewriteStrSettings, element, rewrite_str, text};

use crate::{DesignError, mockup_bundle::Bundle};

/// Runs before the page's own scripts. A sandboxed page has no storage, so a design that
/// remembers a theme would stop at its first line: it gets one that lasts as long as the
/// page. A click on `data-screen`, and each opened page, is told to the app showing it.
const PRELUDE: &str = include_str!("../assets/mockup-page.js");

/// Where one reference of a page points.
enum Reference {
    Inside(String),
    Remote,
    Absolute,
    Ignored,
}

impl Bundle {
    /// The page as the preview serves it.
    pub(super) fn page(html: &str) -> String {
        let script = format!("<script>{PRELUDE}</script>");
        let lower = html.to_ascii_lowercase();
        let after = |tag: &str| {
            let start = lower.find(tag)?;
            let boundary = lower.as_bytes().get(start + tag.len())?;
            (!boundary.is_ascii_alphanumeric())
                .then(|| lower[start..].find('>').map(|end| start + end + 1))
                .flatten()
        };
        // Before the doctype, the script would put the page in quirks mode.
        match after("<head").or_else(|| after("<!doctype")) {
            Some(at) => format!("{}{script}{}", &html[..at], &html[at..]),
            None => format!("<!doctype html>{script}{html}"),
        }
    }

    pub(super) fn check_page(
        &self,
        page: &str,
        warnings: &mut Vec<String>,
    ) -> Result<(), DesignError> {
        let html = self.text(page)?;
        let refused = RefCell::new(None);
        let warnings = RefCell::new(warnings);
        let style = RefCell::new(String::new());
        rewrite_str(
            html,
            RewriteStrSettings {
                element_content_handlers: vec![
                    element!("base", |el| {
                        el.remove();
                        *refused.borrow_mut() = Some(format!(
                            "{page}: <base> would move every link of the mockup"
                        ));
                        Ok(())
                    }),
                    text!("style", |chunk| {
                        let mut style = style.borrow_mut();
                        style.push_str(chunk.as_str());
                        if chunk.last_in_text_node() {
                            self.check_css(page, &style, &mut warnings.borrow_mut());
                            style.clear();
                        }
                        Ok(())
                    }),
                    element!("*", |el| {
                        let tag = el.tag_name();
                        let rel = el.get_attribute("rel").unwrap_or_default();
                        for attribute in ["src", "href", "poster"] {
                            let Some(value) = el.get_attribute(attribute) else {
                                continue;
                            };
                            let runs = tag == "script" || (tag == "link" && rel == "stylesheet");
                            let problem = match reference(page, &value) {
                                Reference::Inside(path) if runs && uncompiled(&path) => format!(
                                    "{page} loads {value}: a browser runs JavaScript and CSS \
                                     only. Build it, and save the folder the build wrote"
                                ),
                                Reference::Inside(path) if self.files.contains_key(&path) => {
                                    continue;
                                }
                                Reference::Inside(path) => {
                                    format!("{page} asks for {path}, absent from the mockup")
                                }
                                Reference::Remote => format!(
                                    "{page} asks for {value}: previews have no network. Put the \
                                     file in the mockup"
                                ),
                                Reference::Absolute => format!(
                                    "{page} asks for {value}: use a relative path (in Vite, \
                                     base: './')"
                                ),
                                Reference::Ignored => continue,
                            };
                            if runs {
                                refused.borrow_mut().get_or_insert(problem);
                            } else {
                                warnings.borrow_mut().push(problem);
                            }
                        }
                        Ok(())
                    }),
                ],
                ..RewriteStrSettings::default()
            },
        )
        .map_err(|error| DesignError::InvalidCommand(format!("{page}: {error}")))?;
        match refused.into_inner() {
            Some(problem) => Err(DesignError::InvalidCommand(problem)),
            None => Ok(()),
        }
    }

    /// Names the images, fonts and imports of a stylesheet that the preview cannot load.
    pub(super) fn check_css(&self, source: &str, css: &str, warnings: &mut Vec<String>) {
        let mut input = ParserInput::new(css);
        let mut urls = Vec::new();
        let _ = css_urls(&mut Parser::new(&mut input), 0, &mut urls);
        for url in urls {
            match reference(source, &url) {
                Reference::Inside(path) if !self.files.contains_key(&path) => {
                    warnings.push(format!("{source} asks for {path}, absent from the mockup"));
                }
                Reference::Remote => warnings.push(format!(
                    "{source} asks for {url}: previews have no network. Put the file in the \
                     mockup"
                )),
                Reference::Absolute => warnings.push(format!(
                    "{source} asks for {url}: use a relative path (in Vite, base: './')"
                )),
                _ => {}
            }
        }
    }
}

fn uncompiled(path: &str) -> bool {
    [
        ".tsx", ".ts", ".jsx", ".vue", ".svelte", ".scss", ".sass", ".less",
    ]
    .iter()
    .any(|extension| path.ends_with(extension))
}

fn reference(source: &str, value: &str) -> Reference {
    let value = value.trim();
    let path = value.split(['?', '#']).next().unwrap_or("");
    let scheme = value.split(['/', '?', '#']).next().unwrap_or("");
    if path.is_empty() {
        return Reference::Ignored;
    }
    if value.starts_with("//") || scheme == "http:" || scheme == "https:" {
        return Reference::Remote;
    }
    if scheme.contains(':') {
        return Reference::Ignored;
    }
    if path.starts_with('/') {
        return Reference::Absolute;
    }
    let mut parts = source.split('/').collect::<Vec<_>>();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." | "" => (),
            // Left as written when it climbs out of the mockup, which holds no such file.
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    Reference::Inside(percent_decoded(&joined))
}

fn percent_decoded(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%')
            .then(|| path.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| path.to_owned())
}

fn css_urls<'i>(
    parser: &mut Parser<'i, '_>,
    depth: usize,
    urls: &mut Vec<String>,
) -> Result<(), ParseError<'i, ()>> {
    if depth > 64 {
        return Ok(());
    }
    let mut import = false;
    while let Ok(token) = parser.next().cloned() {
        match &token {
            Token::UnquotedUrl(url) => urls.push(url.to_string()),
            Token::QuotedString(url) if import => urls.push(url.to_string()),
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                parser.parse_nested_block(|block| {
                    urls.push(block.expect_string()?.to_string());
                    Ok::<_, ParseError<'i, ()>>(())
                })?;
            }
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                parser.parse_nested_block(|nested| css_urls(nested, depth + 1, urls))?;
            }
            _ => {}
        }
        import = matches!(&token, Token::AtKeyword(name) if name.eq_ignore_ascii_case("import"));
    }
    Ok(())
}
