//! One job: a module with the names of a new one and nothing behind them, for a check that is
//! tried without the work.
//!
//! A test of a new module cannot even load without it, so its absence says nothing of the test.
//! Here every name the module exports is a function that does nothing, or that throws when the
//! run asks for it: a test that passes with both never looks at what the module does. Only
//! JavaScript and TypeScript, whose exports stand in the text; a name that is missed or written
//! otherwise leaves a module that does not load, never a test that is judged wrongly.
use std::collections::BTreeSet;

/// The variable that makes every function of a stand-in throw.
pub(crate) const THROWS: (&str, &str) = ("SHADOWS_WITHOUT", "throws");

/// What every name of a stand-in is: a function that answers nothing, has every method it is
/// asked for, and makes objects that have them too. `then` is not one, or nothing could await it.
const NOTHING: &str = r#"const shadowsNothing = (name) => {
  const inside = {
    get: (at, key) => (key in at || typeof key === "symbol" || key === "then")
      ? at[key] : shadowsNothing(key),
  };
  const nothing = function () {
    if (globalThis.process?.env?.VARIABLE === "VALUE") {
      throw new Error(`${name} is out: this run is without the work`);
    }
    if (new.target) return new Proxy(this, inside);
  };
  return new Proxy(nothing, inside);
};
"#;

/// What TypeScript wants said in it.
const TYPED: [(&str, &str); 5] = [
    ("(name) =>", "(name: any): any =>"),
    ("const inside =", "const inside: any ="),
    ("(at, key)", "(at: any, key: any)"),
    ("function ()", "function (this: any): any"),
    ("globalThis.", "(globalThis as any)."),
];

/// What stands in a module: the names it exports, `default` among them, and the lines that hand
/// on whatever another module exports.
#[derive(Default)]
struct Exports {
    names: BTreeSet<String>,
    whole: Vec<String>,
}

pub(crate) struct StandIn;

impl StandIn {
    /// What stands for `path` while the work is out: `now` is its text with the work, `before`
    /// that at the work's base, when it was there. None when the base's own state does, or when
    /// the text says no names.
    pub(crate) fn of(path: &str, now: &str, before: Option<&str>) -> Option<String> {
        let extension = Self::extension(path)?;
        let typed = matches!(&*extension, "ts" | "mts" | "cts" | "tsx");
        let begins = |word: &str| now.lines().any(|line| Self::after(line, word).is_some());
        let module =
            !matches!(&*extension, "cjs" | "cts") && (begins("export") || begins("import"));
        if !module {
            // A name a module like this lacks is `undefined` there: its test loads all the same.
            let exports = now.contains("module.exports") || now.contains("exports.");
            return (before.is_none() && exports && !typed).then(|| Self::required(now));
        }
        let mut exports = Exports::of(now)?;
        if let Some(before) = before {
            let had = Exports::of(before)?;
            exports.names.retain(|name| !had.names.contains(name));
            exports.whole.retain(|line| !had.whole.contains(line));
        }
        if exports.names.is_empty() && exports.whole.is_empty() {
            // A new file that exports nothing is a program: its absence is the honest state.
            return None;
        }
        Some(exports.written(before, typed))
    }

    /// Whether a file named so may have a stand-in, whatever it holds.
    pub(crate) fn knows(path: &str) -> bool {
        Self::extension(path).is_some()
    }

    /// The extension of a JavaScript or TypeScript module; none for any other file.
    fn extension(path: &str) -> Option<String> {
        let name = path.rsplit('/').next()?.to_ascii_lowercase();
        let (stem, extension) = name.rsplit_once('.')?;
        let known = ["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"].contains(&extension);
        // A `.d.ts` only describes one.
        (known && !stem.ends_with(".d")).then(|| extension.to_string())
    }

