//! Several keys against a stand-in for Google: which one opens the call, what is kept about
//! the others, and what the person is told when none can.
use super::*;
use core_secrets::SecretKey;
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Answers every request by the key it came with; a key it was not told of opens calls.
pub(crate) struct Google {
    pub(crate) base: String,
    seen: Arc<Mutex<Vec<String>>>,
    answers: Arc<Mutex<Vec<(String, u16, String)>>>,
}

impl Google {
    pub(crate) async fn start(answers: &[(&str, u16, &str)]) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let google = Self {
            base: format!("http://{}", listener.local_addr().unwrap()),
            seen: Arc::default(),
            answers: Arc::default(),
        };
        google.answer(answers);
        let (seen, answers) = (google.seen.clone(), google.answers.clone());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let request = read(&mut socket).await;
                let (status, body) = answers
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|(key, ..)| request.contains(&format!("x-goog-api-key: {key}\r\n")))
                    .map_or_else(
                        || {
                            let opened = r#"{"id":"v1_abc","auth_token":"auth_tokens/f00d"}"#;
                            (200, opened.to_owned())
                        },
                        |(_, status, body)| (*status, body.clone()),
                    );
                seen.lock().unwrap().push(request);
                let answer = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n\
                     content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        google
    }

    /// Answers from now on with these.
    fn answer(&self, answers: &[(&str, u16, &str)]) {
        *self.answers.lock().unwrap() = answers
            .iter()
            .map(|(key, status, body)| ((*key).into(), *status, (*body).into()))
            .collect();
    }

    pub(crate) fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }

    /// The keys that asked since the last look, each once in a row.
    fn asked(&self) -> Vec<String> {
        let mut keys: Vec<_> = std::mem::take(&mut *self.seen.lock().unwrap())
            .iter()
            .filter_map(|request| {
                let (_, rest) = request.split_once("x-goog-api-key: ")?;
                Some(rest.split("\r\n").next()?.to_owned())
            })
            .collect();
        keys.dedup();
        keys
    }
}

async fn read(socket: &mut tokio::net::TcpStream) -> String {
    let mut got = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let n = socket.read(&mut buffer).await.unwrap();
        got.extend_from_slice(&buffer[..n]);
        let text = String::from_utf8_lossy(&got).into_owned();
        let length = |head: &str| {
            (head.to_lowercase().lines())
                .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok())
                .unwrap_or(0)
        };
        match text.split_once("\r\n\r\n") {
            Some((head, body)) if n == 0 || body.len() >= length(head) => return text,
            _ => assert!(n > 0, "the request was cut off"),
        }
    }
}

pub(crate) fn briefing() -> LiveBriefing {
    LiveBriefing {
        agent: "the Planner".into(),
        project: Some("Weather".into()),
        said: vec!["The person: Plan a page.".into()],
        open_questions: Vec::new(),
        goes_on: false,
    }
}

const DAY: &str = r#"{"error":{"code":429,"message":"You exceeded your current quota.","details":[
    {"violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;
const BARE: &str = r#"{"error":{"code":429,"message":"Resource has been exhausted."}}"#;
const MISTYPED: &str = r#"{"error":{"code":400,"message":"API key not valid.","details":[
    {"reason":"API_KEY_INVALID"}]}}"#;
const BAD_REQUEST: &str = r#"{"error":{"code":400,"message":"Unknown field."}}"#;

struct World {
    speech: SpeechService,
    storage: Arc<Storage>,
    google: Google,
    _folder: tempfile::TempDir,
}

/// A service with a key for each of `names`; the value of `Free` is `k-Free`.
async fn world(names: &[&str]) -> World {
    let folder = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&folder.path().join("t.db")).await.unwrap());
    let secrets = Secrets::new(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
    let google = Google::start(&[]).await;
    let speech = SpeechService {
        store: SpeechStore::new(storage.clone()),
        secrets,
        live_base: google.base.clone(),
    };
    for name in names {
        (speech.add_live_key(format!("add {name}"), name, &format!("k-{name}")))
            .await
            .unwrap();
    }
    World {
        speech,
        storage,
        google,
        _folder: folder,
    }
}

impl World {
    async fn keys(&self) -> Vec<LiveKey> {
        self.speech.speech().await.unwrap().live.keys
    }

    async fn states(&self) -> Vec<LiveKeyState> {
        self.keys().await.iter().map(|key| key.state).collect()
    }

    async fn id(&self, name: &str) -> String {
        let keys = self.keys().await;
        (keys.into_iter().find(|key| key.name == name)).unwrap().id
    }

    async fn call(&self) -> Result<LiveCall, SpeechError> {
        self.speech.open_live_call(briefing(), None).await
    }

