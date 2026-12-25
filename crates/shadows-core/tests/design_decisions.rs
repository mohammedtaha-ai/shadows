//! Project decisions: the Planner proposes a revision on its thread, the
//! person accepts it, and a newer accepted revision supersedes the older.
//! The Planner's turn runs on `fake_acp`, held open by its "hang" prompt.

use std::sync::Arc;

use shadows_core::testing::{LiveHandles, SessionsConfig, Storage, acp};
use shadows_core::{
    AppCore, CoreError, CoreParts, DecisionInput, DecisionRecord, DecisionState, DesignError,
    ErrorCode, Grant, GrantId, GrantKind, ProjectId, SendTurn,
};

struct Fixture {
    core: Arc<AppCore>,
    storage: Arc<Storage>,
    project: ProjectId,
    grant: Grant,
    _tmp: tempfile::TempDir,
}

fn input(title: &str, id: Option<&str>, expected: Option<i64>) -> DecisionInput {
    DecisionInput {
        id: id.map(Into::into),
        expected_version: expected,
        title: title.into(),
        decision: "Use SQLx for every query.".into(),
        rationale: "One library, checked queries.".into(),
        source: "the kickoff call".into(),
    }
}

async fn assemble(storage: Arc<Storage>) -> Arc<AppCore> {
    let runtime = Arc::new(AppCore::runtime_for_tests(storage.clone()).await.unwrap().0);
    let key = Some(shadows_core::SecretKey::from_bytes([7; 32]));
    // One for all, as the daemon has it: the environment comes with the sessions.
    let secrets = shadows_core::testing::secrets(storage.clone(), key);
    let config = SessionsConfig {
        secrets: Some(secrets.clone()),
        ..acp::test_config()
    };
    AppCore::assemble(CoreParts {
        operations: AppCore::operations_for_tests(storage.clone()),
        secrets,
        storage: storage.clone(),
        runtime,
        sessions: AppCore::harness_for_tests(acp::fake_adapter(), storage.clone(), config),
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(32).0,
        ui: tokio::sync::broadcast::channel(32).0,
        mcp_url: acp::MCP_URL.into(),
    })
}

impl Fixture {
    async fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Arc::new(Storage::open(&tmp.path().join("d.sqlite3")).await.unwrap());
        let core = assemble(storage.clone()).await;
        let project = core
            .project_lifecycle()
            .create(
                "project".into(),
                "decisions",
                "Decisions",
                tmp.path().to_str().unwrap(),
            )
            .await
            .unwrap()
            .id;
        let thread = core
            .threads()
            .create("thread".into(), &project, "Planner", None, None)
            .await
            .unwrap();
        core.turns()
            .send(
                thread.id.clone(),
                SendTurn {
                    attachments: Vec::new(),
                    command_id: "turn".into(),
                    prompt: "hang".into(),
                    model: "fake-large".into(),
                    mode: "acceptEdits".into(),
                    effort: Some("high".into()),
                    focus: None,
                    plan: None,
                    client_tab: None,
                },
            )
            .await
            .unwrap();
        let (grant, _) = shadows_core::Grants::issue_thread_grant_for_test(&storage, &thread.id)
            .await
            .unwrap();
        Self {
            core,
            storage,
            project,
            grant,
            _tmp: tmp,
        }
    }

    async fn propose(&self, cmd: &str, i: DecisionInput) -> Result<DecisionRecord, DesignError> {
        self.core
            .design()
            .propose_decision(&self.grant, cmd.into(), i)
            .await
    }

    async fn accept(&self, cmd: &str, id: &str, v: i64) -> Result<DecisionRecord, DesignError> {
        self.core
            .design()
            .accept_decision(cmd.into(), &self.project, id, v)
            .await
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(self.storage.reader())
            .await
            .unwrap()
    }

    async fn close(self) {
        self.core
            .shut_down(std::time::Duration::from_secs(3), std::future::pending())
            .await
            .unwrap();
        self.storage.close().await.unwrap();
    }
}

