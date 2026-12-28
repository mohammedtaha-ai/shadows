//! A Planner on a saved provider: where its session runs, what of whose sign-in it holds, and
//! what it knows of a conversation that moved to it.
use serde_json::{Value, json};
use shadows_core::testing::{self, Harness, LiveHandles, SessionsConfig, Storage, acp};
use shadows_core::{
    AppCore, CoreError, CoreParts, HarnessError, ProjectId, ProviderInput, RelayRequest, Role,
    RoleModel, SecretKey, SendTurn, ThreadEntryKind, ThreadId, provider_model_id,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const KEY: &str = "the-providers-own-key";

struct World {
    storage: Arc<Storage>,
    core: Arc<AppCore>,
    sessions: Arc<Harness>,
    project: ProjectId,
    /// The credentials the provider was called with.
    heard: Arc<Mutex<Vec<String>>>,
    tmp: tempfile::TempDir,
}

/// A provider that answers every request and keeps the credential it came with.
async fn provider(heard: Arc<Mutex<Vec<String>>>) -> String {
    let answer = move |headers: axum::http::HeaderMap| {
        let bearer = headers.get("authorization").cloned();
        heard
            .lock()
            .unwrap()
            .push(bearer.map_or_else(String::new, |b| b.to_str().unwrap().into()));
        async { "answered" }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let router = axum::Router::new().fallback(answer);
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    url
}

async fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("test.db")).await.unwrap());
    let secrets = testing::secrets(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
    let runtime = AppCore::runtime_for_tests(storage.clone()).await.unwrap();
    let sessions = AppCore::harness_for_tests(
        acp::fake_adapter(),
        storage.clone(),
        SessionsConfig {
            catalog_root: tmp.path().into(),
            secrets: Some(secrets.clone()),
            mcp_url: Some(acp::MCP_URL.into()),
            ..acp::test_config()
        },
    );
    let core = AppCore::assemble(CoreParts {
        operations: AppCore::operations_for_tests(storage.clone()),
        secrets,
        storage: storage.clone(),
        runtime: Arc::new(runtime.0),
        sessions: sessions.clone(),
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(64).0,
        ui: tokio::sync::broadcast::channel(16).0,
        mcp_url: acp::MCP_URL.into(),
    });
    let heard = Arc::new(Mutex::new(Vec::new()));
    let models = ["fake-large", "fake-small"].map(|id| shadows_core::ProviderModelInput {
        id: id.into(),
        context_window: Some(1_000_000),
    });
    let input = ProviderInput {
        preset: None,
        label: None,
        name: Some("Other".into()),
        base_url: Some(provider(heard.clone()).await),
        models: models.into(),
    };
    let saved = (core.providers().create_provider("provider".into(), input)).await;
    assert_eq!(saved.unwrap().slug, "other");
    let set = core.providers().set_key("key".into(), "other", KEY);
    set.await.unwrap();
    let directory = tmp.path().join("project");
    std::fs::create_dir(&directory).unwrap();
    let project = (core.projects())
        .create("p".into(), "p", "P", directory.to_str().unwrap())
        .await
        .unwrap()
        .id;
    World {
        storage,
        core,
        sessions,
        project,
        heard,
        tmp,
    }
}

impl World {
    async fn thread(&self, id: &str) -> ThreadId {
        let threads = self.core.threads();
        let made = threads.create(id.into(), &self.project, "Chat", None, None);
        made.await.unwrap().id
    }

