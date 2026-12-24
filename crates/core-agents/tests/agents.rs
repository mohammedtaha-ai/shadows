//! Agent validation, normalized replay and stored metadata through the owner API.
use core_agents::{AgentInput, Agents, AgentsError};
use core_db::Storage;
use core_projects::Projects;
use core_providers::{ProviderInput, Providers, ProvidersError};
use core_secrets::{SecretKey, Secrets};
use std::sync::Arc;

struct World {
    storage: Arc<Storage>,
    agents: Arc<Agents>,
    secrets: Arc<Secrets>,
    providers: Arc<Providers>,
    _tmp: tempfile::TempDir,
}

async fn seeded() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&tmp.path().join("test.db")).await.unwrap());
    let secrets = Secrets::new(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
    let providers = Providers::new(storage.clone(), secrets.clone());
    let input: ProviderInput = serde_json::from_value(serde_json::json!({
        "name":"Provider", "base_url":"https://example.com/anthropic",
        "models":[{"id":"model-a"},{"id":"model-b"}]
    }))
    .unwrap();
    providers
        .create_provider("p".into(), input, None)
        .await
        .unwrap();
    let agents = Agents::new(
        storage.clone(),
        providers.clone(),
        secrets.clone(),
        Projects::new(storage.clone()),
        Some(tmp.path().join("home")),
    );
    World {
        _tmp: tmp,
        storage,
        agents,
        secrets,
        providers,
    }
}

fn agent(name: &str) -> AgentInput {
    AgentInput {
        character_color: None,
        description: None,
        instructions: None,
        outfit: None,
        name: name.into(),
        provider: "provider".into(),
        default_model: "model-a".into(),
    }
}

#[tokio::test]
async fn agent_default_must_be_a_provider_model() {
    let w = seeded().await;
    let mut input = agent("Work");
    input.default_model = "missing".into();
    assert!(matches!(
        w.agents.create_agent("a".into(), input).await,
        Err(AgentsError::Invalid(_))
    ));

    w.storage.close().await.unwrap();
}

async fn colored_agent(
    w: &World,
    color: &str,
    command: &str,
) -> Result<core_agents::Agent, AgentsError> {
    let input = serde_json::from_value(serde_json::json!({"name":"Work", "provider":"provider",
        "default_model":"model-a", "character_color":color}))
    .unwrap();
    w.agents.create_agent(command.into(), input).await
}

#[tokio::test]
async fn color_id_shape_is_checked() {
    let w = seeded().await;
    for (i, color) in [
        "",
        "Blue",
        "1blue",
        "-blue",
        "blue red",
        "blue_2",
        "b\n",
        "a".repeat(33).as_str(),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(matches!(
            colored_agent(&w, color, &format!("c{i}")).await,
            Err(AgentsError::Invalid(_))
        ));
    }

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn update_without_color_keeps_it() {
    let w = seeded().await;
    colored_agent(&w, "future-color", "a").await.unwrap();
    let a = w
        .agents
        .update_agent("u".into(), "work", agent("Work"))
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(a).unwrap()["character_color"],
        "future-color"
    );
    let explicit = serde_json::from_value(serde_json::json!({"name":"Work", "provider":"provider",
        "default_model":"model-a", "character_color":"future-color"}))
    .unwrap();
    w.agents
        .update_agent("u".into(), "work", explicit)
        .await
        .unwrap();
    let different =
        serde_json::from_value(serde_json::json!({"name":"Work", "provider":"provider",
        "default_model":"model-a", "character_color":"other-color"}))
        .unwrap();
    assert!(matches!(
        w.agents.update_agent("u".into(), "work", different).await,
        Err(AgentsError::Storage(core_db::StorageError::CommandConflict))
    ));

    w.storage.close().await.unwrap();
}

