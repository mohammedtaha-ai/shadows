use std::sync::Arc;

use core_db::{CommandContext, Storage, StorageError};
use core_providers::{ProviderInput, ProviderModelInput, Providers, ProvidersError};
use core_secrets::{SecretKey, Secrets, SecretsError};

const KEY: &str = "synthetic-provider-key";

async fn fixture() -> (tempfile::TempDir, Arc<Storage>, Arc<Providers>) {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(
        Storage::open(&directory.path().join("provider.sqlite"))
            .await
            .unwrap(),
    );
    let secrets = Secrets::new(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
    let providers = Providers::new(storage.clone(), secrets);
    (directory, storage, providers)
}

fn input(name: &str) -> ProviderInput {
    ProviderInput {
        name: Some(name.to_owned()),
        base_url: Some("https://example.test/v1".to_owned()),
        preset: None,
        label: None,
        models: vec![ProviderModelInput {
            id: "fixture-model".to_owned(),
            context_window: None,
        }],
    }
}

#[tokio::test]
async fn public_configuration_replays_and_keeps_keys_out_of_metadata() {
    let (_directory, _storage, providers) = fixture().await;
    let first = providers
        .create_provider("create".into(), input("Fixture"), None)
        .await
        .unwrap();
    assert_eq!(first.models[0].context_window, 200_000);
    assert!(!first.key_set);
    providers
        .set_key("set-key".into(), &first.slug, "synthetic-provider-key")
        .await
        .unwrap();
    let replay = providers
        .create_provider("create".into(), input("Fixture"), None)
        .await
        .unwrap();
    assert_eq!(replay.slug, first.slug);
    assert!(replay.key_set);
    assert!(
        !serde_json::to_string(&replay)
            .unwrap()
            .contains("synthetic-provider-key")
    );
    assert_eq!(providers.providers().await.unwrap().len(), 1);
    assert!(matches!(
        providers
            .create_provider("create".into(), input("Other"), None)
            .await,
        Err(ProvidersError::Storage(StorageError::CommandConflict))
    ));
    providers
        .remove_key("remove-key".into(), &first.slug)
        .await
        .unwrap();
    assert!(!providers.provider(&first.slug).await.unwrap().key_set);

    _storage.close().await.unwrap();
}

#[tokio::test]
async fn invalid_configuration_writes_no_provider_or_command() {
    let (_directory, storage, providers) = fixture().await;
    let mut invalid = input("Fixture");
    invalid.base_url = Some("http://example.test".to_owned());
    assert!(matches!(
        providers
            .create_provider("invalid".into(), invalid, Some(KEY.into()))
            .await,
        Err(ProvidersError::InvalidField { .. })
    ));
    let too_long = "x".repeat(32769);
    assert!(matches!(
        providers
            .create_provider("key".into(), input("Fixture"), Some(too_long))
            .await,
        Err(ProvidersError::Secrets(SecretsError::ValueInvalid(_)))
    ));
    let without_master_key = Providers::new(storage.clone(), Secrets::new(storage.clone(), None));
    assert!(matches!(
        without_master_key
            .create_provider("locked".into(), input("Fixture"), Some(KEY.into()))
            .await,
        Err(ProvidersError::Secrets(SecretsError::Unavailable))
    ));
    assert!(providers.providers().await.unwrap().is_empty());
    let commands: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM command_record")
        .fetch_one(storage.reader())
        .await
        .unwrap();
    assert_eq!(commands, 0);

    storage.close().await.unwrap();
}

#[tokio::test]
async fn one_command_creates_a_provider_with_its_key() {
    let (directory, storage, providers) = fixture().await;
    // The key is sealed for the slug chosen inside the write, not for the name's first one.
    providers
        .create_provider("taken".into(), input("Fixture"), None)
        .await
        .unwrap();
    for _ in 0..2 {
        let created = providers
            .create_provider("create".into(), input("Fixture"), Some(KEY.into()))
            .await
            .unwrap();
        assert_eq!(created.slug, "fixture-2");
        assert!(created.key_set);
        assert!(!serde_json::to_string(&created).unwrap().contains(KEY));
    }
    let (_, key) = providers.provider_with_key("fixture-2").await.unwrap();
    assert!(key.as_deref() == Some(KEY));
    for other in [Some("synthetic-other-key".to_owned()), None] {
        assert!(matches!(
            providers
                .create_provider("create".into(), input("Fixture"), other)
                .await,
            Err(ProvidersError::Storage(StorageError::CommandConflict))
        ));
    }
    assert_eq!(providers.providers().await.unwrap().len(), 2);

    storage.close().await.unwrap();
    for file in std::fs::read_dir(directory.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(KEY.len()).any(|part| part == KEY.as_bytes()));
    }
}

