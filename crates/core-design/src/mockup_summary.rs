//! What a mockup is, in a few lines: written by the designer, completed from the files, and
//! read by the Planner and the executors in place of the files.

use std::cell::RefCell;

use cssparser::{Parser, ParserInput, Token};
use lol_html::{HtmlRewriter, Settings, doc_text, html_content::TextType};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::mockup_bundle::Bundle;

const MAX_TOKENS: usize = 80;
const MAX_PAGE_TEXT: usize = 1500;

/// The designer's part of the summary.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema, ToSchema,
)]
#[serde(default)]
pub struct MockupNotes {
    /// What the person does on this Screen, and the idea behind the design.
    pub purpose: String,
    /// The components it is built from, with the library when there is one, such as
    /// "DataTable (shadcn/ui)".
    pub components: Vec<String>,
    /// The states drawn and how to see each, such as "empty: empty.html".
    pub states: Vec<String>,
    pub actions: Vec<MockupAction>,
    /// The data shown, such as "reports: title, status, sent date".
    pub data: Vec<String>,
    /// Anything a builder must keep: typography, motion, responsive rules, accessibility.
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema, ToSchema)]
pub struct MockupAction {
    pub label: String,
    /// The Screen id or page it opens, or what it does.
    #[serde(default)]
    pub leads_to: String,
}

/// A CSS custom property of the design.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
pub struct MockupToken {
    pub name: String,
    pub value: String,
    /// The value belongs to the dark theme.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dark: bool,
}

/// The words a page shows before its scripts run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
pub struct MockupPageText {
    pub page: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(default)]
pub struct MockupSummary {
    #[serde(flatten)]
    pub notes: MockupNotes,
    pub tokens: Vec<MockupToken>,
    pub pages: Vec<MockupPageText>,
    /// The Screens its `data-screen` marks open.
    pub opens: Vec<String>,
}

impl MockupSummary {
    pub(super) fn of(notes: MockupNotes, bundle: &Bundle) -> Self {
        let mut summary = Self {
            notes,
            ..Self::default()
        };
        for path in bundle.files.keys() {
            let Ok(text) = bundle.text(path) else {
                continue;
            };
            let media = Bundle::media(path);
            if path.starts_with("source/") {
                continue;
            }
            match media {
                "text/css" => css_tokens(text, &mut summary.tokens),
                "text/html" => {
                    let (page, style) = page_text(path, text);
                    css_tokens(&style, &mut summary.tokens);
                    summary.pages.push(page);
                }
                "text/javascript" => {}
                _ => continue,
            }
            for screen in marked_screens(text) {
                if !summary.opens.contains(&screen) {
                    summary.opens.push(screen);
                }
            }
        }
        summary.tokens.truncate(MAX_TOKENS);
        summary.pages.truncate(12);
        summary
    }
}

fn page_text(path: &str, html: &str) -> (MockupPageText, String) {
    let (text, title, style) = (
        RefCell::new(String::new()),
        RefCell::new(String::new()),
        RefCell::new(String::new()),
    );
    let mut rewriter = HtmlRewriter::new(
        Settings {
            document_content_handlers: vec![doc_text!(|chunk| {
                match chunk.text_type() {
                    TextType::Data => {
                        text.borrow_mut().push_str(chunk.as_str());
                        text.borrow_mut().push(' ');
                    }
                    TextType::RCData => title.borrow_mut().push_str(chunk.as_str()),
                    TextType::RawText => style.borrow_mut().push_str(chunk.as_str()),
                    _ => {}
                }
                Ok(())
            })],
            ..Settings::default()
        },
        |_: &[u8]| {},
    );
    // Text read before a parsing failure still describes the page.
    if rewriter.write(html.as_bytes()).is_ok() {
        let _ = rewriter.end();
    } else {
        drop(rewriter);
    }
    let words = |text: String, limit: usize| {
        let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
        joined.chars().take(limit).collect::<String>()
    };
    (
        MockupPageText {
            page: path.to_owned(),
            title: words(title.into_inner(), 160),
            text: words(text.into_inner(), MAX_PAGE_TEXT),
        },
        style.into_inner(),
    )
}

/// The screen ids a page's markup or its bundled script opens.
fn marked_screens(text: &str) -> Vec<String> {
    ["data-screen", "openScreen"]
        .into_iter()
        .flat_map(|mark| text.match_indices(mark))
        .filter_map(|(at, mark)| {
            let rest = text[at + mark.len()..]
                .trim_start_matches(|c: char| c.is_whitespace() || "\"'`=:{(\\".contains(c));
            let id: String = rest
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            let digits = id.strip_prefix('E')?;
            (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(id)
        })
        .collect()
}

/// The custom properties declared for the whole page, in the order the styles give them.
fn css_tokens(css: &str, tokens: &mut Vec<MockupToken>) {
    let mut input = ParserInput::new(css);
    rules(&mut Parser::new(&mut input), 0, false, tokens);
}

fn rules(parser: &mut Parser<'_, '_>, depth: usize, dark: bool, tokens: &mut Vec<MockupToken>) {
    let mut start = parser.position();
    while let Ok(token) = parser.next().cloned() {
        match token {
            Token::CurlyBracketBlock => {
                let prelude = parser.slice_from(start).to_ascii_lowercase();
                let prelude = prelude.trim_end_matches('{').trim();
                let dark = dark || prelude.contains("dark");
                // `@property` and `@font-face` hold no value of the page.
                let group = ["@layer", "@media", "@supports", "@theme"]
                    .iter()
                    .any(|rule| prelude.starts_with(rule));
                let _ = parser.parse_nested_block(|block| {
                    if group && depth < 8 {
                        rules(block, depth + 1, dark, tokens);
                    } else if whole_page(prelude) {
                        declarations(block, dark, tokens);
                    }
                    Ok::<_, cssparser::ParseError<'_, ()>>(())
                });
                start = parser.position();
            }
            Token::Semicolon => start = parser.position(),
            _ => {}
        }
    }
}

fn whole_page(selector: &str) -> bool {
    selector.split(',').any(|one| {
        let one = one.trim();
        [":root", ":host", "html", "body", ".dark", ".light"].contains(&one)
            || one.starts_with(":root[")
            || one.starts_with(":root.")
            || one.starts_with("[data-theme")
    })
}

fn declarations(parser: &mut Parser<'_, '_>, dark: bool, tokens: &mut Vec<MockupToken>) {
    while let Ok(token) = parser.next().cloned() {
        let Token::Ident(name) = token else { continue };
        if !name.starts_with("--") || parser.expect_colon().is_err() {
            continue;
        }
        let start = parser.position();
        let value = parser
            .parse_until_after(cssparser::Delimiter::Semicolon, |value| {
                while value.next().is_ok() {}
                Ok::<_, cssparser::ParseError<'_, ()>>(value.slice_from(start).trim().to_owned())
            })
            .unwrap_or_default();
        // Tailwind's own switches say nothing about the design.
        if name.starts_with("--tw-") || value.is_empty() || value.len() > 160 {
            continue;
        }
        let token = MockupToken {
            name: name.to_string(),
            value,
            dark,
        };
        // A later declaration wins, as it does on the page.
        match tokens
            .iter_mut()
            .find(|t| t.name == token.name && t.dark == dark)
        {
            Some(earlier) => *earlier = token,
            None => tokens.push(token),
        }
    }
}