fn code(error: DesignError) -> ErrorCode {
    match CoreError::from(error) {
        CoreError::Refused { code, .. } => code,
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test]
async fn an_external_agent_proposes_a_decision_the_person_accepts() {
    let f = Fixture::new().await;
    let issued = f
        .core
        .grants()
        .issue_external("decision-connection".into(), None, vec![f.project.clone()])
        .await
        .unwrap();
    let grant = f
        .core
        .grants()
        .external_project(&issued.connection.id, &f.project)
        .await
        .unwrap();
    let design = f.core.design();
    let proposal = design
        .propose_decision(
            &grant,
            "external-decision".into(),
            input("Queries", None, None),
        )
        .await
        .unwrap();
    assert_eq!(proposal.state, DecisionState::Proposed);
    let author: String =
        sqlx::query_scalar("SELECT proposed_by FROM design_decisions WHERE decision_id=?")
            .bind(&proposal.id)
            .fetch_one(f.storage.reader())
            .await
            .unwrap();
    assert_eq!(author, grant.id.as_str());
    assert_eq!(
        f.count("SELECT COUNT(*) FROM thread_entry WHERE kind='DecisionProposal'")
            .await,
        0
    );
    let accepted = f
        .accept("person-accepts", &proposal.id, proposal.version)
        .await
        .unwrap();
    assert_eq!(accepted.state, DecisionState::Accepted);
    f.close().await;
}

#[tokio::test]
async fn a_decision_is_kept_without_secrets() {
    let f = Fixture::new().await;
    let saved = "synthetic-order-key";
    let token = concat!("ghp_", "0123456789abcdefghijklmnopqrstuvwxyz");
    let secrets = f.core.secrets();
    let scope = shadows_core::Secrets::project_scope(f.project.as_str());
    let set = secrets.set_env("s".into(), &scope, "ORDER_KEY", saved);
    set.await.unwrap();
    let words = format!("Sign with {saved}, push with {token}.");
    let kept = "Sign with [secret ORDER_KEY], push with [hidden token].";
    let quoting = || DecisionInput {
        decision: words.clone(),
        ..input("Orders", None, None)
    };
    assert_eq!(f.propose("p1", quoting()).await.unwrap().decision, kept);
    let card: String = sqlx::query_scalar(
        "SELECT card_json FROM thread_entry WHERE kind = 'DecisionProposal' LIMIT 1",
    )
    .fetch_one(f.storage.reader())
    .await
    .unwrap();
    assert!(!card.contains(saved) && !card.contains(token), "{card}");

    // While a saved value cannot be read, nobody can say that the words do not hold it.
    sqlx::query("UPDATE secret_env SET ciphertext = x'00'")
        .execute(f.storage.reader())
        .await
        .unwrap();
    let refused = f.propose("p2", quoting()).await;
    assert!(
        matches!(refused, Err(DesignError::Secrets(_))),
        "{refused:?}"
    );
    // The person learns which one, where they saved it.
    let environment = f.core.environment().view(&f.project).await.unwrap();
    assert_eq!(environment.unreadable_secrets, ["ORDER_KEY"]);
    assert_eq!(f.count("SELECT count(*) FROM design_decisions").await, 1);
    f.close().await;
}

/// Short values of another project: what an agent writes about them comes back as it was, so it
/// learns none by guessing. One nobody can guess is hidden, and is not named.
#[tokio::test]
async fn another_projects_secrets_are_not_told_by_what_is_hidden() {
    let f = Fixture::new().await;
    let secrets = f.core.secrets();
    let scope = shadows_core::Secrets::project_scope("another");
    let key = "a8Kd02mZq9Lw4Xc7Rt5B";
    for (name, value) in [("PIN", "4821"), ("PASSWORD", "Passw0rd"), ("KEY", key)] {
        let set = secrets.set_env(name.into(), &scope, name, value);
        set.await.unwrap();
    }
    let issued = (f.core.grants()).issue_external("e".into(), None, vec![f.project.clone()]);
    let connection = issued.await.unwrap().connection.id;
    let grant = f.core.grants().external_project(&connection, &f.project);
    let grant = grant.await.unwrap();
    let proposed = |command: &str, decision: &str| {
        let guess = DecisionInput {
            decision: decision.into(),
            ..input("Numbers", None, None)
        };
        (f.core.design()).propose_decision(&grant, command.into(), guess)
    };
    let guesses = "4820 4821 4822 Passw0rd password";
    let kept = proposed("p1", guesses).await.unwrap().decision;
    assert_eq!(kept, guesses);
    let kept = proposed("p2", key).await.unwrap().decision;
    assert_eq!(kept, "[hidden secret]");

    // One of them that cannot be read any more stops nothing here.
    sqlx::query("UPDATE secret_env SET ciphertext = x'00'")
        .execute(f.storage.reader())
        .await
        .unwrap();
    let kept = proposed("p3", "Plain words.").await.unwrap().decision;
    assert_eq!(kept, "Plain words.");
    f.close().await;
}

#[tokio::test]
async fn an_accepted_decision_stays_and_is_told_without_a_secret_saved_later() {
    let f = Fixture::new().await;
    let words = "Sign with synthetic-order-key.";
    let decision = DecisionInput {
        decision: words.into(),
        ..input("Orders", None, None)
    };
    let proposed = f.propose("p1", decision).await.unwrap();
    f.accept("a1", &proposed.id, 1).await.unwrap();
    let scope = shadows_core::Secrets::project_scope(f.project.as_str());
    let secrets = f.core.secrets();
    let set = secrets.set_env("s".into(), &scope, "ORDER_KEY", "synthetic-order-key");
    set.await.unwrap();
    let design = f.core.design();
    let told = design.decisions_told(&f.project).await.unwrap();
    assert_eq!(told[0].decision, "Sign with [secret ORDER_KEY].");
    let kept = design.decisions(&f.project).await.unwrap();
    assert_eq!(kept[0].decision, words);
    f.close().await;
}

#[tokio::test]
async fn the_planner_proposes_and_the_person_accepts() {
    let f = Fixture::new().await;
    let proposed = f.propose("p1", input("Queries", None, None)).await.unwrap();
    assert_eq!((proposed.id.as_str(), proposed.version), ("D1", 1));
    assert_eq!(proposed.state, DecisionState::Proposed);
    let cards: Vec<String> = sqlx::query_scalar(
        "SELECT card_json FROM thread_entry WHERE kind = 'DecisionProposal' AND thread_id = ?",
    )
    .bind(f.grant.thread_id.as_ref().unwrap().as_str())
    .fetch_all(f.storage.reader())
    .await
    .unwrap();
    assert_eq!(cards.len(), 1);
    let card: DecisionRecord = serde_json::from_str(&cards[0]).unwrap();
    assert_eq!(card, proposed);
    assert_eq!(
        f.count("SELECT count(*) FROM durable_event WHERE kind = 'DecisionProposed'")
            .await,
        1
    );
    let accepted = f.accept("a1", "D1", 1).await.unwrap();
    assert_eq!(accepted.state, DecisionState::Accepted);
    let by = accepted.approved_by.unwrap();
    assert_eq!(
        (by.principal.as_str(), by.agent.as_str()),
        ("user:local", "human")
    );
    assert_eq!(
        f.count("SELECT count(*) FROM durable_event WHERE kind = 'DecisionAccepted'")
            .await,
        1
    );
    let listed = f.core.design().decisions(&f.project).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].state, DecisionState::Accepted);
    f.close().await;
}

