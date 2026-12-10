use core_design::{MockupFileInput, MockupRegion, SaveMockup};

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
