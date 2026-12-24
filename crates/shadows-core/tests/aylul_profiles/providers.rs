//! AYLUL providers behavior.
use super::*;

#[tokio::test]
async fn provider_slug_rules() {
    let w = world().await;
    for (i, name, expected) in [
        (0, "مزود", "provider"),
        (1, "مزود", "provider-2"),
        (2, "123", "provider-123"),
        (3, "Work", "work"),
    ] {
        assert_eq!(
            w.app
                .providers()
                .create_provider(format!("p{i}"), provider(name), None)
                .await
                .unwrap()
                .slug,
            expected
        );
    }
    let p = w
        .app
        .providers()
        .create_provider("long".into(), provider(&"a".repeat(40)), None)
        .await
        .unwrap();
    assert_eq!(p.slug, "a".repeat(29));

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn invalid_provider_input_is_refused() {
    let w = world().await;
    for models in [
        vec![],
        vec!["m".into(); 21],
        vec!["a".into(), "a".into()],
        vec!["a b".into()],
        vec!["default".into()],
    ] {
        let mut input = provider("Bad");
        input.models = models
            .into_iter()
            .map(|id| shadows_core::ProviderModelInput {
                id,
                context_window: None,
            })
            .collect();
        assert!(
            w.app
                .providers()
                .create_provider(uuid::Uuid::new_v4().to_string(), input, None)
                .await
                .is_err()
        );
    }
    for url in [
        "http://example.com",
        "https://",
        "file:///tmp/model",
        "https://u:p@host",
    ] {
        let mut input = provider("Bad");
        input.base_url = Some(url.into());
        assert!(
            w.app
                .providers()
                .create_provider(uuid::Uuid::new_v4().to_string(), input, None)
                .await
                .is_err()
        );
    }
    for size in [999, 10_000_001] {
        let mut input = provider("Bad");
        input.models[0].context_window = Some(size);
        assert!(
            w.app
                .providers()
                .create_provider(uuid::Uuid::new_v4().to_string(), input, None)
                .await
                .is_err()
        );
    }
    let mut input = provider("Local");
    input.base_url = Some("http://localhost:8000".into());
    assert!(
        w.app
            .providers()
            .create_provider("local".into(), input, None)
            .await
            .is_ok()
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn preset_supplies_url_and_name() {
    let w = world().await;
    let input = serde_json::from_value(serde_json::json!({
        "preset": "minimax", "models": [{"id":"model-a"}]
    }))
    .unwrap();
    let p = w
        .app
        .providers()
        .create_provider("preset".into(), input, None)
        .await
        .unwrap();
    assert_eq!(p.name, "MiniMax");
    assert_eq!(p.base_url, "https://api.minimax.io/anthropic");

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

async fn refused(value: serde_json::Value) {
    let w = world().await;
    let input = serde_json::from_value(value).unwrap();
    assert!(matches!(
        w.app
            .providers()
            .create_provider("bad".into(), input, None)
            .await,
        Err(shadows_core::ProvidersError::InvalidProfile(_)
            | shadows_core::ProvidersError::InvalidField { .. })
    ));
    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn custom_requires_name_and_url() {
    for v in [
        serde_json::json!({"models":[{"id":"m"}]}),
        serde_json::json!({"name":"Custom","models":[{"id":"m"}]}),
        serde_json::json!({"base_url":"https://example.test","models":[{"id":"m"}]}),
    ] {
        refused(v).await;
    }
}

#[tokio::test]
async fn label_is_trimmed_and_empty_is_null() {
    let w = world().await;
    for (i, label, expected) in [(0, "  Work  ", Some("Work")), (1, "  ", None)] {
        let input = serde_json::from_value(serde_json::json!({
            "preset":"minimax","models":[{"id":"m"}],"label":label}))
        .unwrap();
        let p = w
            .app
            .providers()
            .create_provider(format!("p{i}"), input, None)
            .await
            .unwrap();
        assert_eq!(p.label.as_deref(), expected);
    }
    for label in ["x".repeat(65), "bad\nlabel".into()] {
        refused(serde_json::json!({"preset":"minimax","models":[{"id":"m"}],"label":label})).await;
    }

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn model_window_defaults_and_is_bounded() {
    let w = world().await;
    for (i, size) in [None, Some(1000), Some(10_000_000)].into_iter().enumerate() {
        let input = serde_json::from_value(serde_json::json!({
            "preset":"minimax", "models":[{"id":"m", "context_window":size}]
        }))
        .unwrap();
        let p = w
            .app
            .providers()
            .create_provider(format!("w{i}"), input, None)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(p).unwrap()["models"][0]["context_window"],
            size.unwrap_or(200_000)
        );
    }
    for size in [999, 10_000_001] {
        refused(serde_json::json!({"preset":"minimax",
            "models":[{"id":"m","context_window":size}]}))
        .await;
    }

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn test_is_a_reserved_provider_slug() {
    let w = world().await;
    for (command, name, expected) in [
        ("first", "Test", "test-2"),
        ("second", " TEST ", "test-3"),
        ("third", "test---", "test-4"),
        ("occupied", "Test-2", "test-2-2"),
    ] {
        let p = w
            .app
            .providers()
            .create_provider(command.into(), provider(name), None)
            .await
            .unwrap();
        assert_eq!(p.slug, expected);
    }
    let replay = w
        .app
        .providers()
        .create_provider("first".into(), provider("Test"), None)
        .await
        .unwrap();
    assert_eq!(replay.slug, "test-2");
    let renamed = w
        .app
        .agents()
        .update_provider("rename".into(), "test-2", provider("Renamed"), None)
        .await
        .unwrap();
    assert_eq!(renamed.slug, "test-2");
    let mut a = agent("Test");
    a.provider = "test-2".into();
    assert_eq!(
        w.app
            .agents()
            .create_agent("agent".into(), a)
            .await
            .unwrap()
            .slug,
        "test"
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn existing_test_provider_keeps_its_identity() {
    let w = world().await;
    let p = w
        .app
        .providers()
        .create_provider("p".into(), provider("Legacy"), None)
        .await
        .unwrap();
    sqlx::query("UPDATE aylul_provider SET slug='test' WHERE slug=?")
        .bind(p.slug)
        .execute(w.storage.reader())
        .await
        .unwrap();
    let p = w
        .app
        .agents()
        .update_provider("u".into(), "test", provider("Renamed"), None)
        .await
        .unwrap();
    assert_eq!(p.slug, "test");
    assert_eq!(
        w.app.providers().provider("test").await.unwrap().name,
        "Renamed"
    );
    w.app
        .agents()
        .delete_provider("d".into(), "test")
        .await
        .unwrap();

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