#[tokio::test]
async fn a_new_version_supersedes_the_accepted_one() {
    let f = Fixture::new().await;
    f.propose("p1", input("Queries", None, None)).await.unwrap();
    f.accept("a1", "D1", 1).await.unwrap();
    let next = f
        .propose("p2", input("Queries, revised", Some("D1"), Some(1)))
        .await
        .unwrap();
    assert_eq!((next.id.as_str(), next.version), ("D1", 2));
    f.accept("a2", "D1", 2).await.unwrap();
    let states: Vec<_> = (f.core.design().decisions(&f.project).await.unwrap())
        .into_iter()
        .map(|d| (d.version, d.state))
        .collect();
    assert_eq!(
        states,
        vec![(1, DecisionState::Superseded), (2, DecisionState::Accepted)]
    );
    assert_eq!(
        f.count("SELECT count(*) FROM durable_event WHERE kind = 'DecisionAccepted'")
            .await,
        2,
        "superseding adds no event of its own"
    );
    f.close().await;
}

#[tokio::test]
async fn a_stale_or_invalid_decision_is_refused() {
    let f = Fixture::new().await;
    f.propose("p1", input("Queries", None, None)).await.unwrap();
    let stale = f.propose("p2", input("Again", Some("D1"), Some(3))).await;
    assert_eq!(code(stale.unwrap_err()), ErrorCode::DecisionStale);
    let empty = f.propose("p3", input("   ", None, None)).await;
    assert_eq!(code(empty.unwrap_err()), ErrorCode::InvalidDecision);
    f.propose("p4", input("Again", Some("D1"), Some(1)))
        .await
        .unwrap();
    let old = f.accept("a1", "D1", 1).await;
    assert_eq!(code(old.unwrap_err()), ErrorCode::DecisionStale);
    let listed = f.core.design().decisions(&f.project).await.unwrap();
    assert_eq!(listed.len(), 2, "a refusal writes nothing");
    f.close().await;
}

