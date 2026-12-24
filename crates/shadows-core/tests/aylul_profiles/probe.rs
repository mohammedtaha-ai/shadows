//! Provider probes use a bounded synthetic HTTP peer, never a real key.
use super::*;
use shadows_core::{ProviderTest, ProviderTestOutcome, SavedProviderTest};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn peer(
    status: u16,
    body: String,
    headers: &str,
) -> (String, tokio::task::JoinHandle<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let headers = headers.to_owned();
    let handle = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        loop {
            let mut buf = [0; 1024];
            let n = socket.read(&mut buf).await.unwrap();
            request.extend_from_slice(&buf[..n]);
            if n == 0 || request.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        let answer = format!(
            "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\n\
            Connection: close\r\n{headers}\r\n{body}",
            body.len()
        );
        let _ = socket.write_all(answer.as_bytes()).await;
        String::from_utf8(request).unwrap()
    });
    (url, handle)
}

fn input(url: String) -> ProviderTest {
    ProviderTest {
        preset: None,
        base_url: Some(url),
        api_key: "test-key-not-real".into(),
    }
}

async fn outcome(status: u16, body: &str) -> ProviderTestOutcome {
    let w = world().await;
    let (url, handle) = peer(status, body.into(), "").await;
    let result = w.app.providers().test_provider(input(url)).await.unwrap();
    handle.await.unwrap();
    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
    result
}

