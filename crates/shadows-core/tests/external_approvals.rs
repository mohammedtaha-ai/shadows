//! An external agent approves its own vision, map and roadmap proposals once the person
//! answered its question: recorded as `external:<grant>` on the person's behalf, refused for
//! another connection's or a Planner's proposal, and for a first map carrying a waiver.

use std::sync::Arc;

use shadows_core::testing::{LiveHandles, Storage, acp};
use shadows_core::{
    AppCore, CoreError, CoreParts, DesignOp, ErrorCode, Grant, MapAction, MapPropose, PartContent,
    PartLayer, ProjectId, ProposalStatus, ProposedPart, ProposedWaiver, SendTurn, VisionAction,
    VisionField, VisionPropose,
};

struct Fixture {
    core: Arc<AppCore>,
    storage: Arc<Storage>,
    project: ProjectId,
    a: (shadows_core::IssuedExternalConnection, Grant),
    b: Grant,
    _tmp: tempfile::TempDir,
}

fn vision() -> Vec<DesignOp> {
    [
        (VisionField::Purpose, "Sell books"),
        (VisionField::Users, "Readers"),
        (VisionField::Goals, "G"),
        (VisionField::Boundaries, "B"),
        (VisionField::TechnicalDirection, "Rust"),
    ]
    .into_iter()
    .map(|(field, text)| DesignOp::VisionItemAdd {
        field,
        text: text.into(),
    })
    .collect()
}

/// The layers each kind's catalog asks for, placed inside its folder.
fn layers(kind: &str) -> Vec<PartLayer> {
    let ids: &[&str] = match kind {
        "backend" => &[
            "domain",
            "application",
            "interface",
            "infrastructure",
            "composition",
        ],
        "database" => &["schema", "migrations", "connection"],
        "api" => &["contract"],
        "frontend" => &["screens", "features", "data_access"],
        _ => &[],
    };
    ids.iter()
        .map(|id| PartLayer {
            layer: (*id).into(),
            place: format!("{kind}/{id}"),
            not_used: None,
        })
        .collect()
}

/// A first map of `kinds`, waiving every catalog kind it leaves out.
fn first_map(command_id: &str, kinds: &[&str], waive: &[&str]) -> MapPropose {
    MapPropose {
        command_id: Some(command_id.into()),
        action: MapAction::First,
        part_id: None,
        replaces: None,
        waivers: waive
            .iter()
            .map(|part| ProposedWaiver {
                part: (*part).into(),
                reason: "Terminal tool".into(),
            })
            .collect(),
        parts: kinds
            .iter()
            .map(|kind| ProposedPart {
                key: (*kind).into(),
                parent_key: None,
                parent: None,
                content: PartContent {
                    title: (*kind).into(),
                    responsibility: format!("Own {kind}"),
                    design: "Design".into(),
                    kind: Some((*kind).into()),
                    folder: (*kind).into(),
                    layers: layers(kind),
                    serves: vec!["G1".into()],
                    ..Default::default()
                },
            })
            .collect(),
    }
}

fn add_goal(command_id: &str, text: &str) -> VisionPropose {
    VisionPropose {
        command_id: Some(command_id.into()),
        action: VisionAction::Add,
        field: Some(VisionField::Goals),
        item_id: None,
        text: Some(text.into()),
        replaces: None,
    }
}

fn code(error: impl Into<CoreError>) -> ErrorCode {
    match error.into() {
        CoreError::Refused { code, .. } => code,
        other => panic!("not a refusal: {other:?}"),
    }
}