    /// `line` after `word`, when that is its first word.
    fn after<'a>(line: &'a str, word: &str) -> Option<&'a str> {
        let rest = line.trim_start().strip_prefix(word)?;
        let ends = rest.starts_with(|c: char| c.is_whitespace() || matches!(c, '{' | '*'));
        ends.then(|| rest.trim_start())
    }

    /// A stand-in for a module that is `require`d: it has every name it is asked for. Those the
    /// text assigns are written out, for an `import` that reads them there.
    fn required(now: &str) -> String {
        let mut names = BTreeSet::new();
        for (at, said) in now.match_indices("exports.") {
            let name = Exports::name(&now[at + said.len()..]);
            names.extend(name.map(|(name, _)| name.to_string()));
        }
        let object = now.split_once("module.exports = {");
        let object = object.and_then(|(_, rest)| rest.split_once('}'));
        for one in object.map_or("", |(list, _)| list).split(',') {
            let name = Exports::name(one.trim_start());
            names.extend(name.map(|(name, _)| name.to_string()));
        }
        let mut text = Self::head(false);
        text.push_str("const shadowsAll = shadowsNothing(\"module.exports\");\n");
        for name in names {
            text.push_str(&format!(
                "exports.{name} = shadowsAll.{name} = shadowsNothing(\"{name}\");\n"
            ));
        }
        text.push_str("module.exports = shadowsAll;\n");
        text
    }

    fn head(typed: bool) -> String {
        let (variable, value) = THROWS;
        let mut nothing = NOTHING
            .replace("VARIABLE", variable)
            .replace("VALUE", value);
        if typed {
            for (plain, said) in TYPED {
                nothing = nothing.replace(plain, said);
            }
        }
        let known = core_workspaces::STANDS_IN;
        format!("// {known}: the work's own file comes back after it.\n{nothing}")
    }
}

impl Exports {
    /// None when an export is written in a way this does not read.
    fn of(text: &str) -> Option<Self> {
        let mut found = Self::default();
        let mut at = 0;
        for whole in text.split_inclusive('\n') {
            let line = whole.trim_end();
            if let Some(said) = StandIn::after(line, "export") {
                match said.chars().next()? {
                    '*' => found.star(line, said)?,
                    '{' => {
                        // The list may go on for many lines.
                        let (_, list) = text[at..].split_once('{')?;
                        found.list(list.split_once('}')?.0)?;
                    }
                    _ => found.declared(said)?,
                }
            }
            at += whole.len();
        }
        Some(found)
    }

    /// `export * from "./a"`, and `export * as a from "./a"`, which is one name.
    fn star(&mut self, line: &str, said: &str) -> Option<()> {
        let after = said[1..].trim_start();
        match after.strip_prefix("as ") {
            Some(named) => {
                let (name, _) = Self::name(named.trim_start())?;
                self.names.insert(name.to_string());
            }
            None if after.contains(['"', '\'']) => self.whole.push(line.trim().to_string()),
            None => return None,
        }
        Some(())
    }

    fn list(&mut self, list: &str) -> Option<()> {
        for one in list.split(',').map(str::trim).filter(|one| !one.is_empty()) {
            if one.starts_with("type ") || one.starts_with("//") {
                continue;
            }
            let renamed = one.rsplit_once(" as ").map(|(_, shown)| shown.trim());
            let (name, rest) = Self::name(renamed.unwrap_or(one))?;
            if !rest.is_empty() {
                return None;
            }
            self.names.insert(name.to_string());
        }
        Some(())
    }

    /// The name after `export`: of a function, a class, an enum or a variable. A type is no
    /// value and has none.
    fn declared(&mut self, said: &str) -> Option<()> {
        let mut words = said;
        loop {
            let (word, rest) = Self::name(words)?;
            let rest = rest.trim_start();
            match word {
                "default" => {
                    self.names.insert(word.to_string());
                    return Some(());
                }
                "type" | "interface" | "declare" | "namespace" => return Some(()),
                "async" | "abstract" => words = rest,
                "const" if rest.starts_with("enum ") => words = rest,
                "function" | "class" | "enum" | "const" | "let" | "var" => {
                    let named = rest.trim_start_matches('*').trim_start();
                    self.names.insert(Self::name(named)?.0.to_string());
                    return Some(());
                }
                _ => return None,
            }
        }
    }