#[tokio::test]
async fn an_executor_cannot_propose_or_accept_a_decision() {
    let f = Fixture::new().await;
    let executor = Grant {
        id: GrantId::generate(),
        kind: GrantKind::Executor,
        project_id: f.project.clone(),
        thread_id: f.grant.thread_id.clone(),
        created_at: "2026-11-16T00:00:00Z".into(),
        revoked_at: None,
        scope: Some(shadows_core::testing::TaskScope {
            workflow: "w".into(),
            version: 1,
            task: 1,
        }),
    };
    let refused = f
        .core
        .design()
        .propose_decision(&executor, "x1".into(), input("Queries", None, None))
        .await;
    assert!(refused.is_err(), "{refused:?}");
    assert!(
        f.core
            .design()
            .decisions(&f.project)
            .await
            .unwrap()
            .is_empty()
    );
    for kind in [GrantKind::Thread, GrantKind::Project, GrantKind::Executor] {
        let tools = shadows_core::Grants::tools_for(kind);
        assert_eq!(
            tools.contains(&"decision_accept"),
            kind == GrantKind::Project,
            "{kind:?}",
        );
    }
    f.close().await;
}

#[tokio::test]
async fn a_decision_replay_returns_the_original_revision() {
    let f = Fixture::new().await;
    let first = f.propose("p1", input("Queries", None, None)).await.unwrap();
    let again = f.propose("p1", input("Queries", None, None)).await.unwrap();
    assert_eq!(first, again);
    let accepted = f.accept("a1", "D1", 1).await.unwrap();
    assert_eq!(f.accept("a1", "D1", 1).await.unwrap(), accepted);
    assert_eq!(
        f.core.design().decisions(&f.project).await.unwrap().len(),
        1
    );
    assert_eq!(
        f.count("SELECT count(*) FROM thread_entry WHERE kind = 'DecisionProposal'")
            .await,
        1
    );
    f.close().await;
}

impl Fixture {
    async fn external(&self, name: &str) -> (shadows_core::IssuedExternalConnection, Grant) {
        let issued = self
            .core
            .grants()
            .issue_external(name.into(), None, vec![self.project.clone()])
            .await
            .unwrap();
        let grant = self
            .core
            .grants()
            .external_project(&issued.connection.id, &self.project)
            .await
            .unwrap();
        (issued, grant)
    }
}

#[tokio::test]
async fn a_planners_decision_names_its_thread() {
    let f = Fixture::new().await;
    let thread = f.grant.thread_id.clone();
    let proposed = f.propose("p1", input("Queries", None, None)).await.unwrap();
    let listed = f.core.design().decisions(&f.project).await.unwrap();
    for record in [&proposed, &listed[0]] {
        assert_eq!(record.thread_id, thread);
        assert_eq!(record.grant_id, None);
        assert_eq!(record.connection_id, None);
    }
    f.close().await;
}

#[tokio::test]
async fn an_external_decision_names_its_connection() {
    let f = Fixture::new().await;
    let (issued, grant) = f.external("decision-connection").await;
    let proposed = f
        .core
        .design()
        .propose_decision(&grant, "x1".into(), input("Queries", None, None))
        .await
        .unwrap();
    let listed = f.core.design().decisions(&f.project).await.unwrap();
    for record in [&proposed, &listed[0]] {
        assert_eq!(record.thread_id, None);
        assert_eq!(record.grant_id.as_ref(), Some(&grant.id));
        assert_eq!(
            record.connection_id.as_deref(),
            Some(issued.connection.id.as_str())
        );
    }
    f.close().await;
}

#[tokio::test]
async fn an_unlinked_project_keeps_its_connection_name() {
    let f = Fixture::new().await;
    let (issued, grant) = f.external("unlinked-connection").await;
    let design = f.core.design();
    design
        .propose_decision(&grant, "x1".into(), input("Queries", None, None))
        .await
        .unwrap();
    design
        .propose_vision(
            &grant,
            shadows_core::VisionPropose {
                command_id: Some("x2".into()),
                action: shadows_core::VisionAction::Add,
                field: Some(shadows_core::VisionField::Goals),
                item_id: None,
                text: Some("Ship it".into()),
                replaces: None,
            },
        )
        .await
        .unwrap();
    f.core
        .grants()
        .update_external_projects(
            "unlink".into(),
            &issued.connection.id,
            issued.connection.project_revision,
            Vec::new(),
        )
        .await
        .unwrap();
    let connection = Some(issued.connection.id.to_string());
    let decisions = design.decisions(&f.project).await.unwrap();
    assert_eq!(decisions[0].connection_id, connection);
    let proposals = design.vision_proposals(&f.project).await.unwrap();
    assert_eq!(proposals[0].connection_id, connection);
    f.close().await;
}

impl Fixture {
    async fn accept_as(
        &self,
        grant: &Grant,
        cmd: &str,
        id: &str,
        v: i64,
    ) -> Result<DecisionRecord, DesignError> {
        self.core
            .design()
            .accept_decision_as_external(grant, Some(cmd.into()), id, v)
            .await
    }

