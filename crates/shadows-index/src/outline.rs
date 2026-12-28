//! One job: a grammar's tree in, a file's symbols out. The query names the
//! definitions; everything else (what encloses each, its signature, its doc
//! line) is read the same way for every language.

use std::collections::{HashMap, HashSet};

use tree_sitter::{Node, Parser, QueryCursor, StreamingIterator};

use crate::language::Language;
use crate::{Outline, Symbol, imports};

/// The most symbols one file gives: a file past it is data, not code to find.
pub(crate) const SYMBOLS_MAX: usize = 3_000;
const LINE_CHARS: usize = 200;
const DOC_CHARS: usize = 160;
/// Decorators longer than this together are left out of a signature.
const DECORATORS_MAX: usize = 100;

/// One definition as its query matched it.
struct Found<'t> {
    node: Node<'t>,
    name_at: Node<'t>,
    name: String,
    kind: &'static str,
    /// The type a method names itself outside of, as in Go and C++.
    owner: Option<String>,
    pattern: usize,
}

/// A definition still open around the one being read.
struct Open {
    end: usize,
    name: String,
    kind: &'static str,
    /// Its value is a call around a function, as a store or a memo is made.
    wrapped: bool,
}

/// What one parse of `text` gives, into `out`: its symbols, its imports and the
/// package it declares.
pub(crate) fn read(
    language: &Language,
    grammar: &tree_sitter::Language,
    text: &str,
    out: &mut Outline,
) {
    let mut parser = Parser::new();
    if parser.set_language(grammar).is_err() {
        return;
    }
    let Some(tree) = parser.parse(text, None) else {
        return;
    };
    if let Some(query) = language.query(grammar) {
        out.symbols = symbols(language, query, tree.root_node(), text);
    }
    (out.imports, out.package) = imports::read(language.name(), tree.root_node(), text);
}

fn symbols(
    language: &Language,
    query: &tree_sitter::Query,
    root: Node<'_>,
    text: &str,
) -> Vec<Symbol> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = matched(query, root, text);
    found.sort_by_key(|f| {
        let start = if f.kind == "route" {
            f.name_at.start_byte()
        } else {
            f.node.start_byte()
        };
        (
            start,
            std::cmp::Reverse(f.node.end_byte()),
            f.name_at.start_byte(),
        )
    });
    if language.name() == "css" {
        // A style sheet says one class or variable again for each state and theme.
        let mut said = HashSet::new();
        found.retain(|f| said.insert((f.kind, f.name.clone())));
    }
    let mut open: Vec<Open> = Vec::new();
    let mut symbols = Vec::new();
    for f in &found {
        let at = f.name_at.start_byte();
        open.retain(|o| at < o.end);
        let functions = open
            .iter()
            .filter(|o| matches!(o.kind, "function" | "method") && !o.wrapped)
            .count();
        let wrapped = wrapped_call(f.node);
        let kept = match f.kind {
            "route" => true,
            "function" => {
                functions == 0
                    || (functions == 1
                        && wrapped.is_none_or(|call| starts(call, text, "useCallback")))
            }
            "class" | "scope" => true,
            _ => functions == 0,
        };
        if !kept {
            continue;
        }
        let in_type = open.last().is_some_and(|o| {
            matches!(
                o.kind,
                "class" | "struct" | "enum" | "trait" | "interface" | "scope"
            )
        });
        let test = open
            .iter()
            .any(|o| o.kind == "module" && matches!(o.name.as_str(), "tests" | "test"));
        let mut parents: Vec<&str> = open.iter().map(|o| o.name.as_str()).collect();
        if let Some(owner) = &f.owner {
            parents.push(owner);
        }
        let signature = signature(f, text);
        if f.kind != "scope" {
            let parent = Some(parents.join(".")).filter(|p| !p.is_empty());
            symbols.push(Symbol {
                public: public(language.name(), &f.name, &signature, parent.is_some()),
                name: f.name.clone(),
                kind: if f.kind == "function" && in_type {
                    "method"
                } else {
                    f.kind
                },
                parent,
                line: f.name_at.start_position().row as u32 + 1,
                end_line: last_row(f.node) as u32 + 1,
                signature,
                doc: doc(f.node, text, &lines),
                test,
            });
            if symbols.len() >= SYMBOLS_MAX {
                break;
            }
        }
        if f.kind != "route" {
            open.push(Open {
                end: f.node.end_byte(),
                name: f.name.clone(),
                kind: f.kind,
                wrapped: wrapped.is_some() && functions == 0,
            });
        }
    }
    symbols
}

