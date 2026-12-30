use core_design::{DesignError, MockupFileInput, MockupSummary, SaveMockup};

fn save(files: &[(&str, &str)]) -> Result<(String, MockupSummary, Vec<String>), DesignError> {
    let workspace = tempfile::tempdir().unwrap();
    SaveMockup {
        screen: "E1".into(),
        files: files
            .iter()
            .map(|&(path, content)| MockupFileInput {
                path: path.into(),
                content: content.into(),
                encoding: None,
            })
            .collect(),
        ..SaveMockup::default()
    }
    .preview_for_test(workspace.path())
}

#[test]
fn a_page_that_could_only_show_blank_is_refused_with_the_fix() {
    for (page, fix) in [
        (
            r#"<script src="https://cdn.example/app.js"></script>"#,
            "no network",
        ),
        (
            r#"<script type="module" src="/src/main.tsx"></script>"#,
            "base: './'",
        ),
        (
            r#"<script type="module" src="src/main.tsx"></script>"#,
            "Build it",
        ),
        (r#"<link rel="stylesheet" href="missing.css">"#, "absent"),
        (r#"<base href="https://example.invalid/">"#, "<base>"),
    ] {
        let refused = save(&[("index.html", page), ("src/main.tsx", "source")]).unwrap_err();
        assert!(refused.to_string().contains(fix), "{refused}");
    }
    let refused = save(&[("screen.dart", "class Demo {}")]).unwrap_err();
    assert!(refused.to_string().contains("index.html"), "{refused}");
}

#[test]
fn what_the_preview_only_misses_is_a_warning() {
    let (_, _, warnings) = save(&[
        (
            "index.html",
            r##"<a href="next.html">Next</a><a href="#top">Top</a><img src="data:x">"##,
        ),
        (
            "css/main.css",
            "@import 'https://fonts.example/a.css'; main { background: url(cover.png) }",
        ),
    ])
    .unwrap();
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("css/cover.png")));
    assert!(warnings.iter().any(|w| w.contains("next.html")));
}

#[test]
fn the_source_the_preview_never_loads_is_not_warned_about() {
    let css = "@import \"tailwindcss\";";
    let page = ("index.html", "<main>a</main>");
    let (_, _, warnings) = save(&[page, ("source/index.css", css)]).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let (_, _, warnings) = save(&[page, ("css/main.css", css)]).unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn a_page_starts_with_its_storage_and_keeps_its_doctype_first() {
    for (page, start) in [
        (
            "<!DOCTYPE html><html><head><title>a</title>",
            "<!DOCTYPE html><html><head><script>",
        ),
        (
            "<!doctype html><header>a</header>",
            "<!doctype html><script>",
        ),
        ("<main>a</main>", "<!doctype html><script>"),
    ] {
        let (served, _, _) = save(&[("index.html", page)]).unwrap();
        assert!(served.starts_with(start), "{served}");
    }
}

#[test]
fn the_summary_carries_the_design_tokens_the_words_and_the_links() {
    let css = "@layer theme{:root,:host{--color-brand:oklch(.6 .2 250);--tw-ring:0}}\
        :root{--radius:.5rem}.dark{--color-brand:#fff}.card{--inner:1px}\
        @media (prefers-color-scheme:dark){:root{--radius:1rem}}";
    let (_, summary, _) = save(&[
        (
            "index.html",
            "<title>Sign in</title><style>:root{--gap:4px}</style><h1>Welcome</h1>\
             <script>let hidden=1</script><a data-screen='E7'>Go</a>",
        ),
        (
            "app.js",
            r#"jsx("button",{"data-screen":"E12",children:"x"})"#,
        ),
        ("main.css", css),
    ])
    .unwrap();
    let tokens: Vec<_> = summary
        .tokens
        .iter()
        .map(|t| (t.name.as_str(), t.value.as_str(), t.dark))
        .collect();
    assert_eq!(
        tokens,
        [
            ("--gap", "4px", false),
            ("--color-brand", "oklch(.6 .2 250)", false),
            ("--radius", ".5rem", false),
            ("--color-brand", "#fff", true),
            ("--radius", "1rem", true),
        ]
    );
    assert_eq!(summary.pages[0].title, "Sign in");
    assert_eq!(summary.pages[0].text, "Welcome Go");
    assert_eq!(summary.opens, ["E12", "E7"]);
}

#[test]
fn a_vector_export_stands_alone_and_a_broken_one_is_refused() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><circle r="4"/></svg>"#;
    let (served, _, _) = save(&[("chart.py", "print(1)"), ("chart.svg", svg)]).unwrap();
    assert!(served.contains("<img src=\"chart.svg\""));
    for body in ["", "<html/>", "<svg><path></svg>", "<svg/>"] {
        let refused = save(&[("router.svg", body)]).unwrap_err();
        assert!(refused.to_string().contains("router.svg"), "{refused}");
    }
}
