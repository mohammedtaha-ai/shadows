//! One job: telling a check's command that ended well and ran no test.
//!
//! A runner whose filter matches nothing, or whose tests are all skipped, ends as a real pass
//! does. A false alarm on a good check costs more than a miss, so the answer is yes only when the
//! command is one known runner and nothing else, its whole output was kept, no line counts a
//! passed test, and the runner's own summary says that none ran.

/// A test runner whose summary is known.
#[derive(Clone, Copy)]
pub(crate) enum Runner {
    Cargo,
    Node,
    Vitest,
    Jest,
    Go,
    Pytest,
    Dotnet,
    Dart,
    Phpunit,
}

impl Runner {
    /// Whether `run`, which ended well after printing `output`, ran no test. `truncated`: the
    /// start of the output was not kept.
    pub(crate) fn ran_nothing(run: &[String], output: &str, truncated: bool) -> bool {
        if truncated {
            return false;
        }
        let text = Self::plain(output);
        let words: Vec<&str> = run.iter().map(String::as_str).collect();
        Self::of(&words, &text)
            .is_some_and(|runner| !Self::counts_a_pass(&text) && runner.says_none(&text))
    }

    /// The runner a command is, through the launchers that only start it. `text` is what it
    /// printed: a package script is known only by the command its launcher echoes.
    fn of(words: &[&str], text: &str) -> Option<Self> {
        let (program, args) = words.split_first()?;
        let after_flags = |args: &[&str]| -> usize {
            (args.iter())
                .position(|arg| !arg.starts_with('-'))
                .unwrap_or(args.len())
        };
        let first = args.first().copied();
        match Self::name(program).as_str() {
            "cargo" => {
                let sub = args.iter().find(|arg| !arg.starts_with(['+', '-']));
                matches!(sub, Some(&("test" | "t"))).then_some(Self::Cargo)
            }
            "node" if args.contains(&"--test") => Some(Self::Node),
            "node" | "php" => {
                let script = args.get(after_flags(args))?;
                if Self::name(program) == "node" && Self::name(script) == "elon-scratch" {
                    return match args.get(after_flags(args) + 1).copied() {
                        Some("web-test") => Some(Self::Vitest),
                        Some("desktop-test") => Some(Self::Node),
                        _ => None,
                    };
                }
                Self::named(&Self::name(script))
            }
            "go" if first == Some("test") => Some(Self::Go),
            "dotnet" if first == Some("test") => Some(Self::Dotnet),
            "flutter" | "dart" if first == Some("test") => Some(Self::Dart),
            "python" | "python3" | "py" => (args.windows(2))
                .any(|pair| pair == ["-m", "pytest"])
                .then_some(Self::Pytest),
            "uv" | "poetry" | "pipenv" if first == Some("run") => Self::of(&args[1..], text),
            "npx" | "bunx" | "pnpx" => Self::of(&args[after_flags(args)..], text),
            "npm" | "pnpm" | "yarn" | "bun" if matches!(first, Some("exec" | "dlx" | "x")) => {
                let rest = &args[1..];
                Self::of(&rest[after_flags(rest)..], text)
            }
            "npm" | "pnpm" | "yarn" | "bun" | "composer" => Self::of_script(text),
            "cmd" => {
                let at = args.iter().position(|arg| arg.eq_ignore_ascii_case("/c"))?;
                Self::of_line(&args[at + 1..].join(" "), text)
            }
            "sh" | "bash" if matches!(first, Some("-c" | "-lc")) => {
                Self::of_line(args.get(1)?, text)
            }
            other => Self::named(other),
        }
    }

    /// A runner started by its own name.
    fn named(name: &str) -> Option<Self> {
        match name {
            "vitest" => Some(Self::Vitest),
            "jest" => Some(Self::Jest),
            "pytest" | "py.test" => Some(Self::Pytest),
            "phpunit" => Some(Self::Phpunit),
            _ => None,
        }
    }

    /// A shell line that is one command; one that joins several proves more than its tests.
    fn of_line(line: &str, text: &str) -> Option<Self> {
        if line.contains(['&', '|', ';', '<', '>', '`', '$', '(']) {
            return None;
        }
        let words: Vec<&str> = (line.split_whitespace())
            .skip_while(|word| *word == "cross-env" || word.contains('='))
            .collect();
        Self::of(&words, text)
    }