/// The query's definitions, each name once: the first pattern that names it wins.
fn matched<'t>(query: &tree_sitter::Query, root: Node<'t>, text: &str) -> Vec<Found<'t>> {
    let names = query.capture_names();
    let mut by_name: HashMap<usize, Found<'t>> = HashMap::new();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, root, text.as_bytes());
    while let Some(m) = matches.next() {
        let (mut node, mut name_at, mut owner, mut kind) = (None, None, None, "");
        let (mut on, mut method) = (None, None);
        let mut attribute = false;
        for capture in m.captures() {
            match names[capture.index as usize] {
                "name" | "route.path" => name_at = Some(capture.node),
                "owner" => owner = Some(of(capture.node, text).to_string()),
                "route.on" => on = Some(of(capture.node, text)),
                "route.attribute" => attribute = true,
                "route.method" => method = Some(of(capture.node, text)),
                other => {
                    node = Some(capture.node);
                    kind = known_kind(other);
                }
            }
        }
        let (Some(node), Some(name_at)) = (node, name_at) else {
            continue;
        };
        let raw = of(name_at, text);
        let name = if attribute {
            match attribute_route(of(node, text), raw) {
                Some(name) => name,
                None => continue,
            }
        } else if kind == "route" {
            match route(on, method.unwrap_or_default(), raw) {
                Some(name) => name,
                None => continue,
            }
        } else {
            raw.trim_matches(['"', '\'', '`']).to_string()
        };
        // An empty name is a parse error's; a long one is an expression.
        if name.is_empty() || name.len() > 200 || name == "_" {
            continue;
        }
        let found = Found {
            node,
            name_at,
            name,
            kind,
            owner,
            pattern: m.pattern_index,
        };
        match by_name.entry(name_at.start_byte()) {
            std::collections::hash_map::Entry::Occupied(mut held) => {
                if held.get().pattern > found.pattern {
                    held.insert(found);
                }
            }
            std::collections::hash_map::Entry::Vacant(free) => {
                free.insert(found);
            }
        }
    }
    by_name.into_values().collect()
}

/// The query's capture as a kind that outlives the query.
fn known_kind(capture: &str) -> &'static str {
    const KINDS: [&str; 17] = [
        "function",
        "method",
        "class",
        "struct",
        "enum",
        "trait",
        "interface",
        "type",
        "module",
        "macro",
        "constant",
        "property",
        "scope",
        "route",
        "variable",
        "keyframes",
        "table",
    ];
    KINDS
        .into_iter()
        .find(|kind| *kind == capture)
        .unwrap_or("symbol")
}

/// `POST /reports` for a call that adds a route, or `None` for a call that only
/// looks like one, such as an HTTP client's `axios.get("/reports", …)`.
fn route(on: Option<&str>, method: &str, path: &str) -> Option<String> {
    let path = path.trim_matches(['"', '\'', '`']);
    let method = method.to_lowercase();
    let method = method.strip_prefix("map").unwrap_or(&method);
    let verb = matches!(
        method,
        "get" | "post" | "put" | "patch" | "delete" | "options" | "any" | "all"
    );
    let mounts = matches!(
        method,
        "route" | "handle" | "handlefunc" | "path" | "re_path"
    );
    if !(verb || mounts) || path.contains(char::is_whitespace) {
        return None;
    }
    match on {
        // A bare call or a chained one: Django's `path(…)`, axum's `.route(…)`.
        None => {
            if !mounts || (method == "route" && !path.starts_with('/')) {
                return None;
            }
        }
        Some(on) => {
            let last = on.rsplit(['.', ':', '>', '$']).next().unwrap_or(on);
            let last = last.to_lowercase();
            let server = matches!(
                last.as_str(),
                "app"
                    | "server"
                    | "fastify"
                    | "hono"
                    | "mux"
                    | "http"
                    | "r"
                    | "e"
                    | "g"
                    | "group"
                    | "endpoints"
            ) || last.ends_with("router")
                || last.ends_with("route")
                || last.ends_with("routes")
                || last.ends_with("group");
            // Laravel paths may leave the first slash out.
            if !server || !(path.starts_with('/') || on == "Route") {
                return None;
            }
        }
    }
    let slash = if path.starts_with(['/', '^']) {
        ""
    } else {
        "/"
    };
    Some(if verb {
        format!("{} {slash}{path}", method.to_uppercase())
    } else {
        format!("{slash}{path}")
    })
}

/// `POST /reports` for an attribute that puts a handler on a path, as actix's
/// `#[post("/reports")]` and utoipa's `#[path(post, path = "/reports")]` do.
fn attribute_route(attribute: &str, path: &str) -> Option<String> {
    let path = path.trim_matches('"');
    let before = attribute.split('"').next()?;
    let verb = (before.split(|c: char| !c.is_alphanumeric()))
        .find(|w| matches!(*w, "get" | "post" | "put" | "patch" | "delete"))?;
    path.starts_with('/')
        .then(|| format!("{} {path}", verb.to_uppercase()))
}

