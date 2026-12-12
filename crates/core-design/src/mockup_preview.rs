//! Prepare a self-contained preview from verified, manifest-listed files.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use cssparser::{ParseError, Parser, ParserInput, Token};
use lol_html::{RewriteStrSettings, element, html_content::ContentType, rewrite_str, text};

use crate::{DesignError, mockup_bundle::Bundle};

impl Bundle {
    pub(super) fn preview(
        &self,
        page: &str,
        expected_regions: Option<&BTreeSet<String>>,
    ) -> Result<String, DesignError> {
        if Self::media(page)? != "text/html" {
            return Err(invalid(page, "preview requires an HTML page"));
        }
        let html = self.text(page)?;
        let mut found = BTreeSet::new();
        let inlined = Cell::new(0);
        let style = RefCell::new(String::new());
        let output = rewrite_str(
            html,
            RewriteStrSettings {
                element_content_handlers: vec![
                    element!(
                        "iframe,frame,frameset,object,embed,base,video,audio,source,noscript",
                        |el| {
                            Err(reject(format!("unsupported element <{}>", el.tag_name())).into())
                        }
                    ),
                    element!("meta[http-equiv]", |_| Err(reject(
                        "HTTP metadata is unsupported"
                    )
                    .into())),
                    text!("style", |chunk| {
                        let mut style = style.borrow_mut();
                        style.push_str(chunk.as_str());
                        if chunk.last_in_text_node() {
                            let css = self.preview_css(page, &style, &inlined)?;
                            chunk.replace(&css, ContentType::Html);
                            style.clear();
                        } else {
                            chunk.remove();
                        }
                        Ok(())
                    }),
                    element!("*", |el| {
                        for attr in [
                            "action",
                            "formaction",
                            "target",
                            "formtarget",
                            "ping",
                            "srcdoc",
                            "srcset",
                        ] {
                            el.remove_attribute(attr);
                        }
                        if let Some(id) = el.get_attribute("data-mockup-region")
                            && !found.insert(id)
                        {
                            return Err(reject("duplicate region marker").into());
                        }
                        let tag = el.tag_name();
                        if let Some(css) = el.get_attribute("style") {
                            el.set_attribute("style", &self.preview_css(page, &css, &inlined)?)?;
                        }
                        if tag == "link" {
                            if el.get_attribute("rel").as_deref() != Some("stylesheet") {
                                return Err(
                                    reject("only local stylesheet links are supported").into()
                                );
                            }
                            let relative = el
                                .get_attribute("href")
                                .ok_or_else(|| reject("missing stylesheet href"))?;
                            let key = asset_path(page, &relative)?;
                            if Self::media(&key)? != "text/css" {
                                return Err(reject("stylesheet must name CSS").into());
                            }
                            let css = self.text(&key)?;
                            add_inline_bytes(&inlined, css.len(), page)?;
                            let css = self.preview_css(&key, css, &inlined)?;
                            if css.contains('<') {
                                return Err(reject("invalid CSS markup").into());
                            }
                            el.replace(&format!("<style>{css}</style>"), ContentType::Html);
                        } else {
                            for attr in ["href", "xlink:href"] {
                                if let Some(value) = el.get_attribute(attr) {
                                    if tag == "image" && !value.starts_with('#') {
                                        el.set_attribute(
                                            attr,
                                            &self.preview_asset(page, &value, false, &inlined)?,
                                        )?;
                                    } else if !value.starts_with('#') {
                                        el.remove_attribute(attr);
                                    }
                                }
                            }
                            if let Some(relative) = el.get_attribute("src") {
                                if !matches!(tag.as_str(), "img" | "script") {
                                    return Err(
                                        reject(format!("unsupported src on <{tag}>")).into()
                                    );
                                }
                                el.set_attribute(
                                    "src",
                                    &self.preview_asset(
                                        page,
                                        &relative,
                                        tag == "script",
                                        &inlined,
                                    )?,
                                )?;
                            }
                        }
                        Ok(())
                    }),
                ],
                ..RewriteStrSettings::default()
            },
        )
        .map_err(|error| invalid(page, &error.to_string()))?;
        if expected_regions.is_some_and(|expected| expected != &found) {
            return Err(invalid(
                page,
                "region markers must match the region manifest",
            ));
        }
        Ok(output)
    }

    fn text(&self, path: &str) -> Result<&str, DesignError> {
        let bytes = self
            .files
            .get(path)
            .ok_or_else(|| invalid(path, "file absent from the mockup"))?;
        std::str::from_utf8(bytes).map_err(|_| invalid(path, "invalid UTF-8"))
    }