    async fn why(&self) -> String {
        match self.call().await {
            Err(error) => error.to_string(),
            Ok(_) => panic!("a call opened"),
        }
    }
}

use LiveKeyState::{Limited, Refused, Untried, Works};

#[tokio::test]
async fn discovery_uses_only_the_requested_key_and_never_spends_a_call_or_changes_failover() {
    let w = world(&["First", "Second"]).await;
    let id = w.id("Second").await;
    let models = r#"{"models":[{"name":"models/gemini-live-1"},
        {"name":"models/ordinary"},{"name":"models/new-voice",
        "supportedGenerationMethods":["bidiGenerateContent"]}]}"#;
    w.google.answer(&[("k-Second", 200, models)]);
    let catalog = w.speech.live_models(&id).await.unwrap();
    assert_eq!(catalog.models.len(), 2);
    assert!(catalog.models[0].rate.is_some());
    assert!(catalog.models[1].rate.is_none());
    assert!(w.google.seen()[0].starts_with("GET /models?"));
    assert_eq!(w.google.asked(), ["k-Second"]);
    w.google.answer(&[("k-Second", 403, "{}")]);
    assert!(w.speech.live_models(&id).await.is_err());
    assert_eq!(w.google.asked(), ["k-Second"]);
    assert_eq!(w.states().await, [LiveKeyState::Untried; 2]);
    assert!(w.speech.live_models("unknown").await.is_err());
    assert!(matches!(
        w.speech.models(SpeechProviderId::Openai).await,
        Err(SpeechError::NotConfigured)
    ));
    assert!(w.google.seen().is_empty());
}

#[tokio::test]
async fn a_call_opens_with_the_next_key_and_a_used_up_or_refused_one_is_not_asked_again() {
    let w = world(&["Free", "Old", "Down", "Paid"]).await;
    (w.google).answer(&[
        ("k-Free", 429, DAY),
        ("k-Old", 400, MISTYPED),
        ("k-Down", 503, "{}"),
    ]);
    let call = w.call().await.unwrap();
    assert_eq!(call.key, w.id("Paid").await);
    assert_eq!(w.google.asked(), ["k-Free", "k-Old", "k-Down", "k-Paid"]);
    assert_eq!(w.states().await, [Limited, Refused, Untried, Works]);
    assert!(w.keys().await[0].limited_until.is_some());

    w.call().await.unwrap();
    assert_eq!(w.google.asked(), ["k-Down", "k-Paid"]);

    // A test that passes brings the refused one back, and not the one at its limit.
    w.google.answer(&[]);
    for name in ["Free", "Old"] {
        assert!(w.speech.test_live_key(&w.id(name).await).await.unwrap().ok);
    }
    assert_eq!(w.states().await, [Limited, Works, Untried, Works]);
}

#[tokio::test]
async fn a_fault_in_the_request_is_told_as_one_and_blames_no_key() {
    let w = world(&["Free", "Paid"]).await;
    w.google
        .answer(&[("k-Free", 400, BAD_REQUEST), ("k-Paid", 400, BAD_REQUEST)]);
    assert!(w.why().await.contains("the request itself (error 400)"));
    assert_eq!(w.states().await, [Untried, Untried]);
    // When the same request is taken with another key, the fault was the key's.
    w.google.answer(&[("k-Free", 400, BAD_REQUEST)]);
    w.call().await.unwrap();
    assert_eq!(w.states().await, [Refused, Works]);
}

#[tokio::test]
async fn with_no_key_left_each_is_named_with_its_reason_and_never_its_value() {
    let w = world(&["Free", "Old"]).await;
    (w.google).answer(&[("k-Free", 429, DAY), ("k-Old", 403, "{}")]);
    for _ in 0..2 {
        let why = w.why().await;
        assert!(
            why.contains("The key “Free” is at its limit until 2"),
            "{why}"
        );
        assert!(why.contains("Gemini refused the key “Old”."), "{why}");
        assert!(!why.contains("k-"), "{why}");
    }
    assert_eq!(w.google.asked(), ["k-Free", "k-Old"]);
}