fn of<'s>(node: Node<'_>, text: &'s str) -> &'s str {
    text.get(node.byte_range()).unwrap_or_default()
}

/// The callee of `const x = callee(() => …)`, when the node is one.
fn wrapped_call(node: Node<'_>) -> Option<Node<'_>> {
    let value = node.child_by_field_name("value")?;
    (node.kind() == "variable_declarator" && value.kind() == "call_expression")
        .then(|| value.child_by_field_name("function"))?
}

fn starts(node: Node<'_>, text: &str, with: &str) -> bool {
    let callee = of(node, text);
    callee == with || callee.rsplit('.').next() == Some(with)
}

/// The node with what stands around it: `export`, `const`, decorators.
fn outer(node: Node<'_>) -> Node<'_> {
    let mut at = node;
    while let Some(up) = at.parent() {
        let around = matches!(
            up.kind(),
            "export_statement"
                | "decorated_definition"
                | "lexical_declaration"
                | "variable_declaration"
                | "ambient_declaration"
                | "template_declaration"
                | "type_declaration"
        );
        // `const a = …, b = …` or Go's `type ( … )`: only the first is its start.
        if !around
            || (up.start_position().row != at.start_position().row
                && up.kind() == "type_declaration")
        {
            break;
        }
        at = up;
    }
    at
}

/// Where a definition's body starts, or its end when it has none.
fn body(node: Node<'_>) -> Option<Node<'_>> {
    const BODIES: [&str; 14] = [
        "function_body",
        "class_body",
        "enum_class_body",
        "enum_body",
        "block",
        "declaration_list",
        "field_declaration_list",
        "enum_variant_list",
        "accessor_list",
        "arrow_expression_clause",
        "enumerator_list",
        "interface_body",
        "extension_body",
        "protocol_body",
    ];
    for field in ["body", "computed_value"] {
        if let Some(body) = node.child_by_field_name(field) {
            return Some(body);
        }
    }
    for field in ["value", "type", "accessors"] {
        let Some(value) = node.child_by_field_name(field) else {
            continue;
        };
        if let Some(body) = value.child_by_field_name("body") {
            return Some(body);
        }
        if value.kind() == "call_expression" {
            let arguments = value.child_by_field_name("arguments")?;
            return arguments.named_child(0)?.child_by_field_name("body");
        }
        // Go's `type X struct { … }` keeps its fields one level down.
        if matches!(value.kind(), "struct_type" | "interface_type") {
            return (0..value.child_count())
                .filter_map(|i| value.child(i))
                .find(|c| c.kind() == "field_declaration_list" || c.kind() == "{");
        }
        if field == "accessors" {
            return Some(value);
        }
    }
    (0..node.child_count())
        .filter_map(|i| node.child(i))
        .find(|c| BODIES.contains(&c.kind()))
}

/// The declaration without its body, on one line.
fn signature(f: &Found<'_>, text: &str) -> String {
    if f.kind == "route" {
        let from = f.name_at.start_byte();
        let end = f.node.end_byte();
        let end = body_in(f.node).unwrap_or(end);
        return one_line(
            text.get(from..end)
                .unwrap_or_default()
                .trim_end_matches([')', ' ', '{']),
        );
    }
    let outer = outer(f.node);
    let start = outer.start_byte().max(after_decorators(outer, f.node));
    let end = body(f.node).map_or(f.node.end_byte(), |b| b.start_byte());
    let declared = text
        .get(start..end.max(start))
        .unwrap_or_default()
        .trim_end();
    let declared = declared
        .trim_end_matches("=>")
        .trim_end_matches(['{', ':', '=', '(', ' ', '\n', '\r', '\t']);
    let declared = declared.strip_suffix(" do").unwrap_or(declared);
    one_line(declared)
}

/// Where a route's inline handler starts its body: its code is not signature.
fn body_in(call: Node<'_>) -> Option<usize> {
    let arguments = call.child_by_field_name("arguments")?;
    let last = arguments.named_child(arguments.named_child_count().checked_sub(1)? as u32)?;
    Some(last.child_by_field_name("body")?.start_byte())
}

/// Past the leading decorators and attributes, when they are too long to show.
fn after_decorators(outer: Node<'_>, node: Node<'_>) -> usize {
    let mut end = outer.start_byte();
    for around in [outer, node] {
        for i in 0..around.child_count() {
            let Some(child) = around.child(i) else { break };
            if !matches!(
                child.kind(),
                "decorator" | "attribute_list" | "annotation" | "attribute"
            ) {
                break;
            }
            end = child.end_byte();
        }
    }
    if end - outer.start_byte() > DECORATORS_MAX {
        end
    } else {
        outer.start_byte()
    }
}

/// Whitespace runs as one space, at most `LINE_CHARS` characters.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.len() > LINE_CHARS * 4 {
            break;
        }
    }
    cut(&out, LINE_CHARS)
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut short: String = text.chars().take(max - 1).collect();
    short.push('…');
    short
}