/// A creation recorded before saves carried a key replays after the update.
#[tokio::test]
async fn a_save_without_a_key_keeps_its_fingerprint() {
    let (_directory, storage, providers) = fixture().await;
    providers
        .create_provider("create".into(), input("Fixture"), None)
        .await
        .unwrap();
    let recorded: String = sqlx::query_scalar("SELECT request_fingerprint FROM command_record")
        .fetch_one(storage.reader())
        .await
        .unwrap();
    let request = serde_json::json!({
        "name": "Fixture",
        "base_url": "https://example.test/v1",
        "preset": null,
        "label": null,
        "models": [{"id": "fixture-model", "context_window": 200_000}],
    });
    assert_eq!(
        recorded,
        CommandContext::fingerprint("provider.create", &request)
    );

    storage.close().await.unwrap();
}

/// Reads run while saves replace the address and the key together.
#[tokio::test]
async fn an_address_is_read_with_its_own_key() {
    let (_directory, storage, providers) = fixture().await;
    let at = |host: &str| {
        let mut input = input("Fixture");
        input.base_url = Some(format!("https://{host}.test"));
        providers.validated(input).unwrap()
    };
    let key = |url: &str| Some(format!("synthetic-key-of-{url}"));
    providers
        .create_provider("create".into(), at("one"), key("https://one.test"))
        .await
        .unwrap();
    let saves = async {
        for turn in 0..60 {
            let host = if turn % 2 == 0 { "two" } else { "one" };
            let input = at(host);
            let key = providers
                .checked_key(key(input.base_url.as_deref().unwrap()))
                .unwrap();
            let owner = providers.clone();
            storage
                .write_txn_as::<_, _, ProvidersError>(move |conn| {
                    Box::pin(
                        async move { owner.update_in(conn, "fixture", &input, key.as_ref()).await },
                    )
                })
                .await
                .unwrap();
        }
    };
    let reads = async {
        loop {
            let (provider, read) = providers.provider_with_key("fixture").await.unwrap();
            assert!(
                read == key(&provider.base_url),
                "{} was read with another key",
                provider.base_url
            );
        }
    };
    tokio::select! {
        () = saves => {}
        () = reads => {}
    }

    storage.close().await.unwrap();
}

#[tokio::test]
async fn field_refusals_name_the_first_rule() {
    let (_directory, storage, providers) = fixture().await;
    let custom = |extra: serde_json::Value| {
        let mut value = serde_json::json!({
            "name": "x",
            "base_url": "https://example.test",
            "models": [{"id": "m"}],
        });
        for (key, field) in extra.as_object().unwrap() {
            value[key] = field.clone();
        }
        value
    };
    let id_rule = "Model ids must be 1 to 128 printable characters with no spaces.";
    let cases = [
        (
            custom(serde_json::json!({"name": ""})),
            "name",
            "Name must be 1 to 256 bytes.",
        ),
        (
            custom(serde_json::json!({"base_url": "http://example.test"})),
            "base_url",
            "Base URL must use HTTPS or loopback HTTP, with a host, \
             no credentials, and no invalid authority or whitespace.",
        ),
        (
            custom(serde_json::json!({"label": "x".repeat(65)})),
            "label",
            "Label must be at most 64 characters.",
        ),
        (
            custom(serde_json::json!({"label": "a\nb"})),
            "label",
            "Label must not contain control characters.",
        ),
        (
            custom(serde_json::json!({"models": []})),
            "models",
            "Models must be 1 to 20 ids.",
        ),
        (
            custom(serde_json::json!({"models": [{"id": "bad id"}]})),
            "models[0].id",
            id_rule,
        ),
        (
            custom(serde_json::json!({"models": [{"id": "a\u{feff}b"}]})),
            "models[0].id",
            id_rule,
        ),
        (
            custom(serde_json::json!({"models": [{"id": "default"}]})),
            "models[0].id",
            "default is reserved.",
        ),
        (
            custom(serde_json::json!({"models": [{"id": "m"}, {"id": "m"}]})),
            "models[1].id",
            "Each model is listed once.",
        ),
        (
            custom(serde_json::json!({
                "models": [{"id": "m"}, {"id": "n", "context_window": 999}],
            })),
            "models[1].context_window",
            "Context window must be from 1000 to 10000000.",
        ),
        (
            serde_json::json!({"preset": "minimax", "name": "other", "models": [{"id": "m"}]}),
            "name",
            "Name must match the preset.",
        ),
        (
            serde_json::json!({
                "preset": "minimax",
                "base_url": "https://other.test",
                "models": [{"id": "m"}],
            }),
            "base_url",
            "Base URL must match the preset.",
        ),
    ];
    for (value, expected_field, expected_message) in cases {
        let error = providers
            .validated(serde_json::from_value(value).unwrap())
            .unwrap_err();
        let ProvidersError::InvalidField { field, message } = error else {
            panic!("expected a field refusal for {expected_field}");
        };
        assert_eq!(
            (field.as_str(), message.as_str()),
            (expected_field, expected_message)
        );
    }
    storage.close().await.unwrap();
}
