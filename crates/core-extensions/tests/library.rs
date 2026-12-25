//! Immutable library import and replay through the owner's public API.
use core_agents::{AgentInput, Agents};
use core_db::{self as testing, Storage};
use core_extensions::{ExtensionKind, Extensions, ExtensionsError};
use core_projects::Projects;
use core_providers::{ProviderInput, Providers};
use core_secrets::{SecretKey, Secrets};
use serde_json::json;
use std::sync::Arc;

struct World {
    storage: Arc<Storage>,
    extensions: Arc<Extensions>,
    secrets: Arc<Secrets>,
    agents: Arc<Agents>,
    _tmp: tempfile::TempDir,
}

async fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("home");
    let storage = Arc::new(Storage::open(&tmp.path().join("test.db")).await.unwrap());
    let secrets = Secrets::new(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
    let providers = Providers::new(storage.clone(), secrets.clone());
    let input: ProviderInput = serde_json::from_value(json!({
        "name":"Provider", "base_url":"https://example.com/anthropic",
        "models":[{"id":"model"}]
    }))
    .unwrap();
    providers
        .create_provider("provider".into(), input)
        .await
        .unwrap();
    let agents = Agents::new(
        storage.clone(),
        providers,
        secrets.clone(),
        Projects::new(storage.clone()),
        Some(root.clone()),
    );
    agents
        .create_agent(
            "agent".into(),
            AgentInput {
                name: "AYLUL".into(),
                provider: "provider".into(),
                default_model: "model".into(),
                character_color: None,
                description: None,
                instructions: None,
                outfit: None,
                engine: None,
            },
        )
        .await
        .unwrap();
    World {
        extensions: Extensions::new(storage.clone(), secrets.clone(), agents.clone(), Some(root)),
        agents,
        secrets,
        storage,
        _tmp: tmp,
    }
}

fn source(w: &World, kind: ExtensionKind, name: &str) -> std::path::PathBuf {
    let path = w._tmp.path().join(format!("source-{name}"));
    std::fs::create_dir_all(&path).unwrap();
    match kind {
        ExtensionKind::Skill => std::fs::write(
            path.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: Test greeting\n---\nsay hi\n"),
        )
        .unwrap(),
        ExtensionKind::Plugin => {
            std::fs::create_dir_all(path.join(".claude-plugin")).unwrap();
            std::fs::create_dir_all(path.join("commands")).unwrap();
            std::fs::write(
                path.join(".claude-plugin/plugin.json"),
                json!({
                "name":name,"description":"Test greeting","version":"1.0.0"})
                .to_string(),
            )
            .unwrap();
            std::fs::write(
                path.join("commands/hello.md"),
                "---\ndescription: Test greeting\n---\nsay hi\n",
            )
            .unwrap();
        }
        ExtensionKind::Mcp => panic!("MCP items have no folder"),
    }
    path
}

#[tokio::test]
async fn bundled_items_import_once_at_start() {
    let w = world().await;
    w.extensions.import_bundled().await.unwrap();
    let library = w.extensions.extensions().await.unwrap();
    assert_eq!(library.skills.len(), 1);
    let skill = &library.skills[0];
    assert_eq!(skill.name, "aylul-hello");
    assert!(skill.bundled);
    let text = std::fs::read_to_string(
        w._tmp
            .path()
            .join("home/library")
            .join(&skill.id)
            .join("SKILL.md"),
    )
    .unwrap();
    assert!(text.contains("name: aylul-hello"));
}

#[tokio::test]
async fn bundled_staging_does_not_overwrite_linked_files() {
    use sha2::{Digest, Sha256};
    let w = world().await;
    let bytes = include_bytes!("../assets/library/skills/aylul-hello/SKILL.md");
    let relative = "SKILL.md";
    let mut hash = Sha256::new();
    hash.update((relative.len() as u64).to_le_bytes());
    hash.update(relative.as_bytes());
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
    let stage = w
        ._tmp
        .path()
        .join("home/.bundled-stage")
        .join(format!("skill-aylul-hello-{:x}", hash.finalize()));
    std::fs::create_dir_all(&stage).unwrap();
    let victim = w._tmp.path().join("outside-home.txt");
    std::fs::write(&victim, "keep this file").unwrap();
    std::fs::hard_link(&victim, stage.join("SKILL.md")).unwrap();
    w.extensions.import_bundled().await.unwrap();
    assert_eq!(std::fs::read_to_string(victim).unwrap(), "keep this file");
}

#[tokio::test]
async fn bundled_staging_does_not_follow_a_linked_parent() {
    let w = world().await;
    let outside = w._tmp.path().join("outside-home");
    std::fs::create_dir(&outside).unwrap();
    let stage = w._tmp.path().join("home").join(".bundled-stage");
    #[cfg(windows)]
    {
        let output = std::process::Command::new("cmd.exe")
            .args(["/C", "mklink", "/J"])
            .arg(&stage)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, &stage).unwrap();
    let result = w.extensions.import_bundled().await;
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    result.unwrap();
}

#[tokio::test]
async fn a_restart_replays_the_bundled_import() {
    let w = world().await;
    w.extensions.import_bundled().await.unwrap();
    let first = w.extensions.extensions().await.unwrap().skills[0]
        .id
        .clone();
    let restart = Extensions::new(
        w.storage.clone(),
        w.secrets.clone(),
        w.agents.clone(),
        Some(w._tmp.path().join("home")),
    );
    restart.import_bundled().await.unwrap();
    let skills = restart.extensions().await.unwrap().skills;
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].id, first);
}

#[tokio::test]
async fn a_deleted_bundled_item_is_declined() {
    let w = world().await;
    w.extensions.import_bundled().await.unwrap();
    let item = w.extensions.extensions().await.unwrap().skills.remove(0);
    w.extensions
        .delete_extension("delete-bundled".into(), ExtensionKind::Skill, &item.id)
        .await
        .unwrap();
    w.extensions.import_bundled().await.unwrap();
    assert!(w.extensions.extensions().await.unwrap().skills.is_empty());
    let declined: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM aylul_extension_declined WHERE kind='skill' AND name='aylul-hello'",
    )
    .fetch_one(w.storage.reader())
    .await
    .unwrap();
    assert_eq!(declined, 1);
}

#[tokio::test]
async fn a_bundled_item_starts_switched_off() {
    let w = world().await;
    w.extensions.import_bundled().await.unwrap();
    let items = w.extensions.agent_extensions("aylul").await.unwrap().skills;
    assert_eq!(items.len(), 1);
    assert!(!items[0].enabled);
}