    /// The one command a package script ran, as its launcher printed it before running it: after
    /// `> ` (npm, pnpm, composer) or `$ ` (yarn, bun). npm's heading, `> name@version script`, is
    /// no command.
    fn of_script(text: &str) -> Option<Self> {
        let mut commands = text.lines().filter_map(|line| {
            let line = line
                .strip_prefix("> ")
                .or_else(|| line.strip_prefix("$ "))?;
            let heading = (line.split_whitespace().next()).is_some_and(|word| word.contains('@'));
            (!heading).then_some(line)
        });
        let command = commands.next()?;
        match commands.next() {
            // What a script calls in turn is not followed.
            None => Self::of_line(command, ""),
            Some(_) => None,
        }
    }

    /// A program's name without its folder and its Windows or script extension.
    fn name(program: &str) -> String {
        let name = program
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(program)
            .to_lowercase();
        for extension in [".exe", ".cmd", ".bat", ".mjs", ".cjs", ".js", ".phar"] {
            if let Some(name) = name.strip_suffix(extension) {
                return name.to_string();
            }
        }
        name
    }

    /// `output` without its terminal colours, each redrawn line on its own.
    fn plain(output: &str) -> String {
        let mut text = String::with_capacity(output.len());
        let mut chars = output.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\u{1b}' if chars.peek() == Some(&'[') => {
                    chars.next();
                    while chars.next().is_some_and(|c| !matches!(c, '@'..='~')) {}
                }
                '\r' => text.push('\n'),
                c => text.push(c),
            }
        }
        text
    }

    /// Whether any line counts a passed test, in any runner's words.
    fn counts_a_pass(text: &str) -> bool {
        text.lines().any(|line| {
            Self::counts(line).iter().any(|(n, word)| {
                *n > 0 && matches!(word.as_str(), "passed" | "passing" | "xpassed")
            })
        })
    }

    /// Each `<number> <word>` of a line: `3 skipped, 3 total` is `(3, skipped)` and `(3, total)`.
    fn counts(line: &str) -> Vec<(u64, String)> {
        let words: Vec<&str> = line
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '|' | '='))
            .filter(|word| !word.is_empty())
            .collect();
        words
            .windows(2)
            .filter_map(|pair| Some((pair[0].parse().ok()?, pair[1].trim_end_matches('.').into())))
            .collect()
    }

    /// The numbers after `label` in `text`: `Passed: 5` for `Passed:`.
    fn labelled(text: &str, label: &str) -> Vec<u64> {
        text.match_indices(label)
            .filter_map(|(at, _)| {
                let rest = text[at + label.len()..].trim_start_matches([' ', '\t']);
                let digits = rest
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(rest.len());
                rest[..digits].parse().ok()
            })
            .collect()
    }

    /// Whether a summary line counts only words of `idle`, and one of them at least.
    fn only(line: &str, idle: &[&str]) -> bool {
        let counts = Self::counts(line);
        !counts.is_empty() && (counts.iter()).all(|(_, word)| idle.contains(&word.as_str()))
    }

    fn says_none(self, text: &str) -> bool {
        let lines = || text.lines().map(str::trim).filter(|line| !line.is_empty());
        match self {
            Self::Cargo => {
                let results: Vec<_> = lines()
                    .filter_map(|line| line.strip_prefix("test result: "))
                    .collect();
                let none = |result: &&str| {
                    (Self::counts(result).iter())
                        .all(|(n, word)| *n == 0 || matches!(word.as_str(), "ignored" | "filtered"))
                };
                let begun = lines()
                    .filter(|line| line.starts_with("Running ") || line.starts_with("Doc-tests "))
                    .count();
                // A test program with a harness of its own prints no result line. It is seen by
                // its `Running` line, or in a quiet run by whatever it prints.
                let quiet = || {
                    lines().all(|line| {
                        line.starts_with("test result: ") || line.starts_with("running ")
                    })
                };
                !results.is_empty()
                    && results.iter().all(none)
                    && (begun == results.len() || (begun == 0 && quiet()))
            }
            Self::Node => {
                let summary = |name: &str| -> Vec<u64> {
                    lines()
                        .filter_map(|line| line.strip_prefix("# ").or(line.strip_prefix("ℹ ")))
                        .filter_map(|line| line.strip_prefix(name)?.trim().parse().ok())
                        .collect()
                };
                let passed = summary("pass ");
                !summary("tests ").is_empty()
                    && !passed.is_empty()
                    && passed.iter().all(|n| *n == 0)
            }
            Self::Vitest => lines().any(|line| {
                line.starts_with("No test files found, exiting with code 0")
                    || (line.strip_prefix("Tests "))
                        .is_some_and(|rest| Self::only(rest, &["skipped", "todo"]))
            }),
            Self::Jest => lines().any(|line| {
                line.starts_with("No tests found, exiting with code 0")
                    || (line.strip_prefix("Tests:"))
                        .is_some_and(|rest| Self::only(rest, &["skipped", "todo", "total"]))
            }),
            Self::Go => {
                let none = |line: &str| {
                    (line.starts_with('?') && line.ends_with("[no test files]"))
                        || (Self::go_package(line) && line.ends_with("[no tests to run]"))
                };
                lines().any(none) && !lines().any(|line| Self::go_package(line) && !none(line))
            }
            Self::Pytest => {
                // The last line: `=== 1 skipped in 0.03s ===`, or without the frame when quiet.
                let summary = lines()
                    .next_back()
                    .map(|line| line.trim_matches(['=', ' ']));
                summary
                    .and_then(|line| line.rsplit_once(" in "))
                    .is_some_and(|(counted, _)| {
                        let idle = ["skipped", "deselected"];
                        counted == "no tests ran"
                            || (Self::only(
                                counted,
                                &[&idle[..], &["warning", "warnings"]].concat(),
                            ) && (Self::counts(counted).iter())
                                .any(|(_, word)| idle.contains(&word.as_str())))
                    })
            }
            Self::Dotnet => {
                let passed: Vec<u64> = ["Passed:", "succeeded:"]
                    .iter()
                    .flat_map(|label| Self::labelled(text, label))
                    .collect();
                let told = text.contains("No test is available in ")
                    || text.contains("No test matches the given testcase filter");
                passed.iter().all(|n| *n == 0) && (told || !passed.is_empty())
            }
            Self::Dart => {
                // `00:01 +3 ~1: All tests passed!`: three passed, one skipped.
                let passed = lines().any(|line| {
                    line.split_whitespace().any(|word| {
                        (word.strip_prefix('+'))
                            .and_then(|n| n.trim_end_matches(':').parse::<u64>().ok())
                            .is_some_and(|n| n > 0)
                    })
                });
                !passed && (text.contains("All tests skipped.") || text.contains("No tests ran."))
            }
            Self::Phpunit => {
                let ran = lines().any(|line| line.starts_with("OK ("));
                let idle = lines().any(|line| {
                    let of = |label| Self::labelled(line, label).first().copied().unwrap_or(0);
                    let tests = of("Tests:");
                    line.starts_with("Tests:")
                        && tests > 0
                        && of("Skipped:") + of("Incomplete:") == tests
                });
                !ran && (idle || lines().any(|line| line.starts_with("No tests executed!")))
            }
        }
    }

    /// A package `go test` ended well: `ok example.com/a 0.3s`, with tabs between.
    fn go_package(line: &str) -> bool {
        line.split_whitespace().next() == Some("ok")
    }
}