    fn preview_asset(
        &self,
        source: &str,
        relative: &str,
        script: bool,
        inlined: &Cell<usize>,
    ) -> Result<String, DesignError> {
        let key = asset_path(source, relative)?;
        let media = Self::media(&key)?;
        if script && media != "text/javascript" {
            return Err(invalid(&key, "supply a browser-ready .js or .mjs bundle"));
        }
        if !script && !media.starts_with("image/") {
            return Err(invalid(&key, "expected a local image"));
        }
        let bytes = self
            .files
            .get(&key)
            .ok_or_else(|| invalid(&key, "file is absent from the mockup"))?;
        add_inline_bytes(inlined, bytes.len().div_ceil(3) * 4, source)?;
        Ok(format!("data:{media};base64,{}", STANDARD.encode(bytes)))
    }

    fn preview_css(
        &self,
        source: &str,
        css: &str,
        inlined: &Cell<usize>,
    ) -> Result<String, DesignError> {
        let mut input = ParserInput::new(css);
        let mut output = String::with_capacity(css.len());
        let mut cursor = 0;
        let mut image = |range: std::ops::Range<usize>, url: &str| {
            // Fragment references name paints, masks and filters in the same SVG.
            if url.starts_with('#') {
                return Ok(());
            }
            let data = self.preview_asset(source, url, false, inlined)?;
            output.push_str(&css[cursor..range.start]);
            output.push_str(&format!("url({data})"));
            cursor = range.end;
            Ok(())
        };
        css_urls(&mut Parser::new(&mut input), 0, &mut image).map_err(|error| {
            match error.kind {
                cssparser::ParseErrorKind::Custom(error) => error,
                cssparser::ParseErrorKind::Basic(_) => invalid(source, "invalid CSS URL"),
            }
        })?;
        output.push_str(&css[cursor..]);
        Ok(output)
    }
}

fn css_urls<'i>(
    parser: &mut Parser<'i, '_>,
    depth: usize,
    image: &mut impl FnMut(std::ops::Range<usize>, &str) -> Result<(), DesignError>,
) -> Result<(), ParseError<'i, DesignError>> {
    if depth > 64 {
        return Err(parser.new_custom_error(invalid("CSS", "nesting is too deep")));
    }
    while !parser.is_exhausted() {
        let start = parser.position().byte_index();
        let token = parser.next_including_whitespace_and_comments()?.clone();
        let url = match token {
            Token::UnquotedUrl(url) => url,
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                parser.parse_nested_block(|block| Ok(block.expect_string_cloned()?))?
            }
            Token::AtKeyword(name) if name.eq_ignore_ascii_case("import") => {
                return Err(parser.new_custom_error(invalid("CSS", "@import is unsupported")));
            }
            Token::Function(name)
                if ["image-set", "-webkit-image-set", "src"]
                    .iter()
                    .any(|unsupported| name.eq_ignore_ascii_case(unsupported)) =>
            {
                return Err(parser.new_custom_error(invalid("CSS", "use url() for image assets")));
            }
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                parser.parse_nested_block(|nested| css_urls(nested, depth + 1, image))?;
                continue;
            }
            Token::BadUrl(_) => return Err(parser.new_custom_error(invalid("CSS", "invalid URL"))),
            _ => continue,
        };
        image(start..parser.position().byte_index(), &url)
            .map_err(|error| parser.new_custom_error(error))?;
    }
    Ok(())
}

fn asset_path(source: &str, relative: &str) -> Result<String, DesignError> {
    if relative.contains(':') || relative.starts_with('/') || relative.contains('\\') {
        return Err(invalid(
            source,
            &format!("expected a relative bundle path, got {relative}"),
        ));
    }
    let mut parts = source.split('/').collect::<Vec<_>>();
    parts.pop();
    for part in relative.split('/') {
        match part {
            "." => (),
            ".." if parts.pop().is_some() => (),
            "" | ".." => return Err(invalid(source, "asset must be inside the mockup")),
            part => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

fn add_inline_bytes(inlined: &Cell<usize>, bytes: usize, page: &str) -> Result<(), DesignError> {
    let total = inlined.get() + bytes;
    if total > 2 * 1024 * 1024 {
        return Err(invalid(page, "preview is too large after inlining assets"));
    }
    inlined.set(total);
    Ok(())
}

fn reject(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.into())
}

fn invalid(page: &str, reason: &str) -> DesignError {
    DesignError::InvalidCommand(format!("{page}: {reason}"))
}