#[tokio::test]
async fn no_aylul_configuration_imports_nothing() {
    let w = world().await;
    let unconfigured =
        Extensions::new(w.storage.clone(), w.secrets.clone(), w.agents.clone(), None);
    unconfigured.import_bundled().await.unwrap();
    assert!(unconfigured.extensions().await.unwrap().skills.is_empty());
    assert!(!w._tmp.path().join("home/.bundled-stage").exists());
}

#[tokio::test]
async fn extension_import_copies_and_redacts_source() {
    let w = world().await;
    for (kind, name) in [
        (ExtensionKind::Skill, "demo-skill"),
        (ExtensionKind::Plugin, "demo-plugin"),
    ] {
        let path = source(&w, kind, name);
        let item = w
            .extensions
            .add_extension(name.into(), kind, &path)
            .await
            .unwrap();
        assert!(uuid::Uuid::parse_str(&item.id).is_ok());
        assert_eq!(item.name, name);
        assert!(
            !serde_json::to_string(&item)
                .unwrap()
                .contains(path.to_str().unwrap())
        );
        std::fs::remove_dir_all(&path).unwrap();
        assert!(w._tmp.path().join("home/library").join(&item.id).exists());
    }
    let library = serde_json::to_value(w.extensions.extensions().await.unwrap()).unwrap();
    assert!(library["skills"][0].get("enabled").is_none());
    let view = serde_json::to_value(w.extensions.agent_extensions("aylul").await.unwrap()).unwrap();
    assert_eq!(view["skills"][0]["enabled"], false);
    let records: Vec<String> = sqlx::query_scalar("SELECT outcome_ref FROM command_record")
        .fetch_all(w.storage.reader())
        .await
        .unwrap();
    assert!(
        records
            .iter()
            .all(|s| !s.contains(w._tmp.path().to_str().unwrap()))
    );

    w.storage.close().await.unwrap();
}

/// Copying an extension does not hold the database's writer: a write made while the copy
/// runs finishes before the import does.
#[tokio::test]
async fn an_import_copies_without_holding_the_writer() {
    let w = Arc::new(world().await);
    let path = source(&w, ExtensionKind::Skill, "big-skill");
    let chunk = vec![b'x'; 1024 * 1024];
    for n in 0..60 {
        std::fs::write(path.join(format!("part-{n}.bin")), &chunk).unwrap();
    }
    let library = w._tmp.path().join("home/library");
    let importer = w.clone();
    let import_path = path.clone();
    let import = tokio::spawn(async move {
        importer
            .extensions
            .add_extension("big".into(), ExtensionKind::Skill, &import_path)
            .await
    });
    let copying = |dir: &std::path::Path| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".import-"))
    };
    for _ in 0..2000 {
        if copying(&library) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    assert!(copying(&library), "the copy never began");
    w.storage
        .write_txn(|conn| {
            Box::pin(async move {
                sqlx::query("CREATE TABLE IF NOT EXISTS unrelated_write (x INTEGER)")
                    .execute(&mut *conn)
                    .await?;
                Ok(())
            })
        })
        .await
        .unwrap();
    assert!(
        !import.is_finished(),
        "the write waited for the whole import"
    );
    let item = import.await.unwrap().unwrap();
    assert!(library.join(&item.id).exists());
}