/// The row of a node's last character: a node that ends with its newline ends on
/// the row before.
fn last_row(node: Node<'_>) -> usize {
    let end = node.end_position();
    if end.column == 0 && end.row > node.start_position().row {
        end.row - 1
    } else {
        end.row
    }
}

/// The first line of a definition's comment above it, or of its docstring.
fn doc(node: Node<'_>, text: &str, lines: &[&str]) -> Option<String> {
    let first = node
        .child_by_field_name("body")
        .and_then(|b| b.named_child(0))
        .filter(|s| s.kind() == "expression_statement")
        .and_then(|s| s.named_child(0))
        .filter(|s| s.kind() == "string");
    if let Some(docstring) = first {
        let text = of(docstring, text).trim_start_matches(['r', 'u', 'b', 'f']);
        return text.lines().find_map(comment_text);
    }
    doc_above(lines, outer(node).start_position().row)
}

/// The first line of the comment that ends on the line above `row`, attributes
/// and decorators between them passed over.
pub(crate) fn doc_above(lines: &[&str], row: usize) -> Option<String> {
    let mut top = None;
    for line in lines[..row.min(lines.len())].iter().rev().take(60) {
        let line = line.trim();
        // Rust's `//!` speaks of the file, not of the item below it.
        if is_comment(line) && !line.starts_with("//!") {
            top = Some(line).filter(|l| comment_text(l).is_some()).or(top);
        } else if top.is_some() || !(line.starts_with("#[") || line.starts_with('@')) {
            break;
        }
    }
    comment_text(top?)
}

fn is_comment(line: &str) -> bool {
    if line.starts_with("#[") || line.starts_with("#!") {
        return false;
    }
    ["//", "/*", "*", "#", "--", "<!--"]
        .iter()
        .any(|mark| line.starts_with(mark))
}

/// A comment line without its marks, or `None` when nothing is said in it.
fn comment_text(line: &str) -> Option<String> {
    const NOTHING: [&str; 13] = [
        "copyright",
        "license",
        "licensed",
        "spdx",
        "eslint",
        "prettier",
        "@ts-",
        "biome",
        "clippy",
        "coding:",
        "noqa",
        "tslint",
        "vim:",
    ];
    let text = line
        .trim()
        .trim_start_matches(['/', '*', '!', '#', '-', '<', '"', '\'', '=', ' '])
        .trim_end_matches(['/', '*', '-', '>', '"', '\'', '=', ' ']);
    let lower = text.to_lowercase();
    let says = text.chars().filter(|c| c.is_alphabetic()).count() >= 3
        && !NOTHING
            .iter()
            .any(|n| lower.starts_with(n) || (n == &"copyright" && lower.contains(n)));
    says.then(|| cut(text, DOC_CHARS))
}

/// The first line of the comment, docstring, heading or title a file opens with.
pub(crate) fn file_doc(text: &str) -> Option<String> {
    let mut docstring = false;
    for line in text.lines().take(40) {
        let line = line.trim();
        let passed = line.is_empty()
            || line.starts_with("#!")
            || line.starts_with("<?")
            || line.starts_with("---")
            || line.starts_with("<!DOCTYPE")
            || line.starts_with("<html")
            || line.starts_with("<head")
            || line.starts_with("<meta")
            || line.trim_matches([';', '"', '\'']).starts_with("use ") && line.len() < 16;
        if passed {
            continue;
        }
        if let Some(title) = line.strip_prefix("<title>") {
            return comment_text(title.split("</").next()?);
        }
        if line.starts_with("\"\"\"") || line.starts_with("'''") {
            docstring = true;
        }
        // Rust's `///` speaks of the item below it, not of the file.
        if (is_comment(line) && !line.starts_with("///")) || docstring {
            if let Some(said) = comment_text(line) {
                return Some(said);
            }
            continue;
        }
        return None;
    }
    None
}

/// Whether other files may use a symbol, as its language says it.
fn public(language: &str, name: &str, signature: &str, member: bool) -> bool {
    let word = |w: &str| signature.split([' ', '(']).take(6).any(|part| part == w);
    match language {
        "rust" => signature.starts_with("pub"),
        "typescript" | "tsx" | "javascript" if !member => signature.starts_with("export"),
        "go" => name.starts_with(char::is_uppercase),
        "python" => !name.starts_with('_'),
        _ => !(word("private") || word("protected") || name.starts_with('#')),
    }
}
