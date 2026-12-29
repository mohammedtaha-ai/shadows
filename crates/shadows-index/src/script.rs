//! One job: the script inside a markup file (Vue, Svelte, Astro, HTML), read as
//! the TypeScript it is, at the lines it stands on.

use crate::language::{Language, Reader};
use crate::{Outline, outline};

pub(crate) fn read(text: &str, out: &mut Outline) {
    let language = Language::typescript();
    let Reader::Grammar(grammar, _) = language.reader else {
        return;
    };
    for (start, end) in scripts(text) {
        let above = text[..start].matches('\n').count() as u32;
        let mut read = Outline::default();
        outline::read(language, &grammar(), &text[start..end], &mut read);
        for mut symbol in read.symbols {
            symbol.line += above;
            symbol.end_line += above;
            out.symbols.push(symbol);
        }
        for mut import in read.imports {
            import.line += above;
            out.imports.push(import);
        }
    }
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
