//! One job: what one file asks of others — its imports as written, with their
//! lines. Which file each one names is the project's to know, not this crate's.
//!
//! Every import is one full name: `use a::{b, c}` and `from .a import b, c` give
//! two. A name is kept once, at its first line.

use std::collections::HashSet;

use tree_sitter::Node;

use crate::Import;

/// The most imports one file gives.
const IMPORTS_MAX: usize = 2_000;

/// A file's imports in line order, and the package or namespace it declares.
pub(crate) fn read(language: &str, root: Node<'_>, text: &str) -> (Vec<Import>, Option<String>) {
    let mut found = Found {
        text,
        seen: HashSet::new(),
        imports: Vec::new(),
        package: None,
    };
    let mut open = vec![root];
    while let Some(node) = open.pop() {
        if found.imports.len() >= IMPORTS_MAX {
            break;
        }
        if !found.take(language, node) {
            let mut cursor = node.walk();
            let at = open.len();
            open.extend(node.named_children(&mut cursor));
            open[at..].reverse();
        }
    }
    found.imports.sort_by_key(|i| i.line);
    (found.imports, found.package)
}

struct Found<'t> {
    text: &'t str,
    seen: HashSet<String>,
    imports: Vec<Import>,
    package: Option<String>,
}

impl Found<'_> {
    /// Takes what `node` imports. True when nothing inside it is to be looked at.
    fn take(&mut self, language: &str, node: Node<'_>) -> bool {
        let kind = node.kind();
        match language {
            "javascript" | "typescript" | "tsx" => {
                if let Some(source) = node.child_by_field_name("source")
                    && source.kind() == "string"
                {
                    self.quoted(source);
                } else if kind == "call_expression"
                    && let Some(callee) = node.child_by_field_name("function")
                    && (callee.kind() == "import" || self.of(callee) == "require")
                    && let Some(path) = node
                        .child_by_field_name("arguments")
                        .and_then(|a| a.named_child(0))
                        .filter(|a| a.kind() == "string")
                {
                    self.quoted(path);
                }
                false
            }
            "python" => self.python(node),
            "go" => {
                if kind == "import_spec"
                    && let Some(path) = node.child_by_field_name("path")
                {
                    self.quoted(path);
                }
                kind == "function_declaration" || kind == "method_declaration"
            }
            "rust" => self.rust(node),
            "php" => self.php(node),
            "java" | "kotlin" => {
                let name = |own: &Self| {
                    children(node)
                        .into_iter()
                        .find(|c| {
                            matches!(
                                c.kind(),
                                "scoped_identifier" | "qualified_identifier" | "identifier"
                            )
                        })
                        .map(|c| own.of(c).replace(char::is_whitespace, ""))
                };
                match kind {
                    "import_declaration" | "import" => {
                        if let Some(name) = name(self) {
                            let all = self.of(node).trim_end_matches([';', ' ']).ends_with('*');
                            self.add(if all { format!("{name}.*") } else { name }, node);
                        }
                        true
                    }
                    "package_declaration" | "package_header" => {
                        self.package = name(self);
                        true
                    }
                    _ => false,
                }
            }
            "csharp" => match kind {
                "using_directive" => {
                    let alias = node.child_by_field_name("name").map(|n| n.id());
                    let named = children(node).into_iter().rfind(|c| {
                        Some(c.id()) != alias && matches!(c.kind(), "qualified_name" | "identifier")
                    });
                    if let Some(named) = named {
                        self.add(self.of(named).replace(char::is_whitespace, ""), node);
                    }
                    true
                }
                "namespace_declaration" | "file_scoped_namespace_declaration" => {
                    if self.package.is_none() {
                        self.package = node
                            .child_by_field_name("name")
                            .map(|n| self.of(n).to_string());
                    }
                    false
                }
                _ => false,
            },
            "ruby" => {
                if kind == "call"
                    && node.child_by_field_name("receiver").is_none()
                    && let Some(method) = node.child_by_field_name("method")
                    && let Some(path) = node
                        .child_by_field_name("arguments")
                        .and_then(|a| a.named_child(0))
                        .filter(|a| a.kind() == "string" && a.named_child_count() == 1)
                {
                    let path = self.of(path).trim_matches(['"', '\'']);
                    match self.of(method) {
                        "require" => self.add(path.to_string(), node),
                        "require_relative" => self.add(format!("./{path}"), node),
                        _ => {}
                    }
                }
                false
            }
            "dart" => {
                if kind == "uri" {
                    self.quoted(node);
                }
                matches!(
                    kind,
                    "class_definition" | "class_declaration" | "function_body"
                )
            }
            "c" | "cpp" => {
                if kind == "preproc_include"
                    && let Some(path) = node.child_by_field_name("path")
                    && path.kind() == "string_literal"
                {
                    self.quoted(path);
                }
                kind == "function_definition"
            }
            // A language whose imports are not read is walked no further.
            _ => true,
        }
    }

    fn of(&self, node: Node<'_>) -> &str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    fn add(&mut self, name: String, at: Node<'_>) {
        // A long name, or one over lines, is an expression or a parse error.
        if name.is_empty() || name.len() > 300 || name.contains(['\n', '"', '\'']) {
            return;
        }
        if self.seen.insert(name.clone()) {
            self.imports.push(Import {
                name,
                line: at.start_position().row as u32 + 1,
            });
        }
    }

    fn quoted(&mut self, node: Node<'_>) {
        let name = self.of(node).trim_matches(['"', '\'', '`']).to_string();
        self.add(name, node);
    }

    fn python(&mut self, node: Node<'_>) -> bool {
        match node.kind() {
            "import_statement" => {
                for name in children(node) {
                    self.add(self.of(plain(name)).to_string(), node);
                }
                true
            }
            "import_from_statement" => {
                let Some(module) = node.child_by_field_name("module_name") else {
                    return true;
                };
                let from = self.of(module).replace(char::is_whitespace, "");
                let mut cursor = node.walk();
                let names: Vec<_> = node.children_by_field_name("name", &mut cursor).collect();
                if names.is_empty() {
                    self.add(from.clone(), node);
                }
                for name in names {
                    let name = self.of(plain(name)).to_string();
                    let dot = if from.ends_with('.') { "" } else { "." };
                    self.add(format!("{from}{dot}{name}"), node);
                }
                true
            }
            _ => false,
        }
    }

    /// `use` trees, and the paths written in full where they are used. A `mod` line
    /// is no import: a parent has to name its child, whatever layer that is in.
    fn rust(&mut self, node: Node<'_>) -> bool {
        match node.kind() {
            "use_declaration" => {
                if let Some(tree) = node.child_by_field_name("argument") {
                    self.use_tree("", tree);
                }
                true
            }
            "scoped_identifier" | "scoped_type_identifier" => {
                let name = self.of(node).replace(char::is_whitespace, "");
                let root = name.split("::").next().unwrap_or_default();
                if name.contains('<') {
                    return false;
                }
                if root.starts_with(|c: char| c.is_ascii_lowercase())
                    && !matches!(root, "std" | "core" | "alloc" | "self")
                {
                    self.add(name, node);
                }
                true
            }
            "attribute_item" | "inner_attribute_item" => true,
            // Code only a test build holds answers to no layer.
            _ => {
                let mut above = node.prev_named_sibling();
                while let Some(attribute) = above.filter(|a| a.kind() == "attribute_item") {
                    let said = self.of(attribute);
                    if said.starts_with("#[cfg(") && said.contains("test") && !said.contains("not(")
                    {
                        return true;
                    }
                    above = attribute.prev_named_sibling();
                }
                false
            }
        }
    }

    fn use_tree(&mut self, before: &str, node: Node<'_>) {
        let join = |name: &str| match before {
            "" => name.to_string(),
            _ => format!("{before}::{name}"),
        };
        match node.kind() {
            "scoped_use_list" => {
                let path = node
                    .child_by_field_name("path")
                    .map(|p| self.of(p).replace(char::is_whitespace, ""));
                let before = path.map_or(before.to_string(), |p| join(&p));
                if let Some(list) = node.child_by_field_name("list") {
                    self.use_tree(&before, list);
                }
            }
            "use_list" => {
                for one in children(node) {
                    self.use_tree(before, one);
                }
            }
            "use_as_clause" => {
                if let Some(path) = node.child_by_field_name("path") {
                    self.use_tree(before, path);
                }
            }
            "use_wildcard" => {
                let path = node.named_child(0).map(|p| self.of(p).to_string());
                self.add(
                    match path {
                        Some(path) => format!("{}::*", join(&path)),
                        None => join("*"),
                    },
                    node,
                );
            }
            "self" if !before.is_empty() => self.add(before.to_string(), node),
            "line_comment" | "block_comment" => {}
            _ => {
                let name = self.of(node).replace(char::is_whitespace, "");
                self.add(join(&name), node);
            }
        }
    }

    /// `use` names, names written in full with their first `\`, and required files.
    /// A class of the same namespace needs neither, and is not found: it stands in
    /// the same folder, so in the same layer.
    fn php(&mut self, node: Node<'_>) -> bool {
        match node.kind() {
            "namespace_definition" => {
                if self.package.is_none() {
                    self.package = node
                        .child_by_field_name("name")
                        .map(|n| self.of(n).to_string());
                }
                false
            }
            "namespace_use_declaration" => {
                let group = children(node)
                    .into_iter()
                    .find(|c| c.kind() == "namespace_use_group");
                let before = group.and_then(|_| {
                    children(node)
                        .into_iter()
                        .find(|c| matches!(c.kind(), "namespace_name" | "name"))
                        .map(|n| self.of(n).trim_matches('\\').to_string())
                });
                for clause in children(group.unwrap_or(node)) {
                    if !clause.kind().starts_with("namespace_use") {
                        continue;
                    }
                    let Some(name) = children(clause)
                        .into_iter()
                        .find(|c| matches!(c.kind(), "qualified_name" | "namespace_name" | "name"))
                    else {
                        continue;
                    };
                    let name = self.of(name).trim_start_matches('\\');
                    let name = match &before {
                        Some(before) => format!("{before}\\{name}"),
                        None => name.to_string(),
                    };
                    self.add(name, clause);
                }
                true
            }
            "qualified_name" => {
                if let Some(name) = self.of(node).strip_prefix('\\') {
                    self.add(name.to_string(), node);
                }
                true
            }
            "require_expression"
            | "require_once_expression"
            | "include_expression"
            | "include_once_expression" => {
                if let Some(path) = node.named_child(0) {
                    let said = self.of(path).trim();
                    let own = said.strip_prefix("__DIR__").map(str::trim_start);
                    let said = own.and_then(|s| s.strip_prefix('.')).unwrap_or(said).trim();
                    let quoted = said.len() > 2
                        && said.starts_with(['"', '\''])
                        && !said[1..said.len() - 1].contains(['"', '\'', '$']);
                    if quoted {
                        let path = said.trim_matches(['"', '\'']).trim_start_matches('/');
                        self.add(format!("./{path}"), node);
                    }
                }
                true
            }
            _ => false,
        }
    }
}

/// The name under an `as`.
fn plain(node: Node<'_>) -> Node<'_> {
    match node.kind() {
        "aliased_import" => node.child_by_field_name("name").unwrap_or(node),
        _ => node,
    }
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}