impl Fixture {
    async fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Arc::new(Storage::open(&tmp.path().join("x.sqlite3")).await.unwrap());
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
                "project".into(),
                "approvals",
                "Approvals",
                tmp.path().to_str().unwrap(),
            )
            .await
            .unwrap()
            .id;
        core.plans()
            .edit_design("vision".into(), &project, 0, vision())
            .await
            .unwrap();
        let mut grants = Vec::new();
        for name in ["connection-a", "connection-b"] {
            let issued = core
                .grants()
                .issue_external(name.into(), None, vec![project.clone()])
                .await
                .unwrap();
            let grant = core
                .grants()
                .external_project(&issued.connection.id, &project)
                .await
                .unwrap();
            grants.push((issued, grant));
        }
        let b = grants.pop().unwrap().1;
        let a = grants.pop().unwrap();
        Self {
            core,
            storage,
            project,
            a,
            b,
            _tmp: tmp,
        }
    }

    fn grant(&self) -> &Grant {
        &self.a.1
    }

    /// The `approved_by` every external approval records.
    fn approved_by(&self) -> serde_json::Value {
        serde_json::json!({
            "principal": "user:local",
            "agent": format!("external:{}", self.grant().id),
            "request": null,
        })
    }

    async fn vision_proposal(&self, command_id: &str) -> shadows_core::VisionProposal {
        self.core
            .design()
            .propose_vision(self.grant(), add_goal(command_id, "Ship it"))
            .await
            .unwrap()
    }

    async fn vision_status(&self, id: &str) -> shadows_core::VisionProposal {
        self.core
            .design()
            .vision_proposals(&self.project)
            .await
            .unwrap()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
    }

    async fn command_results(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM design_command_result")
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

#[tokio::test]
async fn an_external_agent_approves_its_own_vision_proposal() {
    let f = Fixture::new().await;
    let proposal = f.vision_proposal("propose").await;
    f.core
        .design()
        .approve_vision_proposal_as_agent(f.grant(), Some("approve".into()), &proposal.id)
        .await
        .unwrap();
    let now = f.vision_status(&proposal.id).await;
    assert_eq!(now.status, ProposalStatus::Approved);
    assert_eq!(
        serde_json::to_value(&now.approved_by).unwrap(),
        f.approved_by()
    );
    f.close().await;
}

#[tokio::test]
async fn an_external_agent_approves_its_own_map_and_roadmap() {
    let f = Fixture::new().await;
    let design = f.core.design();
    let map = design
        .propose_map(
            f.grant(),
            first_map("map", &["backend", "database", "api", "frontend"], &[]),
        )
        .await
        .unwrap();
    design
        .approve_map_proposal_as_agent(f.grant(), Some("approve-map".into()), &map.id)
        .await
        .unwrap();
    let maps = design.map_proposals(&f.project).await.unwrap();
    assert_eq!(maps[0].status, ProposalStatus::Approved);
    assert_eq!(
        serde_json::to_value(&maps[0].approved_by).unwrap(),
        f.approved_by()
    );

    let parts: Vec<_> = design
        .parts(&f.project, None, None)
        .await
        .unwrap()
        .items
        .into_iter()
        .map(|part| part.id)
        .collect();
    let roadmap = f
        .core
        .plans()
        .propose_roadmap(
            f.grant(),
            shadows_core::RoadmapPropose {
                command_id: Some("roadmap".into()),
                action: shadows_core::RoadmapAction::First,
                outcomes: vec![shadows_core::ProposedOutcome {
                    key: "login".into(),
                    parent_key: None,
                    parent: None,
                    content: shadows_core::OutcomeContent {
                        title: "Login".into(),
                        intended_result: "Login works".into(),
                        acceptance: vec!["Login is accepted".into()],
                        built_from: vec![],
                    },
                    parts: parts.clone(),
                }],
                outcome_id: None,
                replaces: None,
            },
        )
        .await
        .unwrap();
    f.core
        .plans()
        .approve_roadmap_proposal_as_agent(f.grant(), Some("approve-roadmap".into()), &roadmap.id)
        .await
        .unwrap();
    let roadmaps = design.roadmap_proposals(&f.project).await.unwrap();
    assert_eq!(roadmaps[0].status, ProposalStatus::Approved);
    assert_eq!(
        serde_json::to_value(&roadmaps[0].approved_by).unwrap(),
        f.approved_by()
    );
    f.close().await;
}

#[tokio::test]
async fn an_external_first_map_with_a_waiver_needs_the_button() {
    let f = Fixture::new().await;
    let design = f.core.design();
    let map = design
        .propose_map(
            f.grant(),
            first_map("map", &["backend", "database", "api"], &["frontend"]),
        )
        .await
        .unwrap();
    let refused = design
        .approve_map_proposal_as_agent(f.grant(), Some("approve-map".into()), &map.id)
        .await
        .unwrap_err();
    assert_eq!(code(refused), ErrorCode::InvalidCommand);
    let maps = design.map_proposals(&f.project).await.unwrap();
    assert_eq!(maps[0].status, ProposalStatus::Pending);
    f.close().await;
}

#[tokio::test]
async fn another_connection_cannot_approve_it() {
    let f = Fixture::new().await;
    let proposal = f.vision_proposal("propose").await;
    let refused = f
        .core
        .design()
        .approve_vision_proposal_as_agent(&f.b, Some("approve".into()), &proposal.id)
        .await
        .unwrap_err();
    assert_eq!(code(refused), ErrorCode::GrantScope);
    assert_eq!(
        f.vision_status(&proposal.id).await.status,
        ProposalStatus::Pending
    );
    f.close().await;
}

#[tokio::test]
async fn an_external_agent_cannot_approve_a_planners_proposal() {
    let f = Fixture::new().await;
    let thread = f
        .core
        .threads()
        .create("thread".into(), &f.project, "Planner", None, None)
        .await
        .unwrap();
    f.core
        .turns()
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
    let (planner, _) = shadows_core::Grants::issue_thread_grant_for_test(&f.storage, &thread.id)
        .await
        .unwrap();
    let proposal = f
        .core
        .design()
        .propose_vision(&planner, add_goal("ignored", "Planner's goal"))
        .await
        .unwrap();
    let refused = f
        .core
        .design()
        .approve_vision_proposal_as_agent(f.grant(), Some("approve".into()), &proposal.id)
        .await
        .unwrap_err();
    assert_eq!(code(refused), ErrorCode::GrantScope);
    assert_eq!(
        f.vision_status(&proposal.id).await.status,
        ProposalStatus::Pending
    );
    f.close().await;
}

#[tokio::test]
async fn an_external_approval_needs_a_command_id_and_replays() {
    let f = Fixture::new().await;
    let proposal = f.vision_proposal("propose").await;
    let design = f.core.design();
    let missing = design
        .approve_vision_proposal_as_agent(f.grant(), None, &proposal.id)
        .await
        .unwrap_err();
    assert_eq!(code(missing), ErrorCode::InvalidCommand);
    let first = design
        .approve_vision_proposal_as_agent(f.grant(), Some("approve".into()), &proposal.id)
        .await
        .unwrap();
    let again = design
        .approve_vision_proposal_as_agent(f.grant(), Some("approve".into()), &proposal.id)
        .await
        .unwrap();
    assert_eq!(again, first);
    f.close().await;
}

#[tokio::test]
async fn a_revoked_connection_cannot_approve() {
    let f = Fixture::new().await;
    let proposal = f.vision_proposal("propose").await;
    let before = f.command_results().await;
    f.core
        .grants()
        .revoke_external("revoke".into(), &f.a.0.connection.id)
        .await
        .unwrap();
    let refused = f
        .core
        .design()
        .approve_vision_proposal_as_agent(f.grant(), Some("approve".into()), &proposal.id)
        .await
        .unwrap_err();
    assert_eq!(code(refused), ErrorCode::GrantInvalid);
    assert_eq!(
        f.vision_status(&proposal.id).await.status,
        ProposalStatus::Pending
    );
    assert_eq!(f.command_results().await, before);
    f.close().await;
}