    /// Sends `prompt` on `model` and answers the thread's last message once the turn ended.
    async fn turn(&self, thread: &ThreadId, model: &str, prompt: &str) -> String {
        let turn = SendTurn {
            attachments: Vec::new(),
            command_id: uuid::Uuid::new_v4().to_string(),
            prompt: prompt.into(),
            model: model.into(),
            effort: (!model.starts_with("provider:")).then(|| "high".into()),
            mode: "acceptEdits".into(),
            focus: None,
            plan: None,
            client_tab: None,
        };
        let op = self.core.turns().send(thread.clone(), turn).await.unwrap();
        for _ in 0..750 {
            let op = shadows_core::Turns::get_operation_for_test(&self.storage, &op);
            let op = op.await.unwrap();
            if op.finished_at.is_some() {
                assert_eq!(op.status_kind, "Completed");
                let entries = self.core.threads().entries(thread).await.unwrap();
                let said = |e: &&shadows_core::ThreadEntry| e.kind == ThreadEntryKind::AgentMessage;
                return entries.iter().rev().find(said).unwrap().body.clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the turn did not end");
    }

    async fn report(&self, thread: &ThreadId, model: &str) -> Value {
        serde_json::from_str(&self.turn(thread, model, "report").await).unwrap()
    }

    /// Calls the provider with `pass`, as a session's CLI does; its status, or `None` refused.
    async fn call(&self, pass: &str) -> Option<u16> {
        let request = RelayRequest {
            method: axum::http::Method::POST,
            path: "/v1/messages?beta=true".into(),
            headers: axum::http::HeaderMap::from_iter([(
                axum::http::header::AUTHORIZATION,
                format!("Bearer {pass}").parse().unwrap(),
            )]),
            body: b"{}".to_vec(),
        };
        let answer = self.sessions.relay(pass, request).await?;
        Some(answer.unwrap().status().as_u16())
    }
}

#[tokio::test]
async fn a_planner_runs_on_a_provider_whose_key_no_session_holds() {
    let w = world().await;
    let other = provider_model_id("other", "fake-small");
    let thread = w.thread("a").await;
    let session = w.report(&thread, &other).await;
    assert_eq!(session["model"], "fake-small");
    assert_eq!(session["small_model"], "fake-small");
    assert_eq!(session["base_url"], "http://127.0.0.1:4318/provider");
    let home = w.tmp.path().join("provider-homes").join("other");
    assert_eq!(session["config_dir"], json!(home));
    assert!(!session.to_string().contains(KEY), "{session}");
    assert_eq!(session["mcp"]["name"], "shadows", "{session}");

    let pass = session["pass"].as_str().unwrap();
    assert_eq!(w.call(pass).await, Some(200));
    assert_eq!(*w.heard.lock().unwrap(), [format!("Bearer {KEY}")]);

    let on_account = w.thread("b").await;
    let account = w.report(&on_account, "fake-small").await;
    assert_eq!(
        (
            &account["base_url"],
            &account["config_dir"],
            &account["has_token"]
        ),
        (&json!(null), &json!(null), &json!(false))
    );

    // Closed, its pass is worth nothing; opened again it goes on in the same CLI session.
    w.sessions.close_session(&thread).await.unwrap();
    assert_eq!(w.call(pass).await, None);
    let again = w.report(&thread, &other).await;
    assert_eq!(again["session"], session["session"]);
    assert_eq!(
        (&again["how"], &again["config_dir"]),
        (&json!("resume"), &json!(home))
    );
}

#[tokio::test]
async fn a_conversation_that_moves_starts_a_session_that_is_told_what_was_said() {
    let w = world().await;
    let thread = w.thread("a").await;
    let first = w.report(&thread, "fake-large").await;
    let choices = w.sessions.open_session(&thread).await.unwrap();
    assert!(choices.started);
    let offered = choices
        .models
        .iter()
        .find(|m| m.provider.is_some())
        .unwrap();
    assert_eq!(
        (offered.label.as_str(), offered.provider.as_deref()),
        ("fake-large", Some("Other"))
    );

    // Looking at another provider and coming back loses nothing.
    let other = provider_model_id("other", "fake-large");
    w.sessions.change_model(&thread, &other).await.unwrap();
    w.sessions
        .change_model(&thread, "fake-large")
        .await
        .unwrap();
    let stayed = w.report(&thread, "fake-large").await;
    assert_eq!(stayed["session"], first["session"]);

    let moved = w.report(&thread, &other).await;
    assert_eq!(moved["how"], "new");
    let told = moved["blocks"].to_string();
    assert!(
        told.contains("Your session is new, but this conversation is not"),
        "{told}"
    );
    assert!(told.contains("The person: report"), "{told}");
    let next = w.report(&thread, &other).await;
    assert!(!next["blocks"].to_string().contains("Your session is new"));
}

#[tokio::test]
async fn a_missing_key_refuses_the_provider_and_leaves_the_conversation_where_it_is() {
    let w = world().await;
    let thread = w.thread("a").await;
    let first = w.report(&thread, "fake-large").await;
    let remove = w.core.providers().remove_key("gone".into(), "other");
    remove.await.unwrap();
    let other = provider_model_id("other", "fake-large");
    let refused = w.sessions.change_model(&thread, &other).await;
    assert!(
        matches!(&refused, Err(HarnessError::AylulKeyMissing(name)) if name == "Other"),
        "{:?}",
        refused.err().map(CoreError::from)
    );
    let still = w.report(&thread, "fake-large").await;
    assert_eq!(still["session"], first["session"]);
}

#[tokio::test]
async fn a_new_conversation_starts_on_its_roles_model_and_a_projects_choice_wins() {
    let w = world().await;
    let set = async |id: &str, project: Option<ProjectId>, model: &str| {
        let choice = RoleModel {
            harness: "claude-code".into(),
            model: provider_model_id("other", model),
            effort: None,
        };
        (w.sessions)
            .set_role_model(id.into(), project, Role::Planner, Some(choice))
            .await
            .unwrap();
    };
    let current = async |id: &str| {
        let thread = w.thread(id).await;
        let choices = w.sessions.open_session(&thread).await.unwrap();
        choices.current.model
    };
    set("general", None, "fake-small").await;
    assert_eq!(current("a").await, "provider:other/fake-small");
    set("own", Some(w.project.clone()), "fake-large").await;
    assert_eq!(current("b").await, "provider:other/fake-large");
}
