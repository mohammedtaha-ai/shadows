//! What opening a call asks of the provider, and that the client is given a pass and never
//! the key.
use super::*;
use crate::live_calls_tests::{Google, briefing};

#[tokio::test]
async fn a_call_opens_with_the_key_and_the_client_gets_only_its_pass() {
    let google = Google::start(&[]).await;
    let endpoint = LiveEndpoint::new(google.base.clone(), "k-secret".into());
    let (id, socket) = endpoint.open("Kore", &briefing()).await.unwrap();
    assert_eq!(id, "v1_abc");
    let host = google.base.replace("http", "ws");
    assert_eq!(
        socket,
        format!("{host}/interactions/live?auth_token=auth_tokens/f00d")
    );
    let seen = google.seen().join("\n");
    for part in [
        "POST /interactions HTTP",
        "x-goog-api-key: k-secret",
        r#""store":false"#,
        "Plan a page.",
        "POST /interactions/v1_abc/auth_tokens",
    ] {
        assert!(seen.contains(part), "{part} missing");
    }
}

#[tokio::test]
async fn an_answer_that_would_change_the_socket_address_is_refused() {
    let google = Google::start(&[("k", 200, r#"{"id":"v1_abc","auth_token":"x&other=1"}"#)]).await;
    let endpoint = LiveEndpoint::new(google.base.clone(), "k".into());
    assert_eq!(
        endpoint.open("Kore", &briefing()).await,
        Err(Trouble::Unexpected)
    );
}
