//! An agent withdraws its own pending card; Waiting answers it as Withdrawn.

use std::sync::Arc;

use shadows_core::testing::{EventCursor, LiveHandles, Storage, acp};
use shadows_core::{
    AppCore, CoreParts, DecisionInput, DeclineTarget, Grant, ProjectId, SendTurn, VisionAction,
    VisionField, VisionPropose,
};

struct Fixture {
    core: Arc<AppCore>,
    project: ProjectId,
    grant: Grant,
    planner: Grant,
    _directory: tempfile::TempDir,
}

impl Fixture {
    async fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(
            Storage::open(&directory.path().join("waiting.db"))
                .await
                .unwrap(),
        );
        let runtime = Arc::new(AppCore::runtime_for_tests(storage.clone()).await.unwrap().0);
        let core = AppCore::assemble(CoreParts {
            operations: AppCore::operations_for_tests(storage.clone()),
            secrets: shadows_core::testing::secrets(storage.clone(), None),
            storage: storage.clone(),
            runtime,
            sessions: acp::fake_sessions(storage.clone()),
            handles: Arc::new(LiveHandles::default()),
            bus: tokio::sync::broadcast::channel(32).0,
            ui: tokio::sync::broadcast::channel(32).0,
            mcp_url: acp::MCP_URL.into(),
        });
        let project = core
            .project_lifecycle()
            .create(
                "create".into(),
                "waiting",
                "Waiting",
                directory.path().to_str().unwrap(),
            )
            .await
            .unwrap()
            .id;
        let connection = core
            .grants()
            .issue_external("connection".into(), None, vec![project.clone()])
            .await
            .unwrap()
            .connection;
        let grant = core
            .grants()
            .external_project(&connection.id, &project)
            .await
            .unwrap();
        let thread = core
            .threads()
            .create("thread".into(), &project, "Planner", None, None)
            .await
            .unwrap()
            .id;
        core.turns()
            .send(
                thread.clone(),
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
        let (planner, _) = shadows_core::Grants::issue_thread_grant_for_test(&storage, &thread)
            .await
            .unwrap();
        Self {
            core,
            project,
            grant,
            planner,
            _directory: directory,
        }
    }

    async fn decision_by(
        &self,
        grant: &Grant,
        command: &str,
        previous: Option<(&str, i64)>,
    ) -> serde_json::Value {
        let revision = self
            .core
            .design()
            .propose_decision(
                grant,
                command.into(),
                DecisionInput {
                    id: previous.map(|(id, _)| id.into()),
                    expected_version: previous.map(|(_, version)| version),
                    title: command.into(),
                    decision: "Use SQLx".into(),
                    rationale: "Checked queries".into(),
                    source: String::new(),
                },
            )
            .await
            .unwrap();
        serde_json::to_value(revision).unwrap()
    }

    async fn vision(&self, grant: &Grant, command: &str, text: &str) -> serde_json::Value {
        let proposal = self
            .core
            .design()
            .propose_vision(
                grant,
                VisionPropose {
                    command_id: Some(command.into()),
                    action: VisionAction::Add,
                    field: Some(VisionField::Goals),
                    item_id: None,
                    text: Some(text.into()),
                    replaces: None,
                },
            )
            .await
            .unwrap();
        serde_json::to_value(proposal).unwrap()
    }

    async fn waiting(&self) -> serde_json::Value {
        let waiting = self.core.design().waiting(&self.project).await.unwrap();
        serde_json::to_value(waiting).unwrap()
    }
}

fn decision_target(id: &serde_json::Value, version: i64) -> DeclineTarget {
    DeclineTarget::Decision {
        id: id.as_str().unwrap().into(),
        version,
    }
}

fn vision_target(id: &serde_json::Value) -> DeclineTarget {
    DeclineTarget::Vision(id.as_str().unwrap().into())
}