#[cfg(test)]
mod tests {
    use super::Runner;

    fn none(run: &str, output: &str) -> bool {
        let run: Vec<String> = run.split(' ').map(str::to_string).collect();
        Runner::ran_nothing(&run, output, false)
    }

    /// Captured from cargo 1.94.
    const CARGO_FILTERED: &str =
        "    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running unittests src/lib.rs (target/debug/deps/empty-849d40775f371bad)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

   Doc-tests empty

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";

    #[test]
    fn cargo_whose_filter_matches_no_test_ran_none() {
        assert!(none("cargo test --offline no_such_test", CARGO_FILTERED));
        assert!(none("cargo +nightly t no_such_test", CARGO_FILTERED));
        assert!(none("cmd /c cargo test no_such_test", CARGO_FILTERED));
        let quiet: String = (CARGO_FILTERED.lines())
            .filter(|line| line.starts_with("test ") || line.starts_with("running"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert!(none("cargo test -q no_such_test", &quiet));
    }

    #[test]
    fn cargo_with_one_real_test_among_empty_programs_ran_it() {
        let output = CARGO_FILTERED.replacen("0 passed", "1 passed", 1);
        assert!(!none("cargo test", &output));
    }

    #[test]
    fn a_cargo_test_program_with_its_own_harness_is_not_called_nothing() {
        // Captured from cargo 1.94: `tests/own.rs` has `harness = false`.
        let output = "     Running unittests src/lib.rs (target/debug/deps/one-4185d9c2be1b1626)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s

     Running tests/own.rs (target/debug/deps/own-3aca8c41a9735e4b)
own harness ran 3 cases
";
        assert!(!none("cargo test", output));
        let quiet = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; \
                     0 measured; 0 filtered out; finished in 0.00s\n\nown harness ran 3 cases\n";
        assert!(!none("cargo test -q", quiet));
    }

    #[test]
    fn output_that_was_cut_says_nothing_of_what_ran_before() {
        let run = ["cargo".to_string(), "test".to_string()];
        assert!(!Runner::ran_nothing(&run, CARGO_FILTERED, true));
    }

    #[test]
    fn a_command_that_also_does_something_else_is_not_called_nothing() {
        assert!(!none("cargo clippy", CARGO_FILTERED));
        assert!(!none("make check", CARGO_FILTERED));
        let both = ["bash", "-c", "cargo clippy && cargo test none"].map(String::from);
        assert!(!Runner::ran_nothing(&both, CARGO_FILTERED, false));
        let one = ["bash", "-c", "RUST_LOG=off cargo test none"].map(String::from);
        assert!(Runner::ran_nothing(&one, CARGO_FILTERED, false));
    }

    /// Captured from node 24: `tests`, `pass`, `skipped` and `todo` of its summary.
    fn node(mark: &str, [tests, pass, skipped, todo]: [u32; 4]) -> String {
        format!(
            "{mark} tests {tests}\n{mark} suites 0\n{mark} pass {pass}\n{mark} fail 0\n\
             {mark} cancelled 0\n{mark} skipped {skipped}\n{mark} todo {todo}\n\
             {mark} duration_ms 6.1262\n"
        )
    }

    #[test]
    fn node_with_no_test_file_or_only_skipped_tests_ran_none() {
        for mark in ["ℹ", "#"] {
            assert!(none("node --test", &node(mark, [0, 0, 0, 0])));
            assert!(none("node --test a.test.js", &node(mark, [2, 0, 1, 1])));
            assert!(!none("node --test a.test.js", &node(mark, [2, 1, 1, 0])));
        }
        let colored = "\u{1b}[34mℹ tests 0\u{1b}[39m\n\u{1b}[34mℹ pass 0\u{1b}[39m\n";
        assert!(none("node --import tsx --test", colored));
    }

    /// Captured from vitest 5.0, its colours off.
    fn vitest(files: &str, tests: &str) -> String {
        format!(
            "\n RUN  v5.0.1 /project\n\n\n Test Files  {files}\n      Tests  {tests}\n   \
             Start at  06:28:52\n   Duration  140ms (import 53%, transform 34%, worker 12%)\n"
        )
    }

    #[test]
    fn vitest_with_no_file_or_only_skipped_tests_ran_none() {
        let no_file = "\n RUN  v5.0.1 /project\n\nNo test files found, exiting with code 0\n\n\
                       filter: zzz\ninclude: **/*.{test,spec}.?(c|m)[jt]s?(x)\n";
        assert!(none("npx vitest run zzz --passWithNoTests", no_file));
        let skipped = vitest("1 skipped (1)", "1 skipped | 1 todo (2)");
        assert!(none("vitest run -t zzz", &skipped));
        assert!(none("node node_modules/vitest/vitest.mjs run", &skipped));
        let some = vitest(
            "1 passed | 1 skipped (2)",
            "1 passed | 1 skipped | 1 todo (3)",
        );
        assert!(!none("npx vitest run", &some));
    }

    #[test]
    fn a_package_script_is_known_by_the_one_command_it_echoes() {
        let summary = vitest("1 skipped (1)", "1 skipped (1)");
        let script = |line: &str| format!("\n> shop@1.0.0 test\n> {line}\n{summary}");
        assert!(none("npm test", &script("vitest run")));
        assert!(none(
            "npm test",
            &script("node ../scripts/elon-scratch.cjs web-test")
        ));
        assert!(!none(
            "npm test",
            &script("node ../scripts/elon-scratch.cjs web-build")
        ));
        assert!(none("cmd /c npm test", &script("vitest run")));
        assert!(!none("npm test", &script("tsc --noEmit && vitest run")));
        assert!(!none("npm test", &summary), "nothing says what ran");
    }

    #[test]
    fn pytest_that_only_skipped_ran_none() {
        // Captured from pytest 9.0. It ends with an error by itself when it finds no test.
        let ended = |line: &str| format!("collected 2 items\n\ntest_a.py s    [100%]\n\n{line}\n");
        let run = "python -m pytest test_a.py";
        assert!(none(run, &ended("===== 1 skipped in 0.03s =====")));
        assert!(none("uv run pytest -q", &ended("1 skipped in 0.00s")));
        assert!(none(run, &ended("===== no tests ran in 0.00s =====")));
        assert!(!none(
            run,
            &ended("===== 1 passed, 1 skipped in 0.01s =====")
        ));
        assert!(!none(run, &ended("===== 1 xfailed in 0.01s =====")));
    }

    // The runners below are not on the machine these were written on: each text is what the
    // tool's documentation or source prints, not a capture.

    #[test]
    fn jest_as_documented() {
        let run = "npx jest --passWithNoTests";
        assert!(none(run, "No tests found, exiting with code 0\n"));
        let summary = |tests: &str| {
            format!("Test Suites: 1 skipped, 0 of 1 total\nTests:       {tests}\nTime:  0.3 s\n")
        };
        assert!(none(run, &summary("3 skipped, 3 total")));
        assert!(!none(run, &summary("2 skipped, 1 passed, 3 total")));
    }

    #[test]
    fn go_as_documented() {
        let run = "go test ./...";
        assert!(none(run, "?   \texample.com/shop\t[no test files]\n"));
        assert!(none(
            run,
            "testing: warning: no tests to run\nPASS\nok  \texample.com/shop\t0.002s [no \
                tests to run]\n"
        ));
        assert!(!none(
            run,
            "?   \texample.com/shop\t[no test files]\nok  \texample.com/shop/cart\t(cached)\n"
        ));
        assert!(!none("go vet ./...", ""));
    }

    #[test]
    fn dotnet_as_documented() {
        let run = "dotnet test";
        assert!(none(
            run,
            "No test matches the given testcase filter `Name=zzz` in /shop/bin/Shop.Tests.dll\n"
        ));
        assert!(none(
            run,
            "Skipped! - Failed:     0, Passed:     0, Skipped:     3, Total:     3, \
                Duration: 9 ms\n"
        ));
        assert!(!none(
            run,
            "No test is available in /shop/bin/Empty.dll.\n\
             Passed!  - Failed:     0, Passed:     5, Skipped:     0, Total:     5\n"
        ));
        assert!(!none("dotnet build", "Build succeeded.\n"));
    }

    #[test]
    fn flutter_as_documented() {
        assert!(none("flutter test", "00:01 +0 ~2: All tests skipped.\n"));
        assert!(!none("flutter test", "00:02 +5 ~1: All tests passed!\n"));
    }

    #[test]
    fn phpunit_as_documented() {
        let run = "php vendor/bin/phpunit";
        assert!(none(run, "PHPUnit 11.0.0\n\nNo tests executed!\n"));
        assert!(none(
            run,
            "OK, but some tests were skipped!\nTests: 3, Assertions: 0, Skipped: 3.\n"
        ));
        assert!(!none(run, "OK (5 tests, 10 assertions)\n"));
        assert!(!none(
            run,
            "OK, but some tests were skipped!\nTests: 3, Assertions: 4, Skipped: 1.\n"
        ));
    }
}
