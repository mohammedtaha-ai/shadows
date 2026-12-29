//! What opening a call asks of the provider, and that the client is given a pass and never
//! the key.
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Answers each request in turn with the next of `replies`; returns what it was sent.
async fn server(replies: Vec<&'static str>) -> (String, tokio::task::JoinHandle<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = tokio::spawn(async move {
        let mut all = String::new();
        for reply in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut got = Vec::new();
            let mut buffer = [0; 8192];
            loop {
                let n = socket.read(&mut buffer).await.unwrap();
                got.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&got).into_owned();
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = head
                    .lines()
                    .find_map(|l| {
                        l.to_lowercase()
                            .strip_prefix("content-length: ")?
                            .parse()
                            .ok()
                    })
                    .unwrap_or(0);
                if n == 0 || body.len() >= length {
                    break;
                }
            }
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n\r\n{reply}",
                reply.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
            all.push_str(&String::from_utf8_lossy(&got));
        }
        all
    });
    (base, seen)
}

fn briefing() -> LiveBriefing {
    LiveBriefing {
        agent: "the Planner".into(),
        project: Some("Weather".into()),
        said: vec!["The person: Plan a page.".into()],
        open_questions: Vec::new(),
    }
}

#[tokio::test]
async fn a_call_opens_with_the_key_and_the_client_gets_only_its_pass() {
    let (base, seen) = server(vec![
        r#"{"id":"v1_abc"}"#,
        r#"{"auth_token":"auth_tokens/f00d"}"#,
    ])
    .await;
    let endpoint = LiveEndpoint {
        base,
        key: "k-secret".into(),
    };
    let call = endpoint.open("Kore", briefing()).await.unwrap();
    assert_eq!(call.id, "v1_abc");
    assert_eq!(call.socket, format!("{SOCKET}?auth_token=auth_tokens/f00d"));
    assert!(!serde_json::to_string(&call).unwrap().contains("k-secret"));
    let seen = seen.await.unwrap();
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
    let (base, _) = server(vec![r#"{"id":"v1_abc"}"#, r#"{"auth_token":"x&other=1"}"#]).await;
    let endpoint = LiveEndpoint {
        base,
        key: "k".into(),
    };
    assert!(endpoint.open("Kore", briefing()).await.is_err());
}