    /// The name `text` begins with, and what follows it.
    fn name(text: &str) -> Option<(&str, &str)> {
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
        let end = text.find(|c| !part(c)).unwrap_or(text.len());
        let (name, rest) = text.split_at(end);
        let begins = name.chars().next()?;
        (!begins.is_ascii_digit()).then_some((name, rest))
    }

    /// The module: `before` as it was, then every name it did not have.
    fn written(&self, before: Option<&str>, typed: bool) -> String {
        let mut text = before.map(str::to_string).unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&StandIn::head(typed));
        for line in &self.whole {
            text.push_str(line);
            text.push('\n');
        }
        for (at, name) in self.names.iter().enumerate() {
            // Under a name of its own: the text before may have one like it that is not exported.
            text.push_str(&format!(
                "var shadowsNothing{at} = shadowsNothing(\"{name}\");\n\
                 export {{ shadowsNothing{at} as {name} }};\n"
            ));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::StandIn;

    /// The names a stand-in that is `import`ed exports.
    fn names(made: &str) -> Vec<&str> {
        let exported = made.lines().filter_map(|line| {
            let one = line.strip_prefix("export { shadowsNothing")?;
            one.split_once(" as ")?.1.strip_suffix(" };")
        });
        exported.collect()
    }

    #[test]
    fn a_stand_in_has_the_names_a_new_module_exports() {
        let text = "import { a } from './a.js';\n\
            export async function create(order) {}\r\n\
            export const LIMIT = 10;\nexport class Orders {}\nexport default create;\n\
            export {\n  one,\n  two as second,\n  type Kind,\n};\n\
            export * from './more.js';\n  export function* each() {}\n\
            export interface Shape { export: string }\nexport type Id = string;\n\
            // exported elsewhere\nconst exportable = 1;\n";
        let made = StandIn::of("src/orders.ts", text, None).unwrap();
        let all = "LIMIT Orders create default each one second";
        assert_eq!(names(&made).join(" "), all);
        assert!(made.contains("\nexport * from './more.js';\n"), "{made}");
        assert!(made.contains("(globalThis as any).process"), "{made}");

        // A module that was there keeps its base's text, with only the names it lacked.
        let before = "export const LIMIT = 5;\nconst create = 1;";
        let made = StandIn::of("src/orders.js", text, Some(before)).unwrap();
        assert!(made.starts_with(before), "{made}");
        assert!(!names(&made).contains(&"LIMIT") && names(&made).contains(&"create"));
        assert!(StandIn::of("src/orders.js", before, Some(before)).is_none());
    }

    #[test]
    fn what_cannot_be_read_has_no_stand_in() {
        for (path, text) in [
            ("src/orders.py", "def create(): pass"),
            ("src/orders.d.ts", "export const a: number;"),
            ("src/orders.js", "export const { a, b } = both;\n"),
            ("src/orders.ts", "export = create;\n"),
            // A program with no exports is simply not there.
            ("src/main.js", "import './server.js';\nstart();\n"),
            ("src/main.js", "start();\n"),
        ] {
            assert!(StandIn::of(path, text, None).is_none(), "{path}: {text}");
        }
        let required = "function a() {}\nmodule.exports = { a, c: 1 };\nexports.b = 1;\n";
        let made = StandIn::of("src/orders.js", required, None).unwrap();
        let has = |name: &str| made.contains(&format!("\nexports.{name} = shadowsAll."));
        assert!(has("a") && has("b") && has("c"), "{made}");
        assert!(StandIn::of("src/orders.js", required, Some("start();")).is_none());
    }
}
