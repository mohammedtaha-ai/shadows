//! One job: the script inside a markup file (Vue, Svelte, Astro, HTML), read as
//! the TypeScript it is, at the lines it stands on.

use crate::language::{Language, Reader};
use crate::{Symbol, outline};

pub(crate) fn symbols(text: &str) -> Vec<Symbol> {
    let language = Language::typescript();
    let Reader::Grammar(grammar, _) = language.reader else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (start, end) in scripts(text) {
        let above = text[..start].matches('\n').count() as u32;
        for mut symbol in outline::symbols(language, &grammar(), &text[start..end]) {
            symbol.line += above;
            symbol.end_line += above;
            found.push(symbol);
        }
    }
    found
}

/// Where each script's text starts and ends: `<script>` blocks, and the fenced
/// head of an Astro file.
fn scripts(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    if let Some(head) = text.strip_prefix("---\n")
        && let Some(end) = head.find("\n---")
    {
        found.push((4, 4 + end));
    }
    let mut at = 0;
    while let Some(open) = text[at..].find("<script") {
        let open = at + open;
        let Some(start) = text[open..].find('>').map(|i| open + i + 1) else {
            break;
        };
        let Some(end) = text[start..].find("</script").map(|i| start + i) else {
            break;
        };
        found.push((start, end));
        at = end;
    }
    found
}