fn provider(name: &str) -> ProviderInput {
    serde_json::from_value(serde_json::json!({
        "name": name, "base_url":"https://example.com/anthropic",
        "models":[{"id":"model-a"},{"id":"model-b"}]
    }))
    .unwrap()
}
#[tokio::test]
async fn provider_in_use_cannot_be_deleted() {
    let w = seeded().await;
    w.agents
        .create_agent("a".into(), agent("Work"))
        .await
        .unwrap();
    assert!(matches!(
        w.agents.delete_provider("d".into(), "provider").await,
        Err(AgentsError::ProviderInUse(_))
    ));

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn removing_an_agents_default_model_is_refused() {
    let w = seeded().await;
    w.agents
        .create_agent("a".into(), agent("Work"))
        .await
        .unwrap();
    let mut input = provider("Provider");
    input.models = vec![core_providers::ProviderModelInput {
        id: "model-b".into(),
        context_window: None,
    }];
    assert!(matches!(
        w.agents
            .update_provider("u".into(), "provider", input, None)
            .await,
        Err(AgentsError::ProviderInUse(_))
    ));

    w.storage.close().await.unwrap();
}

const ADDRESS: &str = "https://example.com/anthropic";
const OTHER: &str = "https://other.example";
const KEY: &str = "synthetic-provider-key";

fn provider_at(base_url: &str) -> ProviderInput {
    ProviderInput {
        base_url: Some(base_url.into()),
        ..provider("Provider")
    }
}

/// A provider saved at `ADDRESS` with `KEY`.
async fn keyed() -> World {
    let w = seeded().await;
    w.providers
        .set_key("k".into(), "provider", KEY)
        .await
        .unwrap();
    w
}

/// The address an opening would use holds `url`, with `key` to send there.
async fn assert_pair(w: &World, url: &str, key: Option<&str>) {
    let (provider, stored) = w.providers.provider_with_key("provider").await.unwrap();
    assert_eq!(provider.base_url, url);
    assert!(stored.as_deref() == key, "{url} holds another key");
}

async fn save(
    w: &World,
    id: &str,
    input: ProviderInput,
    key: Option<&str>,
) -> Result<core_providers::Provider, AgentsError> {
    w.agents
        .update_provider(id.into(), "provider", input, key.map(Into::into))
        .await
}

fn refuses_the_key(result: Result<core_providers::Provider, AgentsError>) -> bool {
    matches!(result, Err(AgentsError::Provider(ProvidersError::InvalidField { field, .. }))
        if field == "api_key")
}

#[tokio::test]
async fn a_new_address_needs_its_own_key() {
    let w = keyed().await;
    // The same address keeps the key, whatever else the save changes.
    let mut renamed = provider_at(&format!(" {ADDRESS} "));
    renamed.name = Some("Renamed".into());
    assert!(save(&w, "rename", renamed, None).await.unwrap().key_set);
    assert_pair(&w, ADDRESS, Some(KEY)).await;

    let region: ProviderInput = serde_json::from_value(serde_json::json!({
        "preset":"minimax-china", "models":[{"id":"model-a"},{"id":"model-b"}]
    }))
    .unwrap();
    for elsewhere in [provider_at(OTHER), region] {
        assert!(refuses_the_key(save(&w, "move", elsewhere, None).await));
        assert_pair(&w, ADDRESS, Some(KEY)).await;
        let kept = w.providers.provider("provider").await.unwrap();
        assert_eq!((kept.name.as_str(), kept.preset), ("Renamed", None));
    }

    // Only the person removes a key; then the address moves without one.
    w.providers
        .remove_key("remove".into(), "provider")
        .await
        .unwrap();
    // The refused id was not recorded, so it still names this save.
    let moved = save(&w, "move", provider_at(OTHER), None).await.unwrap();
    assert!(!moved.key_set);
    assert_pair(&w, OTHER, None).await;

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn one_command_saves_an_address_with_its_key() {
    let w = keyed().await;
    let saved = save(&w, "move", provider_at(OTHER), Some("synthetic-new-key"))
        .await
        .unwrap();
    assert!(saved.key_set);
    assert!(!serde_json::to_string(&saved).unwrap().contains("synthetic"));
    assert_pair(&w, OTHER, Some("synthetic-new-key")).await;

    // A replay answers without writing again, and the id covers the key as well as the input.
    save(&w, "back", provider_at(ADDRESS), Some(KEY))
        .await
        .unwrap();
    save(&w, "move", provider_at(OTHER), Some("synthetic-new-key"))
        .await
        .unwrap();
    assert_pair(&w, ADDRESS, Some(KEY)).await;
    for (url, key) in [
        (OTHER, Some(KEY)),
        (OTHER, None),
        (ADDRESS, Some("synthetic-new-key")),
    ] {
        assert!(matches!(
            save(&w, "move", provider_at(url), key).await,
            Err(AgentsError::Storage(core_db::StorageError::CommandConflict))
        ));
    }

    let recorded: Vec<(String, String)> =
        sqlx::query_as("SELECT request_fingerprint, outcome_ref FROM command_record")
            .fetch_all(w.storage.reader())
            .await
            .unwrap();
    assert!(
        !recorded.iter().any(
            |(request, outcome)| request.contains("synthetic") || outcome.contains("synthetic")
        )
    );

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn a_refused_save_keeps_the_address_and_its_key() {
    let w = keyed().await;
    w.agents
        .create_agent("a".into(), agent("Work"))
        .await
        .unwrap();
    let mut without_default = provider_at(OTHER);
    without_default.models.remove(0);
    for (input, key) in [
        (without_default, "synthetic-new-key"),
        (provider_at(OTHER), " "),
        (provider_at("http://other.example"), "synthetic-new-key"),
    ] {
        assert!(save(&w, "refused", input, Some(key)).await.is_err());
        assert_pair(&w, ADDRESS, Some(KEY)).await;
    }
    // Nothing was recorded under the refused id either.
    save(&w, "refused", provider_at(ADDRESS), None)
        .await
        .unwrap();

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn concurrent_saves_end_with_one_address_and_its_own_key() {
    let w = keyed().await;
    for turn in 0..10 {
        let (one, two) = (format!("one-{turn}"), format!("two-{turn}"));
        let (first, second) = tokio::join!(
            save(
                &w,
                &one,
                provider_at("https://one.example"),
                Some("synthetic-one"),
            ),
            save(
                &w,
                &two,
                provider_at("https://two.example"),
                Some("synthetic-two"),
            ),
        );
        first.unwrap();
        second.unwrap();
        let (provider, key) = w.providers.provider_with_key("provider").await.unwrap();
        let own = match provider.base_url.as_str() {
            "https://one.example" => "synthetic-one",
            "https://two.example" => "synthetic-two",
            other => panic!("an unsaved address: {other}"),
        };
        assert!(key.as_deref() == Some(own));
    }

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn delete_provider_removes_its_key() {
    let w = seeded().await;
    w.providers
        .set_key("s".into(), "provider", "synthetic")
        .await
        .unwrap();
    w.agents
        .delete_provider("d".into(), "provider")
        .await
        .unwrap();
    assert!(!w.secrets.provider_key_set("provider").await.unwrap());

    w.storage.close().await.unwrap();
}

fn profile(fields: serde_json::Value) -> AgentInput {
    let mut input = serde_json::json!({"name":"Work", "provider":"provider",
        "default_model":"model-a"});
    input
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    serde_json::from_value(input).unwrap()
}

async fn sql(w: &World, statement: &'static str, slug: &'static str) {
    w.storage
        .write_txn(move |conn| {
            Box::pin(async move {
                sqlx::query(statement).bind(slug).execute(conn).await?;
                Ok(())
            })
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn description_is_one_trimmed_line_of_200() {
    let w = seeded().await;
    let long = "é".repeat(200);
    let a = w
        .agents
        .create_agent(
            "a".into(),
            profile(serde_json::json!({"description": format!(" {long} ")})),
        )
        .await
        .unwrap();
    assert_eq!(a.description, long);
    for (i, bad) in ["é".repeat(201), "one\ntwo".into(), "one\rtwo".into()]
        .into_iter()
        .enumerate()
    {
        let input = profile(serde_json::json!({"description": bad}));
        assert!(matches!(
            w.agents.create_agent(format!("b{i}"), input).await,
            Err(AgentsError::Invalid(_))
        ));
    }

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn instructions_are_bounded_and_refuse_nul() {
    let w = seeded().await;
    let full = "x".repeat(32 * 1024);
    let a = w
        .agents
        .create_agent(
            "a".into(),
            profile(serde_json::json!({"instructions": full})),
        )
        .await
        .unwrap();
    assert_eq!(a.instructions.len(), 32 * 1024);
    for (i, bad) in ["x".repeat(32 * 1024 + 1), "a\0b".into()]
        .into_iter()
        .enumerate()
    {
        let input = profile(serde_json::json!({"instructions": bad}));
        assert!(matches!(
            w.agents.create_agent(format!("b{i}"), input).await,
            Err(AgentsError::Invalid(_))
        ));
    }

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn instructions_equal_to_the_template_are_stored_empty() {
    let w = seeded().await;
    let template = w.agents.instructions_template();
    let a = w
        .agents
        .create_agent(
            "a".into(),
            profile(serde_json::json!({"instructions": template})),
        )
        .await
        .unwrap();
    assert_eq!(a.instructions, "");
    let home = w.agents.home_instructions(&a.slug).await.unwrap();
    assert_eq!(home, Some(format!("Your name is Work.\n\n{template}")));

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn outfit_shape_is_checked_and_unknown_is_kept() {
    let w = seeded().await;
    let a = w
        .agents
        .create_agent(
            "a".into(),
            profile(serde_json::json!({"outfit": "future-hat-2"})),
        )
        .await
        .unwrap();
    assert_eq!(a.outfit, "future-hat-2");
    for (i, bad) in ["", "Hat", "1hat", "a_b", &"a".repeat(33)]
        .into_iter()
        .enumerate()
    {
        let input = profile(serde_json::json!({"outfit": bad}));
        assert!(matches!(
            w.agents.create_agent(format!("b{i}"), input).await,
            Err(AgentsError::Invalid(_))
        ));
    }

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn update_without_profile_fields_keeps_them() {
    let w = seeded().await;
    let fields = serde_json::json!({"description":"d","instructions":"mine","outfit":"hat"});
    w.agents
        .create_agent("a".into(), profile(fields))
        .await
        .unwrap();
    let a = w
        .agents
        .update_agent("u".into(), "work", agent("Work"))
        .await
        .unwrap();
    assert_eq!(
        (a.description.as_str(), a.instructions.as_str()),
        ("d", "mine")
    );
    assert_eq!(a.outfit, "hat");

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn home_instructions_import_once_and_never_again() {
    let w = seeded().await;
    let home = w._tmp.path().join("home/profiles");
    for (name, file) in [
        ("Mine", Some("custom")),
        ("Gone", None),
        ("Same", Some("T")),
    ] {
        w.agents
            .create_agent(name.into(), agent(name))
            .await
            .unwrap();
        let slug: &'static str = Box::leak(name.to_lowercase().into_boxed_str());
        sql(
            &w,
            "UPDATE aylul_agent SET instructions=NULL WHERE slug=?",
            slug,
        )
        .await;
        let path = home.join(slug).join("CLAUDE.md");
        assert!(!path.exists(), "the opening owns CLAUDE.md creation");
        match file {
            Some("T") => std::fs::write(&path, w.agents.instructions_template()).unwrap(),
            Some(text) => std::fs::write(&path, text).unwrap(),
            None => {}
        }
    }
    assert!(
        w.agents
            .import_home_instructions()
            .await
            .unwrap()
            .is_empty()
    );
    let text = |slug: &'static str| {
        let agents = w.agents.clone();
        async move { agents.agent(slug).await.unwrap().instructions }
    };
    assert_eq!(text("mine").await, "custom");
    assert_eq!(text("gone").await, "");
    assert_eq!(text("same").await, "");
    assert!(w.agents.home_instructions("gone").await.unwrap().is_some());
    std::fs::write(home.join("mine/CLAUDE.md"), "changed").unwrap();
    assert!(
        w.agents
            .import_home_instructions()
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(text("mine").await, "custom");

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn an_unreadable_home_file_stays_unimported() {
    let w = seeded().await;
    w.agents
        .create_agent("a".into(), agent("Work"))
        .await
        .unwrap();
    sql(
        &w,
        "UPDATE aylul_agent SET instructions=NULL WHERE slug=?",
        "work",
    )
    .await;
    let path = w._tmp.path().join("home/profiles/work/CLAUDE.md");
    std::fs::write(&path, [0xff, 0xfe, 0x41]).unwrap();
    assert_eq!(w.agents.import_home_instructions().await.unwrap(), ["work"]);
    assert_eq!(w.agents.home_instructions("work").await.unwrap(), None);
    std::fs::write(&path, "a\0b").unwrap();
    assert_eq!(w.agents.import_home_instructions().await.unwrap(), ["work"]);

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn home_instructions_open_with_the_name_and_role() {
    let w = seeded().await;
    w.agents
        .create_agent(
            "c".into(),
            profile(serde_json::json!({
                "description": "Finds sources", "instructions": "Check carefully."
            })),
        )
        .await
        .unwrap();
    assert_eq!(
        w.agents.home_instructions("work").await.unwrap().unwrap(),
        "Your name is Work.\nYour role: Finds sources.\n\nCheck carefully."
    );
    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn an_empty_description_writes_no_role_line() {
    let w = seeded().await;
    w.agents
        .create_agent("c".into(), agent("Work"))
        .await
        .unwrap();
    let text = w.agents.home_instructions("work").await.unwrap().unwrap();
    assert_eq!(
        text,
        format!("Your name is Work.\n\n{}", w.agents.instructions_template())
    );
    w.storage.close().await.unwrap();
}