#[tokio::test]
async fn a_planner_withdraws_its_own_pending_card() {
    let f = Fixture::new().await;
    let planner = f.planner.clone();
    let vision = f.vision(&planner, "turn-vision", "Sell books").await;
    let decision = f.decision_by(&planner, "turn-decision", None).await;
    let design = f.core.design();
    design
        .withdraw_proposal(&planner, None, vision_target(&vision["id"]))
        .await
        .unwrap();
    design
        .withdraw_proposal(&planner, None, decision_target(&decision["id"], 1))
        .await
        .unwrap();
    let response = f.waiting().await;
    assert_eq!(response["items"], serde_json::json!([]));
    let answered = response["answered"].as_array().unwrap();
    assert_eq!(answered.len(), 2);
    for item in answered {
        assert_eq!(item["outcome"], "withdrawn");
        assert!(item["item"]["withdrawn_at"].is_string());
    }
    let read = design.vision_proposals(&f.project).await.unwrap();
    let card = read.iter().find(|p| p.id == vision["id"]).unwrap();
    assert_eq!(card.status, shadows_core::ProposalStatus::Superseded);
    assert!(card.withdrawn_at.is_some());
    assert!(
        design
            .approve_vision_proposal("approve".into(), &f.project, &card.id)
            .await
            .is_err()
    );
    let events = f
        .core
        .events()
        .read_project_events_after(EventCursor(0), &f.project, 100)
        .await
        .unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == "ProposalWithdrawn")
            .count(),
        2
    );
}

#[tokio::test]
async fn an_agent_withdraws_only_its_own_pending_card() {
    let f = Fixture::new().await;
    let planner = f.planner.clone();
    let external = f.grant.clone();
    let design = f.core.design();
    let mine = f.vision(&planner, "turn-mine", "Sell books").await;
    let theirs = f.vision(&external, "theirs", "Lend books").await;
    let refused = design
        .withdraw_proposal(&external, Some("w1".into()), vision_target(&mine["id"]))
        .await
        .unwrap_err();
    assert!(matches!(
        shadows_core::CoreError::from(refused),
        shadows_core::CoreError::Refused {
            code: shadows_core::ErrorCode::GrantScope,
            ..
        }
    ));
    let refused = design
        .withdraw_proposal(&planner, None, vision_target(&theirs["id"]))
        .await
        .unwrap_err();
    assert!(matches!(
        shadows_core::CoreError::from(refused),
        shadows_core::CoreError::Refused {
            code: shadows_core::ErrorCode::GrantScope,
            ..
        }
    ));
    design
        .approve_vision_proposal("approve".into(), &f.project, mine["id"].as_str().unwrap())
        .await
        .unwrap();
    let refused = design
        .withdraw_proposal(&planner, None, vision_target(&mine["id"]))
        .await
        .unwrap_err();
    assert!(
        matches!(refused, shadows_core::DesignError::InvalidCommand(_)),
        "{refused:?}"
    );
    let v1 = f.decision_by(&planner, "turn-v1", None).await;
    f.decision_by(&planner, "turn-v2", Some((v1["id"].as_str().unwrap(), 1)))
        .await;
    let refused = design
        .withdraw_proposal(&planner, None, decision_target(&v1["id"], 1))
        .await
        .unwrap_err();
    assert!(
        matches!(refused, shadows_core::DesignError::DecisionStale(_)),
        "{refused:?}"
    );
    let events = f
        .core
        .events()
        .read_project_events_after(EventCursor(0), &f.project, 100)
        .await
        .unwrap();
    assert!(events.iter().all(|e| e.kind != "ProposalWithdrawn"));
}

#[tokio::test]
async fn an_external_withdraw_replays_once() {
    let f = Fixture::new().await;
    let external = f.grant.clone();
    let design = f.core.design();
    let card = f.vision(&external, "card", "Sell books").await;
    let missing = design
        .withdraw_proposal(&external, None, vision_target(&card["id"]))
        .await
        .unwrap_err();
    assert!(
        matches!(missing, shadows_core::DesignError::InvalidCommand(_)),
        "{missing:?}"
    );
    let first = design
        .withdraw_proposal(&external, Some("w1".into()), vision_target(&card["id"]))
        .await
        .unwrap();
    let again = design
        .withdraw_proposal(&external, Some("w1".into()), vision_target(&card["id"]))
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(first).unwrap(),
        serde_json::to_value(again).unwrap()
    );
    let events = f
        .core
        .events()
        .read_project_events_after(EventCursor(0), &f.project, 100)
        .await
        .unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == "ProposalWithdrawn")
            .count(),
        1
    );
}