#[tokio::test]
async fn a_cut_call_goes_on_with_a_key_this_interruption_has_not_used() {
    let w = world(&["Free", "Second", "Paid"]).await;
    let [free, second, paid] = [w.id("Free").await, w.id("Second").await, w.id("Paid").await];
    let go_on = async |key: &String, tried: &[&String]| {
        let cut = LiveCut {
            key: key.clone(),
            tried: tried.iter().map(|id| (*id).clone()).collect(),
            error: serde_json::json!({ "code": "quota_exceeded" }),
        };
        let goes_on = LiveBriefing {
            goes_on: true,
            ..briefing()
        };
        w.speech.open_live_call(goes_on, Some(cut)).await
    };
    assert_eq!(go_on(&free, &[]).await.unwrap().key, second);
    assert!(w.google.seen()[0].contains("goes on from one that was cut off"));
    assert_eq!(go_on(&second, &[&free]).await.unwrap().key, paid);
    let last = go_on(&paid, &[&free, &second]).await;
    assert!(last.is_err_and(|error| error.to_string().contains("“Paid” is at its limit.")));
    assert_eq!(w.states().await, [Limited, Limited, Limited]);
    // Google did not say until when, so a person who calls again is not turned away unasked.
    w.google.asked();
    w.google.answer(&[("k-Free", 429, BARE)]);
    assert_eq!(w.call().await.unwrap().key, second);
}

#[tokio::test]
async fn keys_are_renamed_ordered_replaced_and_removed_once_for_each_command() {
    let w = world(&["Free", "Paid"]).await;
    let (free, paid) = (w.id("Free").await, w.id("Paid").await);
    let names =
        async || -> Vec<String> { w.keys().await.into_iter().map(|key| key.name).collect() };
    // The same command again adds nothing, and with another value it is a conflict.
    w.speech
        .add_live_key("add Free".into(), "Free", "k-Free")
        .await
        .unwrap();
    assert!(
        (w.speech.add_live_key("add Free".into(), "Free", "other"))
            .await
            .is_err()
    );
    assert!(
        (w.speech.add_live_key("twice".into(), "free", "k"))
            .await
            .is_err()
    );
    assert_eq!(names().await, ["Free", "Paid"]);

    let order = vec![paid.clone(), free.clone()];
    w.speech.order_live_keys("o".into(), order).await.unwrap();
    let missing = w.speech.order_live_keys("o2".into(), vec![paid.clone()]);
    assert!(missing.await.is_err());
    assert_eq!(names().await, ["Paid", "Free"]);

    w.google.answer(&[("k-Paid", 401, "{}")]);
    assert!(!w.speech.test_live_key(&paid).await.unwrap().ok);
    let change = async |id: &str, name: &str, value: Option<&str>| {
        (w.speech
            .change_live_key(id.into(), paid.clone(), name, value))
        .await
        .unwrap();
    };
    change("name", "Work", None).await;
    assert_eq!(w.states().await, [Refused, Untried]);
    change("value", "Work", Some("k-new")).await;
    assert_eq!(w.states().await, [Untried, Untried]);
    w.call().await.unwrap();
    assert_eq!(w.google.asked(), ["k-Paid", "k-new"]);

    for _ in 0..2 {
        (w.speech.remove_live_key("r".into(), paid.clone()))
            .await
            .unwrap();
    }
    assert_eq!(names().await, ["Free"]);
    let values: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM secret_env")
        .fetch_one(w.storage.reader())
        .await
        .unwrap();
    assert_eq!(values, 1, "a removed key leaves no value behind");
}

/// The database of a person who saved one key before there were several.
#[tokio::test]
async fn the_key_saved_before_there_were_several_becomes_the_first() {
    let w = world(&[]).await;
    w.speech
        .secrets
        .set_env("old".into(), LIVE_SCOPE, KEY_NAME, "k-saved")
        .await
        .unwrap();
    let path = w._folder.path().join("t.db");
    // Undo only the live-key migration. Later independent tables remain migrated.
    w.storage
        .write_txn(|conn| {
            Box::pin(async move {
                sqlx::raw_sql(
                    "DROP TABLE live_key; DELETE FROM _sqlx_migrations WHERE version = 134;",
                )
                .execute(conn)
                .await?;
                Ok(())
            })
        })
        .await
        .unwrap();
    w.storage.close().await.unwrap();

    let storage = Arc::new(Storage::open(&path).await.unwrap());
    let speech = SpeechService {
        secrets: Secrets::new(storage.clone(), Some(SecretKey::from_bytes([7; 32]))),
        store: SpeechStore::new(storage.clone()),
        live_base: w.google.base.clone(),
    };
    speech
        .add_live_key("new".into(), "Paid", "k-Paid")
        .await
        .unwrap();
    let live = speech.speech().await.unwrap().live;
    let names: Vec<_> = live.keys.iter().map(|key| key.name.as_str()).collect();
    assert_eq!(names, ["Gemini", "Paid"]);
    speech.open_live_call(briefing(), None).await.unwrap();
    assert_eq!(w.google.asked(), ["k-saved"]);
    storage.close().await.unwrap();
}