#[tokio::test]
async fn tested_key_is_not_stored_or_echoed() {
    let w = world().await;
    let mut writes = testing::DatabaseWrites::observe(&w.storage).await.unwrap();
    let before = writes.version().await.unwrap();
    let (url, handle) = peer(400, "test-key-not-real".into(), "").await;
    let request = input(url);
    assert!(!format!("{request:?}").contains("test-key-not-real"));
    let result = w.app.providers().test_provider(request).await.unwrap();
    handle.await.unwrap();
    assert!(
        !serde_json::to_string(&result)
            .unwrap()
            .contains("test-key-not-real")
    );
    assert!(w.app.providers().providers().await.unwrap().is_empty());
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM secret_env")
        .fetch_one(w.storage.reader())
        .await
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(writes.version().await.unwrap(), before);
    let echoed = outcome(200, r#"{"data":[{"id":"test-key-not-real"}]}"#).await;
    assert!(!echoed.ok);
    assert!(
        !serde_json::to_string(&echoed)
            .unwrap()
            .contains("test-key-not-real")
    );

    drop(writes);
    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn probe_timeout_is_unreachable() {
    let w = world().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (_socket, _) = listener.accept().await.unwrap();
        std::future::pending::<()>().await;
    });
    let start = std::time::Instant::now();
    let r = w.app.providers().test_provider(input(url)).await.unwrap();
    server.abort();
    assert_eq!(serde_json::to_value(r.reason).unwrap(), "unreachable");
    assert!(start.elapsed() < std::time::Duration::from_secs(15));

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn refused_key_reads_key_refused() {
    for status in [401, 403] {
        let r = outcome(status, "test-key-not-real").await;
        assert!(!r.ok);
        assert_eq!(serde_json::to_value(r.reason).unwrap(), "key_refused");
        assert_eq!(r.status, Some(status));
    }
}

#[tokio::test]
async fn unreachable_host_reads_unreachable() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let w = world().await;
    let r = w.app.providers().test_provider(input(url)).await.unwrap();
    assert_eq!(serde_json::to_value(r.reason).unwrap(), "unreachable");
    assert_eq!(r.status, None);
    assert_eq!(
        serde_json::to_value(outcome(503, "").await.reason).unwrap(),
        "unreachable"
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn odd_status_reads_unexpected() {
    let r = outcome(429, "test-key-not-real").await;
    assert_eq!(serde_json::to_value(r.reason).unwrap(), "unexpected");
    assert_eq!(r.status, Some(429));
    assert!(!r.message.unwrap().contains("test-key-not-real"));
    assert!(!outcome(200, "not json").await.ok);
}

#[tokio::test]
async fn redirect_is_not_followed() {
    let w = world().await;
    let target = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let location = format!(
        "Location: http://{}/stolen\r\n",
        target.local_addr().unwrap()
    );
    let (url, handle) = peer(302, String::new(), &location).await;
    let r = w.app.providers().test_provider(input(url)).await.unwrap();
    handle.await.unwrap();
    assert_eq!(serde_json::to_value(r.reason).unwrap(), "unexpected");
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(50), target.accept())
            .await
            .is_err()
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn oversized_body_is_unexpected() {
    let r = outcome(200, &"x".repeat(8 * 1024 * 1024 + 1)).await;
    assert_eq!(serde_json::to_value(r.reason).unwrap(), "unexpected");
}

#[tokio::test]
async fn custom_without_model_list_is_ok_unlisted() {
    let r = outcome(404, "").await;
    assert!(r.ok);
    assert!(!r.listed);
    assert!(r.models.is_empty());
    let r = outcome(
        200,
        r#"{"data":[{"id":"z"},{"id":"a","max_input_tokens":123456}]}"#,
    )
    .await;
    assert!(r.ok && r.listed);
    assert_eq!(r.models[0].id, "a");
    assert_eq!(r.models[0].context_window, Some(123456));
    assert_eq!(r.models[1].context_window, None);
}

#[tokio::test]
async fn saved_test_uses_the_stored_key() {
    let w = world().await;
    let core = super::threads::core(&w).await;
    let (url, handle) = peer(200, r#"{"data":[{"id":"m"}]}"#.into(), "").await;
    let mut p = provider("Provider");
    p.base_url = Some(url);
    w.app
        .providers()
        .create_provider("p".into(), p, None)
        .await
        .unwrap();
    w.app
        .providers()
        .set_key("k".into(), "provider", "test-key-not-real")
        .await
        .unwrap();
    let mut writes = testing::DatabaseWrites::observe(&w.storage).await.unwrap();
    let before = writes.version().await.unwrap();
    let r = core
        .providers()
        .test_saved_provider("provider", SavedProviderTest::default())
        .await
        .unwrap();
    assert!(r.ok);
    assert_eq!(writes.version().await.unwrap(), before);
    let request = handle.await.unwrap().to_lowercase();
    assert!(request.contains("authorization: bearer test-key-not-real"));
    assert!(request.contains("x-api-key: test-key-not-real"));
    w.app
        .providers()
        .remove_key("r".into(), "provider")
        .await
        .unwrap();
    assert!(matches!(
        core.providers()
            .test_saved_provider("provider", SavedProviderTest::default())
            .await,
        Err(shadows_core::ProvidersError::KeyMissing(_))
    ));
    assert!(
        core.providers()
            .test_saved_provider("absent", SavedProviderTest::default())
            .await
            .is_err()
    );

    drop(writes);
    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A fake provider that lists one model and remembers the key each request carried.
struct FakeProvider {
    url: String,
    keys: Arc<std::sync::Mutex<Vec<String>>>,
    server: tokio::task::JoinHandle<()>,
}

impl FakeProvider {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let keys = Arc::new(std::sync::Mutex::new(Vec::new()));
        let received = keys.clone();
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let mut buf = [0; 1024];
                    let n = socket.read(&mut buf).await.unwrap();
                    assert!(n > 0, "the request ended early");
                    request.extend_from_slice(&buf[..n]);
                }
                let request = String::from_utf8(request).unwrap();
                let key = request
                    .lines()
                    .find_map(|line| line.strip_prefix("x-api-key: "))
                    .unwrap_or("no key");
                // Kept before the answer, so a finished test left its key here.
                received.lock().unwrap().push(key.to_owned());
                let body = r#"{"data":[{"id":"m"}]}"#;
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        Self { url, keys, server }
    }

    /// The keys received since the last call.
    fn received(&self) -> Vec<String> {
        std::mem::take(&mut self.keys.lock().unwrap())
    }

    fn configuration(&self) -> ProviderInput {
        ProviderInput {
            base_url: Some(self.url.clone()),
            ..provider("Provider")
        }
    }

    /// What a form showing this address sends to test it.
    fn shown(&self, api_key: Option<&str>) -> SavedProviderTest {
        SavedProviderTest {
            preset: None,
            base_url: Some(self.url.clone()),
            api_key: api_key.map(Into::into),
        }
    }
}

impl Drop for FakeProvider {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn needs_a_key<T>(result: Result<T, shadows_core::ProvidersError>) -> bool {
    matches!(result, Err(shadows_core::ProvidersError::InvalidField { field, .. })
        if field == "api_key")
}

async fn update(
    w: &World,
    id: &str,
    input: ProviderInput,
    key: Option<&str>,
) -> Result<shadows_core::Provider, shadows_core::ProvidersError> {
    w.app
        .agents()
        .update_provider(id.into(), "provider", input, key.map(Into::into))
        .await
        .map_err(|error| match error {
            shadows_core::AgentsError::Provider(error) => error,
            error => panic!("{error}"),
        })
}

#[tokio::test]
async fn a_saved_test_sends_each_key_to_its_own_address() {
    let w = world().await;
    let providers = w.app.providers();
    let (saved, other) = (FakeProvider::start().await, FakeProvider::start().await);
    providers
        .create_provider("p".into(), saved.configuration(), Some("key-saved".into()))
        .await
        .unwrap();
    let test = |input| providers.test_saved_provider("provider", input);

    // The typed key goes to the address shown, and to that one only.
    let typed = other.shown(Some("key-typed"));
    assert!(!format!("{typed:?}").contains("key-typed"));
    assert!(test(typed).await.unwrap().ok);
    assert_eq!(other.received(), ["key-typed"]);
    assert_eq!(saved.received().len(), 0);

    // The stored key goes to the saved address, named or not, and never to another.
    assert!(test(saved.shown(None)).await.unwrap().ok);
    assert!(test(SavedProviderTest::default()).await.unwrap().ok);
    assert_eq!(saved.received(), ["key-saved", "key-saved"]);
    assert!(needs_a_key(test(other.shown(None)).await));
    for bad in [
        serde_json::json!({"preset":"minimax","base_url":other.url,"api_key":"key-typed"}),
        serde_json::json!({"base_url":"http://example.test","api_key":"key-typed"}),
    ] {
        assert!(matches!(
            test(serde_json::from_value(bad).unwrap()).await,
            Err(shadows_core::ProvidersError::InvalidProfile(_))
        ));
    }
    assert_eq!(other.received().len(), 0);

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_saved_key_stays_with_its_address() {
    let w = world().await;
    let providers = w.app.providers();
    let (one, two) = (FakeProvider::start().await, FakeProvider::start().await);
    providers
        .create_provider("p".into(), one.configuration(), Some("key-one".into()))
        .await
        .unwrap();
    let test = |input| providers.test_saved_provider("provider", input);
    let save = |id, input, key| update(&w, id, input, key);

    // A new address alone is refused, and the stored key still goes to the first one.
    assert!(needs_a_key(save("alone", two.configuration(), None).await));
    assert!(test(SavedProviderTest::default()).await.unwrap().ok);
    assert_eq!(one.received(), ["key-one"]);
    assert_eq!(two.received().len(), 0);

    // One form moves the provider; another, still showing the first address, saves a label.
    save("move", two.configuration(), Some("key-two"))
        .await
        .unwrap();
    let mut label = one.configuration();
    label.label = Some("Work".into());
    assert!(needs_a_key(save("label", label, None).await));
    assert!(needs_a_key(test(one.shown(None)).await));
    assert!(test(SavedProviderTest::default()).await.unwrap().ok);
    assert_eq!(two.received(), ["key-two"]);
    assert_eq!(one.received().len(), 0);
    let kept = providers.provider("provider").await.unwrap();
    assert_eq!((kept.base_url.as_str(), kept.label), (&*two.url, None));

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_unusable_key_is_refused_wherever_it_comes_in() {
    let w = world().await;
    let providers = w.app.providers();
    let (saved, other) = (FakeProvider::start().await, FakeProvider::start().await);
    providers
        .create_provider("p".into(), saved.configuration(), Some("key-saved".into()))
        .await
        .unwrap();
    let before = providers.provider("provider").await.unwrap();
    for key in [" ", "\t", "\n", " \t\r\n", "abc\ndef", "abc\u{7f}", ""] {
        let id = |way: &str| format!("{way} {key:?}");
        let draft = ProviderTest {
            preset: None,
            base_url: Some(other.url.clone()),
            api_key: key.into(),
        };
        let created = providers.create_provider(id("new"), other.configuration(), Some(key.into()));
        let refused = [
            ("create", needs_a_key(created.await)),
            (
                "another address",
                needs_a_key(update(&w, &id("move"), other.configuration(), Some(key)).await),
            ),
            (
                "the same address",
                needs_a_key(update(&w, &id("stay"), saved.configuration(), Some(key)).await),
            ),
            (
                "the key route",
                needs_a_key(providers.set_key(id("key"), "provider", key).await),
            ),
            (
                "a draft test",
                needs_a_key(providers.test_provider(draft).await),
            ),
            (
                "a saved test",
                needs_a_key(
                    providers
                        .test_saved_provider("provider", other.shown(Some(key)))
                        .await,
                ),
            ),
        ];
        let taken: Vec<_> = refused.iter().filter(|(_, refused)| !refused).collect();
        assert!(taken.is_empty(), "{taken:?} took the key {key:?}");
        // The saved key still goes to the saved address, and nothing was asked elsewhere.
        let outcome = providers
            .test_saved_provider("provider", SavedProviderTest::default())
            .await
            .unwrap();
        assert!(outcome.ok);
        assert_eq!(saved.received(), ["key-saved"], "after {key:?}");
        assert_eq!(other.received().len(), 0, "after {key:?}");
    }
    let after = providers.providers().await.unwrap();
    assert_eq!(
        serde_json::json!(after),
        serde_json::json!([before]),
        "a refused key left something behind"
    );

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn invalid_probe_input_is_refused() {
    let w = world().await;
    for v in [
        serde_json::json!({"api_key":"test-key-not-real"}),
        serde_json::json!({"preset":"unknown","api_key":"test-key-not-real"}),
        serde_json::json!({"preset":"minimax","base_url":"https://example.test",
            "api_key":"test-key-not-real"}),
        serde_json::json!({"base_url":"http://example.test","api_key":"test-key-not-real"}),
    ] {
        assert!(matches!(
            w.app
                .providers()
                .test_provider(serde_json::from_value(v).unwrap())
                .await,
            Err(shadows_core::ProvidersError::InvalidProfile(_))
        ));
    }

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "uses the authorized OpenRouter and MiniMax environment keys"]
async fn live_keys_list_models() {
    let w = world().await;
    for (preset, name) in [("openrouter", "OPENROUTER"), ("minimax", "API_KEY_MINIMAX")] {
        let Ok(api_key) = std::env::var(name) else {
            continue;
        };
        let r = w
            .app
            .providers()
            .test_provider(ProviderTest {
                preset: Some(preset.into()),
                base_url: None,
                api_key,
            })
            .await
            .unwrap();
        println!(
            "{preset} ok={} reason={:?} models={}",
            r.ok,
            r.reason,
            r.models.len()
        );
        assert!(r.ok && !r.models.is_empty(), "live model listing failed");
    }

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn anthropic_pagination_stops_at_five_pages() {
    let w = world().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for page in 0..5 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = [0; 4096];
            let n = socket.read(&mut bytes).await.unwrap();
            let request = std::str::from_utf8(&bytes[..n]).unwrap();
            if page > 0 {
                assert!(request.contains(&format!("after_id=p{}", page - 1)));
            }
            let body = serde_json::json!({"data":[{"id":format!("p{page}")}],
                "has_more":true,"last_id":format!("p{page}")})
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\
                Connection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    let r = w.app.providers().test_provider(input(url)).await.unwrap();
    assert!(r.ok);
    assert_eq!(r.models.len(), 5);
    assert!(
        r.truncated,
        "a fifth page that says there is more is a clipped list"
    );
    server.await.unwrap();

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

/// A provider that answers the same cursor again is not asked a third time, and the list
/// it gave is marked clipped.
#[tokio::test]
async fn a_repeated_cursor_stops_the_listing() {
    let w = world().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for page in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = [0; 4096];
            let _ = socket.read(&mut bytes).await.unwrap();
            let body = serde_json::json!({"data":[{"id":format!("m{page}")}],
                "has_more":true,"last_id":"same"})
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\
                Connection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        }
        let third = tokio::time::timeout(std::time::Duration::from_millis(500), listener.accept());
        assert!(third.await.is_err(), "the repeated cursor was asked again");
    });
    let r = w.app.providers().test_provider(input(url)).await.unwrap();
    assert!(r.ok);
    assert_eq!(r.models.len(), 2);
    assert!(r.truncated);
    server.await.unwrap();
    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}

#[tokio::test]
async fn oversized_body_without_content_length_is_unexpected() {
    let w = world().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = [0; 4096];
        assert!(socket.read(&mut bytes).await.unwrap() > 0);
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let _ = socket.write_all(&vec![b'x'; 8 * 1024 * 1024 + 1]).await;
    });
    let r = w.app.providers().test_provider(input(url)).await.unwrap();
    assert_eq!(serde_json::to_value(r.reason).unwrap(), "unexpected");
    server.await.unwrap();

    w.app
        .shut_down(std::time::Duration::from_secs(5), std::future::pending())
        .await
        .unwrap();
}
