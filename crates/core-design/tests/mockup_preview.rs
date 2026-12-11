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
        screen: core_threads::DesignScreenRef { id: "E1".into(), revision: 1 },
        expected_revision: 0,
        files: vec![
            MockupFileInput {
                path: "index.html".into(),
                encoding: "utf8".into(),
                content: r#"<link rel="stylesheet" href="main.css"><main data-mockup-region="login"><h1>Login</h1><script>document.title='bad'</script></main>"#.into(),
            },
            MockupFileInput {
                path: "main.css".into(),
                encoding: "utf8".into(),
                content: "h1 { color: #145c9e }".into(),
            },
        ],
        regions: vec![MockupRegion {
            id: "login".into(), label: "Login".into(), page: "index.html".into(),
        }],
    };
    assert!(input.preview_for_test().is_err());
    let mut valid = input;
    valid.files[0].content = r#"<link rel="stylesheet" href="main.css"><main data-mockup-region="login"><h1>Login</h1></main>"#.into();
    let preview = valid.preview_for_test().unwrap();
    assert!(preview.contains("h1 { color: #145c9e }"));
    assert!(preview.contains("<h1>Login</h1>"));
    assert!(!preview.contains("href="));
    valid.files[0].path = "../index.html".into();
    assert!(valid.preview_for_test().is_err());
}
