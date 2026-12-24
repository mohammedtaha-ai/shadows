//! The exact request each family of provider receives, against a server that records it.
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Answers one request with `reply` and returns what it was sent.
async fn server(
    content_type: &'static str,
    reply: &'static str,
) -> (String, tokio::task::JoinHandle<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut got = Vec::new();
        let mut buffer = [0; 4096];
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
                        .parse::<usize>()
                        .ok()
                })
                .unwrap_or(0);
            if n == 0 || body.len() >= length {
                break;
            }
        }
        let answer = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
            reply.len()
        );
        socket.write_all(answer.as_bytes()).await.unwrap();
        String::from_utf8_lossy(&got).into_owned()
    });
    (url, seen)
}

fn endpoint(id: SpeechProviderId, url: String, key: &str) -> Endpoint {
    let mut settings = id.preset();
    settings.base_url = url;
    settings.language = crate::SpeechLanguage::Ar;
    Endpoint::new(settings, Some(key.to_owned()))
}

#[tokio::test]
async fn an_openai_shaped_provider_gets_a_file_a_model_and_a_bearer_key() {
    let (url, seen) = server("application/json", r#"{"text":" hello "}"#).await;
    let text = endpoint(SpeechProviderId::Groq, url, "k-test")
        .transcribe(b"sound".to_vec(), "audio/webm;codecs=opus")
        .await
        .unwrap();
    assert_eq!(text, "hello");
    let seen = seen.await.unwrap();
    for part in [
        "POST /v1/audio/transcriptions",
        "authorization: Bearer k-test",
        "name=\"file\"; filename=\"speech.webm\"",
        "name=\"model\"\r\n\r\nwhisper-large-v3-turbo",
        "name=\"language\"\r\n\r\nar",
    ] {
        assert!(seen.contains(part), "{part} missing");
    }
}

#[tokio::test]
async fn elevenlabs_gets_its_own_paths_fields_and_header() {
    let (url, seen) = server("audio/mpeg", "mp3").await;
    let audio = endpoint(SpeechProviderId::Elevenlabs, url, "xi-test")
        .speak("مرحبا")
        .await
        .unwrap();
    assert_eq!(audio.media_type, "audio/mpeg");
    let seen = seen.await.unwrap();
    for part in [
        "POST /v1/text-to-speech/JBFqnCBsd6RMkjVDRZzb/stream?output_format=mp3_44100_128",
        "xi-api-key: xi-test",
        r#""model_id":"eleven_flash_v2_5""#,
        r#""language_code":"ar""#,
    ] {
        assert!(seen.contains(part), "{part} missing");
    }
    assert!(!seen.contains("authorization:"));
}

#[tokio::test]
async fn groq_speaks_arabic_with_its_arabic_model_and_refuses_long_text() {
    let (url, seen) = server("audio/wav", "riff").await;
    let groq = endpoint(SpeechProviderId::Groq, url, "k");
    assert!(groq.speak(&"a".repeat(201)).await.is_err());
    groq.speak("مرحبا").await.unwrap();
    let seen = seen.await.unwrap();
    assert!(seen.contains(r#""model":"canopylabs/orpheus-arabic-saudi""#));
    assert!(seen.contains(r#""voice":"lulwa""#));
}
