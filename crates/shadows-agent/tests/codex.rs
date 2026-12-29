use shadows_agent::acp::{McpServerSpec, PromptBlock, SessionSetup, SessionStart, TurnEnd};
use shadows_agent::codex::{CodexProgram, Connection};
use shadows_agent::connection::{CodexPlugin, ConnectionError};
use shadows_agent::events::HarnessEvent;
use shadows_process::ProcessHandle;
use std::{path::PathBuf, sync::OnceLock, time::Duration};
use tokio::sync::mpsc;

/// The fake is built with `test-support` on demand, since `cargo test` alone
/// never builds a binary whose required feature no test crate enables.
fn fixture_executable() -> PathBuf {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fake-codex/Cargo.toml");
        escargot::CargoBuild::new()
            .manifest_path(manifest)
            .bin("fake-codex")
            .features("test-support")
            .run()
            .expect("build fake-codex with test-support")
            .path()
            .to_owned()
    })
    .clone()
}

struct Peer {
    _process: ProcessHandle,
    connection: Connection,
    thread: String,
    events: mpsc::UnboundedReceiver<HarnessEvent>,
}

impl Peer {
    async fn start() -> Self {
        let executable = fixture_executable();
        let cwd = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let setup = SessionSetup {
            mcp: vec![McpServerSpec::Http {
                name: "shadows".into(),
                url: "http://127.0.0.1:1/mcp".into(),
                headers: vec![("Authorization".into(), "Bearer fixture".into())],
            }],
            ..SessionSetup::default()
        };
        let program = CodexProgram::new(executable, cwd.clone());
        let spec = program.process_spec(&cwd, &setup).unwrap();
        let mut process = shadows_process::spawn(spec).expect("build fake-codex with test-support");
        let (send, events) = mpsc::unbounded_channel();
        let protocol: serde_json::Value =
            serde_json::from_str(include_str!("../src/codex/tested_protocol.json")).unwrap();
        let connection = Connection::open(
            &mut process,
            move |e| {
                let _ = send.send(e);
            },
            protocol["version"].as_str().unwrap(),
        )
        .await
        .unwrap();
        let opened = connection
            .start_session(&cwd, SessionStart::New, &setup, &["workspace_get"])
            .await
            .unwrap();
        Self {
            _process: process,
            connection,
            thread: opened.session_id,
            events,
        }
    }

    async fn prompt(&self, text: &str) -> Result<TurnEnd, ConnectionError> {
        self.connection
            .prompt_blocks(&self.thread, &[PromptBlock::Text(text.into())])
            .await
            .map(|result| result.end)
    }