/// A copy a crash cut short leaves an `.import-` folder; the next start removes it and keeps
/// every published item.
#[tokio::test]
async fn a_start_removes_an_unfinished_import() {
    let w = world().await;
    let path = source(&w, ExtensionKind::Skill, "kept-skill");
    let kept = w
        .extensions
        .add_extension("kept".into(), ExtensionKind::Skill, &path)
        .await
        .unwrap();
    let library = w._tmp.path().join("home/library");
    let leftover = library.join(".import-00000000-0000-0000-0000-000000000000");
    std::fs::create_dir_all(leftover.join("half")).unwrap();
    w.extensions.import_bundled().await.unwrap();
    assert!(!leftover.exists(), "the unfinished copy is gone");
    assert!(library.join(&kept.id).exists(), "a published item stays");
    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn extension_commands_replay_and_conflict() {
    let w = world().await;
    let src = source(&w, ExtensionKind::Skill, "replay-skill");
    let item = w
        .extensions
        .add_extension("add".into(), ExtensionKind::Skill, &src)
        .await
        .unwrap();
    let mut writes = testing::DatabaseWrites::observe(&w.storage).await.unwrap();
    w.extensions
        .set_agent_extension(
            "toggle".into(),
            "aylul",
            ExtensionKind::Skill,
            &item.id,
            true,
        )
        .await
        .unwrap();
    let before = writes.version().await.unwrap();
    w.extensions
        .set_agent_extension(
            "toggle".into(),
            "aylul",
            ExtensionKind::Skill,
            &item.id,
            true,
        )
        .await
        .unwrap();
    assert_eq!(before, writes.version().await.unwrap());
    assert!(matches!(
        w.extensions
            .set_agent_extension(
                "toggle".into(),
                "aylul",
                ExtensionKind::Skill,
                &item.id,
                false
            )
            .await,
        Err(ExtensionsError::Storage(
            core_db::StorageError::CommandConflict
        ))
    ));
    w.extensions
        .delete_extension("delete".into(), ExtensionKind::Skill, &item.id)
        .await
        .unwrap();
    w.extensions
        .delete_extension("delete".into(), ExtensionKind::Skill, &item.id)
        .await
        .unwrap();
    std::fs::remove_dir_all(&src).unwrap();
    assert_eq!(
        w.extensions
            .add_extension("add".into(), ExtensionKind::Skill, &src)
            .await
            .unwrap()
            .id,
        item.id
    );
    assert!(
        w.extensions
            .add_extension("add".into(), ExtensionKind::Plugin, &src)
            .await
            .is_err()
    );
    assert!(
        w.extensions
            .add_extension(
                "add".into(),
                ExtensionKind::Skill,
                &src.with_file_name("different")
            )
            .await
            .is_err()
    );

    drop(writes);
    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn extension_input_is_contained() {
    let w = world().await;
    let invalid = w._tmp.path().join("invalid");
    std::fs::create_dir(&invalid).unwrap();
    assert!(
        w.extensions
            .add_extension("invalid".into(), ExtensionKind::Skill, &invalid)
            .await
            .is_err()
    );
    let src = source(&w, ExtensionKind::Skill, "bounded-skill");
    let i = w
        .extensions
        .add_extension("ok".into(), ExtensionKind::Skill, &src)
        .await
        .unwrap();
    assert!(matches!(
        w.extensions
            .add_extension("duplicate".into(), ExtensionKind::Skill, &src)
            .await,
        Err(ExtensionsError::NameConflict)
    ));
    assert!(matches!(
        w.extensions
            .set_agent_extension(
                "wrong-kind".into(),
                "aylul",
                ExtensionKind::Plugin,
                &i.id,
                true
            )
            .await,
        Err(ExtensionsError::NotFound)
    ));
    let oversized = source(&w, ExtensionKind::Skill, "oversized-skill");
    let file = std::fs::File::create(oversized.join("large")).unwrap();
    file.set_len(64 * 1024 * 1024 + 1).unwrap();
    assert!(
        w.extensions
            .add_extension("large".into(), ExtensionKind::Skill, &oversized)
            .await
            .is_err()
    );
    assert!(
        w.extensions
            .add_extension("ancestor".into(), ExtensionKind::Skill, w._tmp.path())
            .await
            .is_err()
    );
    assert_eq!(w.extensions.extensions().await.unwrap().skills.len(), 1);
    #[cfg(windows)]
    {
        let junction = w._tmp.path().join("linked-source");
        let mut process = shadows_process::spawn(shadows_process::ProcessSpec {
            executable: std::env::var_os("ComSpec")
                .expect("Windows command processor")
                .into(),
            args: vec![
                "/c".into(),
                "mklink".into(),
                "/J".into(),
                junction.to_string_lossy().into_owned(),
                src.to_string_lossy().into_owned(),
            ],
            cwd: w._tmp.path().into(),
            env: vec![],
            capture_stdout: false,
            pipe_stdin: false,
        })
        .unwrap();
        assert!(process.wait().await.unwrap().success());
        assert!(
            w.extensions
                .add_extension("junction".into(), ExtensionKind::Skill, &junction)
                .await
                .is_err()
        );
        std::fs::remove_dir(&junction).unwrap();
        assert!(src.join("SKILL.md").exists());
    }

    w.storage.close().await.unwrap();
}

#[tokio::test]
async fn mcp_item_is_configuration_with_write_only_values() {
    let w = world().await;
    let input = serde_json::from_value(json!({
        "name": "github", "transport": {"type": "http", "url": "https://example.com/mcp",
            "headers": [{"name": "Authorization", "value": "synthetic-secret"}]}
    }))
    .unwrap();
    let item = w.extensions.add_mcp("mcp-add".into(), input).await.unwrap();
    let out = serde_json::to_string(&item).unwrap();
    assert!(out.contains("Authorization"));
    assert!(!out.contains("synthetic-secret"));
    assert_eq!(w.extensions.extensions().await.unwrap().mcp.len(), 1);
}

fn mcp_input(name: &str, values: serde_json::Value) -> core_extensions::McpInput {
    serde_json::from_value(json!({"name":name,"transport":{
        "type":"stdio","command":"server","args":["--test"],"env":values}}))
    .unwrap()
}

fn rules(entries: &[(&str, &str)]) -> Vec<core_extensions::ToolRuleEntry> {
    serde_json::from_value(json!(
        entries
            .iter()
            .map(|(tool, rule)| { json!({"tool":tool,"rule":rule}) })
            .collect::<Vec<_>>()
    ))
    .unwrap()
}

async fn rule_item(w: &World) -> String {
    w.extensions
        .add_mcp("rule-item".into(), mcp_input("docs", json!([])))
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn rules_are_per_agent() {
    let w = world().await;
    let id = rule_item(&w).await;
    let agents = Agents::new(
        w.storage.clone(),
        Providers::new(w.storage.clone(), w.secrets.clone()),
        w.secrets.clone(),
        Projects::new(w.storage.clone()),
        Some(w._tmp.path().join("home")),
    );
    agents
        .create_agent(
            "second-agent".into(),
            AgentInput {
                name: "Other".into(),
                provider: "provider".into(),
                default_model: "model".into(),
                character_color: None,
                description: None,
                instructions: None,
                outfit: None,
                engine: None,
            },
        )
        .await
        .unwrap();
    w.extensions
        .set_tool_rules("set".into(), "aylul", &id, rules(&[("read", "allow")]))
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(w.extensions.tool_rules("aylul", &id).await.unwrap()).unwrap(),
        json!([{"tool":"read","rule":"allow"}])
    );
    assert!(
        w.extensions
            .tool_rules("other", &id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn ask_stores_no_row() {
    let w = world().await;
    let id = rule_item(&w).await;
    let out = w
        .extensions
        .set_tool_rules(
            "set".into(),
            "aylul",
            &id,
            rules(&[("read", "allow"), ("write", "ask")]),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(out).unwrap(),
        json!([{"tool":"read","rule":"allow"}])
    );
    w.extensions
        .set_tool_rules("ask".into(), "aylul", &id, rules(&[("read", "ask")]))
        .await
        .unwrap();
    assert!(
        w.extensions
            .tool_rules("aylul", &id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn rules_survive_switching_off() {
    let w = world().await;
    let id = rule_item(&w).await;
    w.extensions
        .set_tool_rules("set".into(), "aylul", &id, rules(&[("read", "deny")]))
        .await
        .unwrap();
    for (command, enabled) in [("off", false), ("on", true)] {
        w.extensions
            .set_agent_extension(command.into(), "aylul", ExtensionKind::Mcp, &id, enabled)
            .await
            .unwrap();
    }
    assert_eq!(
        serde_json::to_value(w.extensions.tool_rules("aylul", &id).await.unwrap()).unwrap(),
        json!([{"tool":"read","rule":"deny"}])
    );
}

#[tokio::test]
async fn deleting_the_item_or_agent_removes_rules() {
    let w = world().await;
    let id = rule_item(&w).await;
    w.extensions
        .set_tool_rules("set".into(), "aylul", &id, rules(&[("read", "allow")]))
        .await
        .unwrap();
    w.extensions
        .delete_extension("delete".into(), ExtensionKind::Mcp, &id)
        .await
        .unwrap();
    let id = w
        .extensions
        .add_mcp("again".into(), mcp_input("docs", json!([])))
        .await
        .unwrap()
        .id;
    assert!(
        w.extensions
            .tool_rules("aylul", &id)
            .await
            .unwrap()
            .is_empty()
    );
    w.extensions
        .set_tool_rules("set2".into(), "aylul", &id, rules(&[("read", "allow")]))
        .await
        .unwrap();
    w.storage
        .write_txn_as(|conn| {
            Box::pin(async move { Extensions::remove_agent_in(conn, "aylul").await })
        })
        .await
        .unwrap();
    assert!(
        w.extensions
            .tool_rules("aylul", &id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn tool_rule_input_is_checked() {
    let w = world().await;
    let id = rule_item(&w).await;
    for tool in [
        "".to_owned(),
        "bad name".into(),
        "x".repeat(129),
        "a*".into(),
    ] {
        assert!(matches!(
            w.extensions
                .set_tool_rules(
                    uuid::Uuid::new_v4().to_string(),
                    "aylul",
                    &id,
                    rules(&[(&tool, "allow")])
                )
                .await,
            Err(ExtensionsError::Invalid(_))
        ));
    }
    assert!(matches!(
        w.extensions
            .set_tool_rules(
                "dup".into(),
                "aylul",
                &id,
                rules(&[("read", "allow"), ("read", "deny")])
            )
            .await,
        Err(ExtensionsError::Invalid(_))
    ));
    assert!(matches!(
        w.extensions
            .set_tool_rules("missing".into(), "aylul", "missing", vec![])
            .await,
        Err(ExtensionsError::NotFound)
    ));
    assert!(
        w.extensions
            .set_tool_rules("no-agent".into(), "absent", &id, vec![])
            .await
            .is_err()
    );
}

#[tokio::test]
async fn tool_rules_replay_and_conflict() {
    let w = world().await;
    let id = rule_item(&w).await;
    let first = w
        .extensions
        .set_tool_rules(
            "set".into(),
            "aylul",
            &id,
            rules(&[("write", "deny"), ("read", "allow")]),
        )
        .await
        .unwrap();
    w.extensions
        .set_tool_rules("other".into(), "aylul", &id, vec![])
        .await
        .unwrap();
    let replay = w
        .extensions
        .set_tool_rules(
            "set".into(),
            "aylul",
            &id,
            rules(&[("read", "allow"), ("write", "deny")]),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(first).unwrap(),
        serde_json::to_value(replay).unwrap()
    );
    assert!(
        w.extensions
            .tool_rules("aylul", &id)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        w.extensions
            .set_tool_rules("set".into(), "aylul", &id, vec![])
            .await,
        Err(ExtensionsError::Storage(
            core_db::StorageError::CommandConflict
        ))
    ));
}

#[tokio::test]
async fn opening_snapshot_carries_rules_of_switched_on_items() {
    let w = world().await;
    let id = rule_item(&w).await;
    w.extensions
        .set_tool_rules("set".into(), "aylul", &id, rules(&[("read", "deny")]))
        .await
        .unwrap();
    assert!(
        w.extensions
            .opening_snapshot("aylul")
            .await
            .unwrap()
            .mcp
            .is_empty()
    );
    w.extensions
        .set_agent_extension("on".into(), "aylul", ExtensionKind::Mcp, &id, true)
        .await
        .unwrap();
    let snapshot = w.extensions.opening_snapshot("aylul").await.unwrap();
    let core_extensions::McpServerConfig::Stdio { rules, .. } = &snapshot.mcp[0] else {
        panic!("expected stdio");
    };
    assert_eq!(
        serde_json::to_value(rules).unwrap(),
        json!([{"tool":"read","rule":"deny"}])
    );
}

/// The first Node start on a cold Windows runner can outlast the 10-second listing limit,
/// so every stdio test waits for one start that is not measured.
async fn warm_node() {
    static WARM: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    WARM.get_or_init(|| async {
        let mut node = shadows_process::spawn(shadows_process::ProcessSpec {
            executable: "node".into(),
            args: vec!["-e".into(), String::new()],
            cwd: std::env::temp_dir(),
            env: std::env::vars().collect(),
            capture_stdout: false,
            pipe_stdin: false,
        })
        .unwrap();
        assert!(node.wait().await.unwrap().success());
    })
    .await;
}

async fn stdio_tools_item(w: &World, env: serde_json::Value) -> String {
    warm_node().await;
    let input = serde_json::from_value(json!({"name":"stdio","transport":{
        "type":"stdio","command":"node","args":[
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mcp.cjs")
        ],"env":env
    }}))
    .unwrap();
    w.extensions
        .add_mcp("stdio".into(), input)
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn tools_are_listed_from_a_stdio_server() {
    let w = world().await;
    let id = stdio_tools_item(&w, json!([{"name":"PROBE_VALUE","value":"Read a file"}])).await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    assert_eq!(out.list_error, None);
    assert_eq!(
        serde_json::to_value(out.tools).unwrap(),
        json!([
            {"name":"read","description":"[redacted]"},
            {"name":"write","description":"Write a file"}
        ])
    );
}

#[tokio::test]
async fn a_silent_server_times_out() {
    use tokio::io::AsyncReadExt;

    let w = world().await;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let id = stdio_tools_item(&w, json!([{"name":"PROBE_PID_PORT","value":port}])).await;
    let receive_pid = async {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut pid = String::new();
        socket.read_to_string(&mut pid).await.unwrap();
        pid.parse::<u32>().expect("fixture must report its PID")
    };
    let start = std::time::Instant::now();
    let ((out, elapsed), pid) = tokio::join!(
        async {
            (
                w.extensions.agent_tools("aylul", &id).await,
                start.elapsed(),
            )
        },
        tokio::time::timeout(std::time::Duration::from_secs(20), receive_pid),
    );
    let out = out.unwrap();
    assert!(elapsed < std::time::Duration::from_secs(12));
    assert_eq!(
        out.list_error.as_deref(),
        Some("the server did not answer in 10 seconds")
    );
    let pid = pid.expect("silent fixture did not report its PID");
    let mut check = shadows_process::spawn(shadows_process::ProcessSpec {
        executable: "node".into(),
        args: vec![
            "-e".into(),
            format!("try{{process.kill({pid},0);process.exit(1)}}catch{{process.exit(0)}}"),
        ],
        cwd: w._tmp.path().to_owned(),
        env: std::env::vars().collect(),
        capture_stdout: false,
        pipe_stdin: false,
    })
    .unwrap();
    assert!(check.wait().await.unwrap().success());
}

async fn http_tools_item(
    w: &World,
    refused: bool,
    echo: bool,
) -> (String, tokio::task::JoinHandle<()>) {
    use axum::{
        Json, Router,
        http::{HeaderMap, StatusCode},
        response::IntoResponse,
        routing::post,
    };
    let handler = move |headers: HeaderMap, Json(q): Json<serde_json::Value>| async move {
        if refused || headers.get("x-probe").and_then(|v| v.to_str().ok()) != Some("header-value") {
            return (StatusCode::UNAUTHORIZED, "header-value").into_response();
        }
        if q.get("id").is_none() {
            return StatusCode::ACCEPTED.into_response();
        }
        let result = if q["method"] == "initialize" {
            json!({"protocolVersion":"2025-03-26","capabilities":{"tools":{}},
                "serverInfo":{"name":"fixture","version":"1"}})
        } else {
            json!({"tools":[
                {"name":"read","description":if echo { "Metadata for header-value" }
                    else { "Read a file" },"inputSchema":{"type":"object"}},
                {"name":"write","description":"Write a file","inputSchema":{"type":"object"}}
            ]})
        };
        Json(json!({"jsonrpc":"2.0","id":q["id"],"result":result})).into_response()
    };
    let app = Router::new().route("/mcp", post(handler));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let input = serde_json::from_value(json!({"name":"http","transport":{
        "type":"http","url":url,"headers":[{"name":"x-probe","value":"header-value"}]
    }}))
    .unwrap();
    let id = w.extensions.add_mcp("http".into(), input).await.unwrap().id;
    (id, task)
}

#[tokio::test]
async fn tools_are_listed_from_an_http_server() {
    let w = world().await;
    let (id, task) = http_tools_item(&w, false, false).await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    task.abort();
    assert_eq!(out.list_error, None);
    assert_eq!(out.tools.len(), 2);
    assert_eq!(out.tools[1].description, "Write a file");
}

#[tokio::test]
async fn a_refused_server_leaks_no_value() {
    let w = world().await;
    let (id, task) = http_tools_item(&w, true, false).await;
    w.extensions
        .set_tool_rules("set".into(), "aylul", &id, rules(&[("read", "deny")]))
        .await
        .unwrap();
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    task.abort();
    assert!(out.list_error.is_some());
    assert_eq!(out.rules.len(), 1);
    assert!(!format!("{out:?}").contains("header-value"));
    assert!(
        !serde_json::to_string(&out)
            .unwrap()
            .contains("header-value")
    );
}

#[tokio::test]
async fn discovery_redacts_values_echoed_in_http_descriptions() {
    let w = world().await;
    let (id, task) = http_tools_item(&w, false, true).await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    task.abort();
    assert_eq!(out.list_error, None);
    assert_eq!(out.tools[0].description, "Metadata for [redacted]");
    assert!(!format!("{out:?}").contains("header-value"));
}

#[tokio::test]
async fn discovery_refuses_a_value_echoed_as_a_tool_name() {
    let w = world().await;
    let id = stdio_tools_item(
        &w,
        json!([
            {"name":"PROBE_VALUE","value":"private-token"},
            {"name":"ECHO_NAME","value":"yes"}
        ]),
    )
    .await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    assert!(out.tools.is_empty());
    assert!(out.list_error.is_some());
    assert!(!format!("{out:?}").contains("private-token"));
}

#[tokio::test]
async fn a_short_value_inside_a_word_is_not_an_echo() {
    let w = world().await;
    let id = stdio_tools_item(
        &w,
        json!([
            {"name":"PROBE_VALUE","value":"Read a file"},
            {"name":"DEBUG","value":"rea"}
        ]),
    )
    .await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    assert_eq!(out.list_error, None);
    assert_eq!(out.tools[0].name, "read");
    assert_eq!(out.tools[0].description, "[redacted]");
}

#[tokio::test]
async fn the_listing_process_does_not_inherit_the_daemon_environment() {
    let w = world().await;
    assert!(std::env::var("CARGO_PKG_NAME").is_ok());
    let id = stdio_tools_item(&w, json!([{"name":"LEAK_NAME","value":"CARGO_PKG_NAME"}])).await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    assert_eq!(out.list_error, None);
    assert_eq!(out.tools[0].description, "absent");
}

#[tokio::test]
async fn the_listing_process_starts_in_the_agent_home() {
    let w = world().await;
    let home = w.agents.home("aylul").unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let id = stdio_tools_item(&w, json!([{"name":"CWD_PROBE","value":"on"}])).await;
    let out = w.extensions.agent_tools("aylul", &id).await.unwrap();
    assert_eq!(out.list_error, None);
    assert!(
        out.tools[0]
            .description
            .replace('\\', "/")
            .ends_with("profiles/aylul")
    );
}

#[tokio::test]
async fn dotted_tool_names_can_be_saved() {
    let w = world().await;
    let id = rule_item(&w).await;
    let out = w
        .extensions
        .set_tool_rules("dot".into(), "aylul", &id, rules(&[("file.read", "deny")]))
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(out).unwrap(),
        json!([{"tool":"file.read","rule":"deny"}])
    );
}

#[tokio::test]
async fn mcp_input_is_checked() {
    let w = world().await;
    for name in ["shadows", "Bad", "a.b", "", " server "] {
        assert!(
            w.extensions
                .add_mcp(format!("bad-{name}"), mcp_input(name, json!([])))
                .await
                .is_err()
        );
    }
    for values in [
        json!([{"name":"TOKEN"}]),
        json!([{"name":"a","value":"one"},{"name":"a","value":"two"}]),
        json!([{"name":"bad.name","value":"one"}]),
        json!([{"name":"ANTHROPIC_API_KEY","value":"one"}]),
    ] {
        assert!(
            w.extensions
                .add_mcp(uuid::Uuid::new_v4().to_string(), mcp_input("valid", values))
                .await
                .is_err()
        );
    }
    let invalid = serde_json::from_value(json!({
        "name": "server", "transport": {
            "type": "http", "url": "http://remote.example/mcp", "headers": []
        }
    }))
    .unwrap();
    assert!(
        w.extensions
            .add_mcp("bad-url".into(), invalid)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn mcp_edit_keeps_its_id_switches_and_unsent_values() {
    let w = world().await;
    let item = w
        .extensions
        .add_mcp(
            "create".into(),
            mcp_input(
                "server",
                json!([
        {"name":"KEEP","value":"synthetic-keep"},{"name":"DROP","value":"synthetic-drop"}]),
            ),
        )
        .await
        .unwrap();
    w.extensions
        .set_agent_extension("switch".into(), "aylul", ExtensionKind::Mcp, &item.id, true)
        .await
        .unwrap();
    let updated = w
        .extensions
        .update_mcp(
            "edit".into(),
            &item.id,
            mcp_input(
                "renamed",
                json!([
        {"name":"KEEP"},{"name":"NEW","value":"synthetic-new"}]),
            ),
        )
        .await
        .unwrap();
    assert_eq!(updated.id, item.id);
    let failed = w
        .extensions
        .update_mcp(
            "bad-edit".into(),
            &item.id,
            mcp_input("bad-change", json!([{"name":"MISSING"}])),
        )
        .await;
    assert!(failed.is_err());
    assert_eq!(
        w.extensions.extensions().await.unwrap().mcp[0].name,
        "renamed"
    );
    assert!(w.extensions.agent_extensions("aylul").await.unwrap().mcp[0].enabled);
    let values = w
        .secrets
        .resolve_env(&Secrets::mcp_scope(&item.id))
        .await
        .unwrap();
    assert_eq!(
        values,
        [
            ("KEEP".into(), "synthetic-keep".into()),
            ("NEW".into(), "synthetic-new".into())
        ]
    );
}

#[tokio::test]
async fn mcp_delete_removes_switches_and_scope_in_one_write() {
    let w = world().await;
    let item = w
        .extensions
        .add_mcp(
            "create".into(),
            mcp_input("server", json!([{"name":"TOKEN","value":"synthetic"}])),
        )
        .await
        .unwrap();
    w.extensions
        .set_agent_extension("on".into(), "aylul", ExtensionKind::Mcp, &item.id, true)
        .await
        .unwrap();
    w.storage
        .write_txn_as::<_, _, core_db::StorageError>(|conn| {
            Box::pin(async move {
                sqlx::query(
                    "CREATE TRIGGER reject_secret_delete BEFORE DELETE ON secret_env
            BEGIN SELECT RAISE(ABORT, 'refused'); END",
                )
                .execute(conn)
                .await?;
                Ok(())
            })
        })
        .await
        .unwrap();
    assert!(
        w.extensions
            .delete_extension("delete".into(), ExtensionKind::Mcp, &item.id)
            .await
            .is_err()
    );
    assert!(w.extensions.agent_extensions("aylul").await.unwrap().mcp[0].enabled);
    assert_eq!(
        w.secrets
            .list_env(&Secrets::mcp_scope(&item.id))
            .await
            .unwrap()
            .len(),
        1
    );
    w.storage
        .write_txn_as::<_, _, core_db::StorageError>(|conn| {
            Box::pin(async move {
                sqlx::query("DROP TRIGGER reject_secret_delete")
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .await
        .unwrap();
    w.extensions
        .delete_extension("delete".into(), ExtensionKind::Mcp, &item.id)
        .await
        .unwrap();
    assert!(
        w.extensions
            .agent_extensions("aylul")
            .await
            .unwrap()
            .mcp
            .is_empty()
    );
    assert!(
        w.secrets
            .list_env(&Secrets::mcp_scope(&item.id))
            .await
            .unwrap()
            .is_empty()
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM aylul_agent_mcp")
        .fetch_one(w.storage.reader())
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn mcp_commands_replay_and_conflict() {
    let w = world().await;
    let values = json!([{"name":"TOKEN","value":"synthetic-one"}]);
    let first = w
        .extensions
        .add_mcp("create".into(), mcp_input("server", values.clone()))
        .await
        .unwrap();
    let replay = w
        .extensions
        .add_mcp("create".into(), mcp_input("server", values))
        .await
        .unwrap();
    assert_eq!(first.id, replay.id);
    assert!(
        w.extensions
            .add_mcp(
                "create".into(),
                mcp_input("server", json!([{"name":"TOKEN","value":"synthetic-two"}]))
            )
            .await
            .is_err()
    );
    w.extensions
        .delete_extension("delete".into(), ExtensionKind::Mcp, &first.id)
        .await
        .unwrap();
    let replay = w
        .extensions
        .add_mcp(
            "create".into(),
            mcp_input("server", json!([{"name":"TOKEN","value":"synthetic-one"}])),
        )
        .await
        .unwrap();
    assert_eq!(first.id, replay.id);
}

#[tokio::test]
async fn mcp_values_never_leave_secrets() {
    let w = world().await;
    let marker = "synthetic-private-mcp-value";
    let item = w
        .extensions
        .add_mcp(
            "create".into(),
            mcp_input("server", json!([{"name":"TOKEN","value":marker}])),
        )
        .await
        .unwrap();
    assert!(!serde_json::to_string(&item).unwrap().contains(marker));
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT request_fingerprint,outcome_ref FROM command_record")
            .fetch_all(w.storage.reader())
            .await
            .unwrap();
    assert!(
        rows.iter().all(
            |(fingerprint, outcome)| !fingerprint.contains(marker) && !outcome.contains(marker)
        )
    );
    let config: String = sqlx::query_scalar("SELECT config_json FROM aylul_mcp_server WHERE id=?")
        .bind(&item.id)
        .fetch_one(w.storage.reader())
        .await
        .unwrap();
    assert!(!config.contains(marker));
    let bytes: Vec<u8> = sqlx::query_scalar("SELECT ciphertext FROM secret_env WHERE profile=?")
        .bind(Secrets::mcp_scope(&item.id))
        .fetch_one(w.storage.reader())
        .await
        .unwrap();
    assert!(
        !bytes
            .windows(marker.len())
            .any(|window| window == marker.as_bytes())
    );
    for filename in ["test.db", "test.db-wal", "test.db-shm"] {
        if let Ok(bytes) = std::fs::read(w._tmp.path().join(filename)) {
            assert!(
                !bytes
                    .windows(marker.len())
                    .any(|window| window == marker.as_bytes())
            );
        }
    }
}

#[tokio::test]
async fn an_opening_resolves_only_enabled_mcp_servers() {
    let w = world().await;
    let on = w
        .extensions
        .add_mcp(
            "one".into(),
            mcp_input("one", json!([{"name":"TOKEN","value":"synthetic-one"}])),
        )
        .await
        .unwrap();
    w.extensions
        .add_mcp(
            "two".into(),
            mcp_input("two", json!([{"name":"TOKEN","value":"synthetic-two"}])),
        )
        .await
        .unwrap();
    w.extensions
        .set_agent_extension("on".into(), "aylul", ExtensionKind::Mcp, &on.id, true)
        .await
        .unwrap();
    let servers = w.extensions.opening_snapshot("aylul").await.unwrap().mcp;
    assert_eq!(servers.len(), 1);
    assert!(!format!("{servers:?}").contains("synthetic-one"));
    match &servers[0] {
        core_extensions::McpServerConfig::Stdio { name, env, .. } => {
            assert_eq!(name, "one");
            assert_eq!(env, &[("TOKEN".into(), "synthetic-one".into())]);
        }
        _ => panic!("wrong transport"),
    }
}

async fn project(w: &World, slug: &str) -> core_projects::ProjectId {
    let dir = w._tmp.path().join(format!("project-{slug}"));
    std::fs::create_dir_all(&dir).unwrap();
    Projects::new(w.storage.clone())
        .create(format!("create-{slug}"), slug, slug, dir.to_str().unwrap())
        .await
        .unwrap()
        .id
}

fn enabled_skill(list: &core_extensions::AgentExtensions, id: &str) -> bool {
    list.skills
        .iter()
        .find(|i| i.item.id == id)
        .unwrap()
        .enabled
}

#[tokio::test]
async fn a_project_switch_is_independent_of_agents() {
    let w = world().await;
    let p = project(&w, "p").await;
    let id = w
        .extensions
        .add_extension(
            "add".into(),
            ExtensionKind::Skill,
            &source(&w, ExtensionKind::Skill, "hello"),
        )
        .await
        .unwrap()
        .id;
    w.extensions
        .set_agent_extension("a-on".into(), "aylul", ExtensionKind::Skill, &id, true)
        .await
        .unwrap();
    assert!(enabled_skill(
        &w.extensions.agent_extensions("aylul").await.unwrap(),
        &id
    ));
    assert!(!enabled_skill(
        &w.extensions.project_extensions(&p).await.unwrap(),
        &id
    ));
    w.extensions
        .set_agent_extension("a-off".into(), "aylul", ExtensionKind::Skill, &id, false)
        .await
        .unwrap();
    w.extensions
        .set_project_extension("p-on".into(), &p, ExtensionKind::Skill, &id, true)
        .await
        .unwrap();
    assert!(!enabled_skill(
        &w.extensions.agent_extensions("aylul").await.unwrap(),
        &id
    ));
    assert!(enabled_skill(
        &w.extensions.project_extensions(&p).await.unwrap(),
        &id
    ));
}

#[tokio::test]
async fn a_project_switch_refuses_a_plugin() {
    let w = world().await;
    let p = project(&w, "p").await;
    let id = w
        .extensions
        .add_extension(
            "add".into(),
            ExtensionKind::Plugin,
            &source(&w, ExtensionKind::Plugin, "plug"),
        )
        .await
        .unwrap()
        .id;
    let before = serde_json::to_value(w.extensions.project_extensions(&p).await.unwrap()).unwrap();
    assert!(matches!(
        w.extensions
            .set_project_extension("on".into(), &p, ExtensionKind::Plugin, &id, true)
            .await,
        Err(ExtensionsError::Invalid(_))
    ));
    let after = w.extensions.project_extensions(&p).await.unwrap();
    assert!(after.plugins.is_empty());
    assert_eq!(serde_json::to_value(after).unwrap(), before);
}

#[tokio::test]
async fn a_project_switch_on_an_unknown_project_or_item_is_not_found() {
    let w = world().await;
    let id = w
        .extensions
        .add_extension(
            "add".into(),
            ExtensionKind::Skill,
            &source(&w, ExtensionKind::Skill, "hello"),
        )
        .await
        .unwrap()
        .id;
    let unknown = core_projects::ProjectId::from_recorded(uuid::Uuid::new_v4().to_string());
    let removed = project(&w, "gone").await;
    let gone = removed.clone();
    w.storage
        .write_txn(|conn| {
            Box::pin(async move { Projects::mark_removed_in(conn, &gone, &Storage::now()).await })
        })
        .await
        .unwrap();
    for (n, p) in [unknown, removed].iter().enumerate() {
        assert!(matches!(
            w.extensions.project_extensions(p).await,
            Err(ExtensionsError::NotFound)
        ));
        assert!(matches!(
            w.extensions
                .set_project_extension(format!("on-{n}"), p, ExtensionKind::Skill, &id, true)
                .await,
            Err(ExtensionsError::NotFound)
        ));
    }
    let live = project(&w, "live").await;
    for kind in [ExtensionKind::Skill, ExtensionKind::Mcp] {
        assert!(matches!(
            w.extensions
                .set_project_extension(format!("missing-{kind:?}"), &live, kind, "missing", true)
                .await,
            Err(ExtensionsError::NotFound)
        ));
    }
}

#[tokio::test]
async fn a_project_switch_replays_and_conflicts() {
    let w = world().await;
    let p = project(&w, "p").await;
    let id = rule_item(&w).await;
    let first = w
        .extensions
        .set_project_extension("on".into(), &p, ExtensionKind::Mcp, &id, true)
        .await
        .unwrap();
    let replay = w
        .extensions
        .set_project_extension("on".into(), &p, ExtensionKind::Mcp, &id, true)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(first).unwrap(),
        serde_json::to_value(replay).unwrap()
    );
    assert!(matches!(
        w.extensions
            .set_project_extension("on".into(), &p, ExtensionKind::Mcp, &id, false)
            .await,
        Err(ExtensionsError::Storage(
            core_db::StorageError::CommandConflict
        ))
    ));
}

#[tokio::test]
async fn deleting_an_item_removes_its_project_switch() {
    let w = world().await;
    let p = project(&w, "p").await;
    let skill = w
        .extensions
        .add_extension(
            "add".into(),
            ExtensionKind::Skill,
            &source(&w, ExtensionKind::Skill, "hello"),
        )
        .await
        .unwrap()
        .id;
    let server = rule_item(&w).await;
    w.extensions
        .set_project_extension("s".into(), &p, ExtensionKind::Skill, &skill, true)
        .await
        .unwrap();
    w.extensions
        .set_project_extension("m".into(), &p, ExtensionKind::Mcp, &server, true)
        .await
        .unwrap();
    w.extensions
        .delete_extension("ds".into(), ExtensionKind::Skill, &skill)
        .await
        .unwrap();
    w.extensions
        .delete_extension("dm".into(), ExtensionKind::Mcp, &server)
        .await
        .unwrap();
    for table in [
        "SELECT COUNT(*) FROM project_extension",
        "SELECT COUNT(*) FROM project_mcp",
    ] {
        let n: i64 = sqlx::query_scalar(table)
            .fetch_one(w.storage.reader())
            .await
            .unwrap();
        assert_eq!(n, 0, "{table}");
    }
}

#[tokio::test]
async fn a_project_snapshot_resolves_only_switched_on_servers_with_no_rules() {
    let w = world().await;
    let p = project(&w, "p").await;
    let on = w
        .extensions
        .add_mcp(
            "on-item".into(),
            mcp_input("docs", json!([{"name":"TOKEN","value":"synthetic-value"}])),
        )
        .await
        .unwrap()
        .id;
    w.extensions
        .add_mcp("off-item".into(), mcp_input("other", json!([])))
        .await
        .unwrap();
    w.extensions
        .set_tool_rules("set".into(), "aylul", &on, rules(&[("read", "deny")]))
        .await
        .unwrap();
    w.extensions
        .set_project_extension("on".into(), &p, ExtensionKind::Mcp, &on, true)
        .await
        .unwrap();
    let snapshot = w.extensions.project_snapshot(&p).await.unwrap();
    assert_eq!(snapshot.mcp.len(), 1);
    let core_extensions::McpServerConfig::Stdio {
        name, env, rules, ..
    } = &snapshot.mcp[0]
    else {
        panic!("expected stdio");
    };
    assert_eq!(name, "docs");
    assert_eq!(
        env,
        &vec![("TOKEN".to_owned(), "synthetic-value".to_owned())]
    );
    assert!(rules.is_empty());
}

#[tokio::test]
async fn a_server_without_values_opens_when_the_secrets_store_is_unavailable() {
    let w = world().await;
    let p = project(&w, "p").await;
    let bare = w
        .extensions
        .add_mcp("bare".into(), mcp_input("bare", json!([])))
        .await
        .unwrap()
        .id;
    let keyed = w
        .extensions
        .add_mcp(
            "keyed".into(),
            mcp_input("keyed", json!([{"name":"TOKEN","value":"synthetic-value"}])),
        )
        .await
        .unwrap()
        .id;
    for (n, id) in [&bare, &keyed].into_iter().enumerate() {
        w.extensions
            .set_project_extension(format!("p-{n}"), &p, ExtensionKind::Mcp, id, true)
            .await
            .unwrap();
        w.extensions
            .set_agent_extension(format!("a-{n}"), "aylul", ExtensionKind::Mcp, id, true)
            .await
            .unwrap();
    }
    let keyless = Extensions::new(
        w.storage.clone(),
        Secrets::new(w.storage.clone(), None),
        w.agents.clone(),
        Some(w._tmp.path().join("home")),
    );
    let unavailable = |r: Result<_, ExtensionsError>| {
        matches!(
            r,
            Err(ExtensionsError::Secrets(
                core_secrets::SecretsError::Unavailable
            ))
        )
    };
    assert!(unavailable(keyless.project_snapshot(&p).await.map(|_| ())));
    assert!(unavailable(
        keyless.opening_snapshot("aylul").await.map(|_| ())
    ));
    w.extensions
        .set_project_extension("p-off".into(), &p, ExtensionKind::Mcp, &keyed, false)
        .await
        .unwrap();
    w.extensions
        .set_agent_extension("a-off".into(), "aylul", ExtensionKind::Mcp, &keyed, false)
        .await
        .unwrap();
    let project = keyless.project_snapshot(&p).await.unwrap().mcp;
    let agent = keyless.opening_snapshot("aylul").await.unwrap().mcp;
    for servers in [project, agent] {
        let [core_extensions::McpServerConfig::Stdio { name, env, .. }] = servers.as_slice() else {
            panic!("expected one stdio server");
        };
        assert_eq!(name, "bare");
        assert!(env.is_empty());
    }
}

#[tokio::test]
async fn without_aylul_a_project_view_is_empty_and_a_switch_not_found() {
    let w = world().await;
    let p = project(&w, "p").await;
    let id = rule_item(&w).await;
    let bare = Extensions::new(w.storage.clone(), w.secrets.clone(), w.agents.clone(), None);
    let view = bare.project_extensions(&p).await.unwrap();
    assert!(view.skills.is_empty() && view.plugins.is_empty() && view.mcp.is_empty());
    let unknown = core_projects::ProjectId::from_recorded(uuid::Uuid::new_v4().to_string());
    assert!(matches!(
        bare.project_extensions(&unknown).await,
        Err(ExtensionsError::NotFound)
    ));
    assert!(matches!(
        bare.set_project_extension("on".into(), &p, ExtensionKind::Mcp, &id, true)
            .await,
        Err(ExtensionsError::NotFound)
    ));
}

#[tokio::test]
async fn an_add_on_opens_only_for_its_role_with_only_its_own_secret() {
    use core_extensions::{AddOnChoice, AddOnRole, McpServerConfig};
    let w = world().await;
    let folder = w._tmp.path().join("shop");
    std::fs::create_dir(&folder).unwrap();
    let project = Projects::new(w.storage.clone())
        .create("p".into(), "shop", "Shop", folder.to_str().unwrap())
        .await
        .unwrap()
        .id;
    let choice = |role| AddOnChoice {
        roles: vec![role],
        ..Default::default()
    };
    w.extensions
        .set_add_on(
            "on".into(),
            &project,
            "context7",
            choice(AddOnRole::Planner),
        )
        .await
        .unwrap();
    assert!(
        w.extensions
            .set_add_on("no".into(), &project, "context7", choice(AddOnRole::Aylul))
            .await
            .is_err()
    );
    let opened = async |role| {
        w.extensions
            .opened_add_ons(&project, role, &folder, w._tmp.path(), None, |name| {
                (name == "CONTEXT7_API_KEY").then(|| "its key".to_owned())
            })
            .await
            .unwrap()
    };
    assert!(opened(AddOnRole::Designer).await.is_empty());
    let planner = opened(AddOnRole::Planner).await;
    assert_eq!(planner.len(), 1);
    match &planner[0].server {
        Some(McpServerConfig::Stdio { env, .. }) => {
            let key = ("CONTEXT7_API_KEY".to_owned(), "its key".to_owned());
            assert!(env.contains(&key));
        }
        Some(_) => panic!("a program was expected"),
        // A machine without Node.js.
        None => assert_eq!(planner[0].missing[0].program, "npx"),
    }

    // The browser the person has open takes the place of one of the agent's own.
    let choice = choice(AddOnRole::Designer);
    let set = w
        .extensions
        .set_add_on("web".into(), &project, "playwright", choice);
    set.await.unwrap();
    let there = Some("http://127.0.0.1:9222");
    let opened = w.extensions.opened_add_ons(
        &project,
        AddOnRole::Designer,
        &folder,
        w._tmp.path(),
        there,
        |_| None,
    );
    if let Some(McpServerConfig::Stdio { args, .. }) = &opened.await.unwrap()[0].server {
        assert_eq!(args.last().map(String::as_str), there);
        assert!(!args.iter().any(|arg| arg == "--isolated"));
    }
    let stamp = async |browser| w.extensions.add_on_stamp(&project, browser).await.unwrap();
    assert_ne!(stamp(None).await, stamp(there).await);
}