    async fn propose_as(&self, grant: &Grant, cmd: &str, i: DecisionInput) -> DecisionRecord {
        self.core
            .design()
            .propose_decision(grant, cmd.into(), i)
            .await
            .unwrap()
    }

    async fn states(&self) -> Vec<(i64, DecisionState)> {
        (self.core.design().decisions(&self.project).await.unwrap())
            .into_iter()
            .map(|d| (d.version, d.state))
            .collect()
    }
}

#[tokio::test]
async fn an_external_agent_accepts_its_own_decision() {
    let f = Fixture::new().await;
    let (_, grant) = f.external("accepting-connection").await;
    f.propose_as(&grant, "x1", input("Queries", None, None))
        .await;
    f.accept("a1", "D1", 1).await.unwrap();
    f.propose_as(&grant, "x2", input("Queries, revised", Some("D1"), Some(1)))
        .await;
    let accepted = f.accept_as(&grant, "x3", "D1", 2).await.unwrap();
    assert_eq!(accepted.state, DecisionState::Accepted);
    let by = accepted.approved_by.unwrap();
    assert_eq!(by.principal, "user:local");
    assert_eq!(by.agent, format!("external:{}", grant.id));
    assert_eq!(
        f.states().await,
        vec![(1, DecisionState::Superseded), (2, DecisionState::Accepted)]
    );
    assert_eq!(
        f.count("SELECT count(*) FROM durable_event WHERE kind = 'DecisionAccepted'")
            .await,
        2,
        "one event per acceptance"
    );
    f.close().await;
}

#[tokio::test]
async fn another_connection_cannot_accept_it() {
    let f = Fixture::new().await;
    let (_, a) = f.external("connection-a").await;
    let (_, b) = f.external("connection-b").await;
    f.propose_as(&a, "x1", input("Queries", None, None)).await;
    let refused = f.accept_as(&b, "x2", "D1", 1).await;
    assert_eq!(code(refused.unwrap_err()), ErrorCode::GrantScope);
    assert_eq!(f.states().await, vec![(1, DecisionState::Proposed)]);
    f.close().await;
}

#[tokio::test]
async fn an_external_accept_of_an_old_version_is_stale() {
    let f = Fixture::new().await;
    let (_, grant) = f.external("stale-connection").await;
    f.propose_as(&grant, "x1", input("Queries", None, None))
        .await;
    f.propose_as(&grant, "x2", input("Again", Some("D1"), Some(1)))
        .await;
    let stale = f.accept_as(&grant, "x3", "D1", 1).await;
    assert_eq!(code(stale.unwrap_err()), ErrorCode::DecisionStale);
    f.close().await;
}

#[tokio::test]
async fn a_planner_grant_cannot_accept_through_the_external_path() {
    let f = Fixture::new().await;
    f.propose("p1", input("Queries", None, None)).await.unwrap();
    let refused = f.accept_as(&f.grant, "x1", "D1", 1).await;
    assert_eq!(code(refused.unwrap_err()), ErrorCode::GrantScope);
    assert_eq!(f.states().await, vec![(1, DecisionState::Proposed)]);
    f.close().await;
}

#[tokio::test]
async fn a_revoked_connection_cannot_accept() {
    let f = Fixture::new().await;
    let (issued, grant) = f.external("revoked-connection").await;
    f.propose_as(&grant, "x1", input("Queries", None, None))
        .await;
    f.core
        .grants()
        .update_external_projects(
            "unlink".into(),
            &issued.connection.id,
            issued.connection.project_revision,
            Vec::new(),
        )
        .await
        .unwrap();
    let refused = f.accept_as(&grant, "x2", "D1", 1).await;
    assert_eq!(code(refused.unwrap_err()), ErrorCode::GrantInvalid);
    assert_eq!(f.states().await, vec![(1, DecisionState::Proposed)]);
    f.close().await;
}

#[tokio::test]
async fn an_external_accept_replays_as_it_is_now() {
    let f = Fixture::new().await;
    let (_, grant) = f.external("replay-connection").await;
    f.propose_as(&grant, "x1", input("Queries", None, None))
        .await;
    f.accept_as(&grant, "c1", "D1", 1).await.unwrap();
    f.propose_as(&grant, "x2", input("Again", Some("D1"), Some(1)))
        .await;
    f.accept("a2", "D1", 2).await.unwrap();
    let replay = f.accept_as(&grant, "c1", "D1", 1).await.unwrap();
    assert_eq!(replay.version, 1);
    assert_eq!(replay.state, DecisionState::Superseded);
    f.close().await;
}
