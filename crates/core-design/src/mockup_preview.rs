//! Render a static preview from verified, manifest-listed files.

use std::collections::BTreeSet;

use base64::{Engine, engine::general_purpose::STANDARD};
use lol_html::{RewriteStrSettings, element, html_content::ContentType, rewrite_str};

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
        let mut inlined = 0;
        let output = rewrite_str(html, RewriteStrSettings {
            element_content_handlers: vec![
                element!("script,iframe,frame,frameset,object,embed,base,form,svg,math,video,audio,source,template,noscript", |_| {
                    Err(reject("unsupported active element").into())
                }),
                element!("meta[http-equiv]", |_| Err(reject("HTTP metadata is unsupported").into())),
                element!("*", |el| {
                    for attr in el.attributes() {
                        let key = attr.name();
                        if key.starts_with("on")
                            || matches!(key.as_str(), "srcdoc" | "srcset" | "ping" | "formaction" | "action")
                        {
                            return Err(reject("unsupported active attribute").into());
                        }
                    }
                    if let Some(id) = el.get_attribute("data-mockup-region") && !found.insert(id) {
                        return Err(reject("duplicate region marker").into());
                    }
                    let tag = el.tag_name();
                    if tag == "link" {
                        if el.get_attribute("rel").as_deref() != Some("stylesheet") {
                            return Err(reject("only local stylesheet links are supported").into());
                        }
                        let relative = el.get_attribute("href").ok_or_else(|| reject("missing stylesheet href"))?;
                        let key = asset_path(page, &relative);
                        if Self::media(&key)? != "text/css" {
                            return Err(reject("stylesheet must name CSS").into());
                        }
                        let css = self.text(&key)?;
                        inlined += css.len();
                        if inlined > 2 * 1024 * 1024 {
                            return Err(reject("preview is too large after inlining assets").into());
                        }
                        if css.contains('<') {
                            return Err(reject("invalid CSS markup").into());
                        }
                        el.replace(&format!("<style>{css}</style>"), ContentType::Html);
                    } else {
                        el.remove_attribute("href");
                        if let Some(relative) = el.get_attribute("src") {
                            if tag != "img" {
                                return Err(reject("only local raster images may have a source").into());
                            }
                            let key = asset_path(page, &relative);
                            let media = Self::media(&key)?;
                            if !media.starts_with("image/") {
                                return Err(reject("image source must name a local raster asset").into());
                            }
                            let bytes = self.files.get(&key).ok_or_else(|| reject("image is absent from the mockup"))?;
                            inlined += bytes.len().div_ceil(3) * 4;
                            if inlined > 2 * 1024 * 1024 {
                                return Err(reject("preview is too large after inlining assets").into());
                            }
                            el.set_attribute("src", &format!("data:{media};base64,{}", STANDARD.encode(bytes)))?;
                        }
                    }
                    Ok(())
                }),
            ],
            ..RewriteStrSettings::default()
        }).map_err(|error| invalid(page, &error.to_string()))?;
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
}

fn asset_path(page: &str, relative: &str) -> String {
    page.rsplit_once('/').map_or_else(
        || relative.to_owned(),
        |(dir, _)| format!("{dir}/{relative}"),
    )
}

fn reject(message: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message)
}

fn invalid(page: &str, reason: &str) -> DesignError {
    DesignError::InvalidCommand(format!("{page}: {reason}"))
}
