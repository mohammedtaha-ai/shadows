use core_design::{MockupFileInput, MockupRegion, SaveMockup};

const PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

#[test]
fn css_backgrounds_resolve_against_their_source_file() {
    let file = |path: &str, encoding: &str, content: &str| MockupFileInput {
        path: path.into(),
        encoding: encoding.into(),
        content: content.into(),
    };
    let mut input = SaveMockup {
        screen: core_threads::DesignScreenRef {
            id: "E1".into(),
            revision: 1,
        },
        expected_revision: 0,
        files: vec![
            file(
                "index.html",
                "utf8",
                concat!(
                    r#"<link rel="stylesheet" href="css/main.css">"#,
                    r#"<style>aside { background-image: url(css/cover.png) }</style>"#,
                    r#"<main style="background-image: url(css/cover.png)">Login</main>"#,
                ),
            ),
            file(
                "css/main.css",
                "utf8",
                r#"main { background-image: URL("cover.png") }"#,
            ),
            file("css/cover.png", "base64", PNG),
        ],
        regions: vec![],
    };
    let preview = input.preview_for_test().unwrap();
    assert_eq!(
        preview
            .matches(&format!("data:image/png;base64,{PNG}"))
            .count(),
        3
    );
    for (name, header) in [
        ("cover.png", "iVBORw0KGgo="),
        ("cover.jpg", "/9j/"),
        ("cover.webp", "UklGRgAAAABXRUJQ"),
    ] {
        input.files.push(file(name, "base64", header));
        assert!(
            input.preview_for_test().is_err(),
            "{name} header is not an image"
        );
        input.files.pop();
    }
    input.files[1].content = "main { background-image: url(missing.png) }".into();
    assert!(
        input
            .preview_for_test()
            .unwrap_err()
            .to_string()
            .contains("css/missing.png")
    );
}

#[test]
fn portable_preview_inlines_styles_and_keeps_external_effects_out() {
    let input = SaveMockup {
        screen: core_threads::DesignScreenRef {
            id: "E1".into(),
            revision: 1,
        },
        expected_revision: 0,
        files: vec![
            MockupFileInput {
                path: "index.html".into(),
                encoding: "utf8".into(),
                content: concat!(
                    r#"<link rel="stylesheet" href="main.css">"#,
                    r#"<main data-mockup-region="login"><h1>Login</h1>"#,
                    r#"<iframe src="https://example.invalid"></iframe></main>"#,
                )
                .into(),
            },
            MockupFileInput {
                path: "main.css".into(),
                encoding: "utf8".into(),
                content: "h1 { color: #145c9e }".into(),
            },
        ],
        regions: vec![MockupRegion {
            id: "login".into(),
            label: "Login".into(),
            page: "index.html".into(),
        }],
    };
    assert!(input.preview_for_test().is_err());
    let mut valid = input;
    valid.files[0].content = concat!(
        r#"<link rel="stylesheet" href="main.css">"#,
        r#"<main data-mockup-region="login"><h1>Login</h1></main>"#,
    )
    .into();
    let preview = valid.preview_for_test().unwrap();
    assert!(preview.contains("h1 { color: #145c9e }"));
    assert!(preview.contains("<h1>Login</h1>"));
    assert!(!preview.contains("href="));
    valid.files[0].path = "../index.html".into();
    assert!(valid.preview_for_test().is_err());
}

fn draft(files: &[(&str, &str)]) -> SaveMockup {
    SaveMockup {
        screen: core_threads::DesignScreenRef {
            id: "E1".into(),
            revision: 1,
        },
        expected_revision: 0,
        files: files
            .iter()
            .map(|&(path, content)| MockupFileInput {
                path: path.into(),
                encoding: "utf8".into(),
                content: content.into(),
            })
            .collect(),
        regions: vec![],
    }
}

#[test]
fn forms_vectors_and_local_scripts_survive_preview_with_source_files() {
    let page = r##"<form action="/submit" onsubmit="return false"><input>
        <button formaction="/other" onclick="toggle()">راوتر</button></form>
        <svg viewBox="0 0 40 40"><defs><path id="port" d="M1 2h8"/></defs>
        <use href="#port" style="fill:url(#ink)"/></svg>
        <img src="router.svg"><script>let count=0</script>
        <script defer src="js/app.js"></script>"##;
    let preview = draft(&[
        ("index.html", page),
        ("add-error.html", page),
        (
            "router.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg"><circle r="4"/></svg>"#,
        ),
        ("js/app.js", "function toggle(){count++}"),
        ("src/Screen.dart", "class Screen {}"),
        ("src/Router.tsx", "export default () => <div />"),
    ])
    .preview_for_test()
    .unwrap();
    for expected in [
        "<form",
        "راوتر",
        "onclick=",
        "href=\"#port\"",
        "url(#ink)",
        "data:image/svg+xml;base64,",
        "let count=0",
        "data:text/javascript;base64,",
    ] {
        assert!(preview.contains(expected), "{expected}: {preview}");
    }
    assert!(!preview.contains("action="));
    assert!(!preview.contains("class Screen"));
}

#[test]
fn external_content_and_uncompiled_script_sources_are_refused_with_context() {
    for (page, reason) in [
        (
            r#"<script src="https://example.invalid/app.js"></script>"#,
            "app.js",
        ),
        (r#"<script src="app.tsx"></script>"#, "app.tsx"),
        (r#"<script src="../app.js"></script>"#, "inside"),
        (r#"<iframe></iframe>"#, "iframe"),
        (r#"<object></object>"#, "object"),
        (r#"<meta http-equiv="refresh" content="1">"#, "metadata"),
    ] {
        let err = draft(&[
            ("index.html", "<main/>"),
            ("add-error.html", page),
            ("app.tsx", "source"),
        ])
        .preview_for_test()
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("add-error.html") && err.contains(reason),
            "{err}"
        );
    }
}

#[test]
fn a_vector_export_can_accompany_any_language_without_handwritten_html() {
    let preview = draft(&[
        ("chart.py", "print('source only')"),
        (
            "chart.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="4" height="5"/></svg>"#,
        ),
    ])
    .preview_for_test()
    .unwrap();
    assert!(preview.contains("data:image/svg+xml;base64,"));
    assert!(!preview.contains("print("));
}

#[test]
fn reject_broken_exports_and_source_only_bundles() {
    for body in [
        "",
        "<html/>",
        "<svg><path></svg>",
        "<svg/>",
        r#"<svg xmlns="http://www.w3.org/2000/svg">"#,
    ] {
        let err = draft(&[("router.svg", body)])
            .preview_for_test()
            .unwrap_err();
        assert!(err.to_string().contains("router.svg"), "{err}");
    }
    assert!(
        draft(&[("screen.dart", "class Demo {}")])
            .preview_for_test()
            .unwrap_err()
            .to_string()
            .contains("index.html")
    );
}