    fn chunks(&mut self) -> Vec<String> {
        std::iter::from_fn(|| self.events.try_recv().ok())
            .filter_map(|e| match e {
                HarnessEvent::Chunk { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    }
}

#[tokio::test]
async fn codex_streams_before_completing() {
    let mut peer = Peer::start().await;
    assert_eq!(peer.prompt("stream").await.unwrap(), TurnEnd::Ended);
    assert_eq!(peer.chunks(), ["first", "last"]);
}

#[tokio::test]
async fn codex_interrupt_waits_for_the_matching_terminal_event() {
    let mut peer = Peer::start().await;
    let connection = peer.connection.clone();
    let thread = peer.thread.clone();
    let mut turn = tokio::spawn(async move {
        connection
            .prompt_blocks(&thread, &[PromptBlock::Text("interrupt".into())])
            .await
    });
    let event = tokio::time::timeout(Duration::from_secs(3), peer.events.recv())
        .await
        .unwrap();
    assert!(matches!(event, Some(HarnessEvent::Chunk { text, .. }) if text == "waiting"));
    peer.connection.cancel(&peer.thread);
    assert!(
        tokio::time::timeout(Duration::from_millis(70), &mut turn)
            .await
            .is_err()
    );
    let result = tokio::time::timeout(Duration::from_secs(3), turn)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(result.end, TurnEnd::Cancelled);
}

#[tokio::test]
async fn codex_eof_fails_pending_work() {
    let peer = Peer::start().await;
    assert!(matches!(
        peer.prompt("rpc error").await,
        Err(ConnectionError::Rpc(_))
    ));
    assert!(matches!(
        peer.prompt("eof").await,
        Err(ConnectionError::Closed)
    ));
}

#[tokio::test]
async fn codex_unknown_notifications_are_ignored() {
    let mut peer = Peer::start().await;
    assert_eq!(
        peer.prompt("unknown notification").await.unwrap(),
        TurnEnd::Ended
    );
    assert_eq!(peer.chunks(), ["first", "last"]);
}

#[tokio::test]
async fn codex_approvals_wait_for_the_person() {
    let mut peer = Peer::start().await;
    let answer = async {
        loop {
            if let Some(held) = peer.connection.held_permissions().into_iter().next() {
                let options: Vec<_> = held.options.iter().map(|o| o.option_id.clone()).collect();
                assert_eq!(options, ["accept", "decline"]);
                peer.connection
                    .prepare_permission_answer(&held.request, "decline")
                    .await
                    .unwrap()
                    .commit()
                    .unwrap();
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let (ended, ()) = tokio::time::timeout(Duration::from_secs(3), async {
        tokio::join!(peer.prompt("approval"), answer)
    })
    .await
    .unwrap();
    assert_eq!(ended.unwrap(), TurnEnd::Ended);
    assert!(peer.connection.held_permissions().is_empty());
    assert_eq!(peer.chunks(), ["refused"]);
}

#[tokio::test]
async fn codex_cannot_finish_a_replacement_generation() {
    let mut peer = Peer::start().await;
    assert_eq!(
        peer.prompt("foreign terminal").await.unwrap(),
        TurnEnd::Ended
    );
    assert_eq!(peer.chunks(), ["current"]);
}

/// Adopts the installed CLI as the tested protocol: `SHADOWS_CODEX_ADOPT=1` and
/// `SHADOWS_CODEX_PATH=<codex executable>` rewrite `src/codex/tested_protocol.json`.
#[tokio::test]
#[ignore = "rewrites the tested Codex protocol from the installed CLI"]
async fn adopt_the_installed_codex_protocol() {
    if std::env::var("SHADOWS_CODEX_ADOPT").as_deref() != Ok("1") {
        return;
    }
    let executable =
        PathBuf::from(std::env::var("SHADOWS_CODEX_PATH").expect("SHADOWS_CODEX_PATH"));
    let scratch = std::env::temp_dir().join(format!("codex-adopt-{}", std::process::id()));
    let program = CodexProgram::new(executable, scratch.join("home"));
    let snapshot = program.adopt(&scratch.join("schema")).await.unwrap();
    let _ = std::fs::remove_dir_all(&scratch);
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/codex/tested_protocol.json");
    std::fs::write(target, snapshot).unwrap();
}

/// A Codex launch keeps apps and hooks off; plugins go on only through one table
/// naming every installed plugin, and a Claude plugin folder or skill list is refused.
#[test]
fn codex_native_inputs_keep_the_launch_isolated() {
    let cwd = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let program = CodexProgram::new(PathBuf::from("codex"), cwd.clone());
    let shadows = McpServerSpec::Http {
        name: "shadows".into(),
        url: "http://127.0.0.1:1/mcp".into(),
        headers: vec![("Authorization".into(), "Bearer fixture".into())],
    };
    let plain = SessionSetup {
        mcp: vec![shadows.clone()],
        ..SessionSetup::default()
    };
    let spec = program.process_spec(&cwd, &plain).unwrap();
    for flag in [
        "features.apps=false",
        "features.plugins=false",
        "features.hooks=false",
    ] {
        assert!(spec.args.iter().any(|a| a == flag), "{flag}");
    }
    assert!(!spec.args.iter().any(|a| a == "features.plugins=true"));
    let with_plugins = SessionSetup {
        mcp: vec![shadows.clone()],
        plugins: vec!["/tmp/native".into()],
        ..SessionSetup::default()
    };
    assert!(program.process_spec(&cwd, &with_plugins).is_err());
    let with_skills = SessionSetup {
        mcp: vec![shadows],
        skills: Some(vec!["kit:layout".into()]),
        ..SessionSetup::default()
    };
    assert!(program.process_spec(&cwd, &with_skills).is_err());
    let selected = SessionSetup {
        mcp: plain.mcp.clone(),
        codex_plugins: vec![
            CodexPlugin {
                id: "kit@m".into(),
                enabled: true,
                disabled_servers: vec!["docs".into()],
            },
            CodexPlugin {
                id: "other@m".into(),
                enabled: false,
                disabled_servers: vec![],
            },
        ],
        codex_disabled_skills: vec!["kit:color".into()],
        ..SessionSetup::default()
    };
    let args = program.process_spec(&cwd, &selected).unwrap().args;
    assert!(args.iter().any(|a| a == "features.plugins=true"));
    assert!(!args.iter().any(|a| a == "features.plugins=false"));
    assert!(args.iter().any(|a| a == "features.hooks=false"));
    let table = concat!(
        r#"plugins={"kit@m"={enabled=true,mcp_servers={"docs"={enabled=false}}},"#,
        r#""other@m"={enabled=false}}"#
    );
    assert!(args.contains(&table.to_string()));
    assert!(args.contains(&r#"skills.config=[{name="kit:color",enabled=false}]"#.to_string()));
    let mut widened = program.catalog_spec(&cwd).unwrap();
    widened.args.retain(|a| a != "features.plugins=false");
    assert!(program.apply_native(&mut widened, &plain).is_err());
}
