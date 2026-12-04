//! Declines are final, replayable user commands published on the project stream.

use std::sync::Arc;

use shadows_core::testing::{EventCursor, LiveHandles, Storage, acp};
use shadows_core::{AppCore, CoreParts, DecisionInput, DeclineTarget, VisionPropose};

#[tokio::test]
async fn decline_replays_in_the_project_stream_and_cannot_be_approved() {
    let tmp = tempfile::tempdir().unwrap();
    let storage = Arc::new(
        Storage::open(&tmp.path().join("decline.sqlite3"))
            .await
            .unwrap(),
    );
    let runtime = Arc::new(AppCore::runtime_for_tests(storage.clone()).await.unwrap().0);
    let core = AppCore::assemble(CoreParts {
        operations: AppCore::operations_for_tests(storage.clone()),
        secrets: shadows_core::testing::secrets(storage.clone(), None),
        storage: storage.clone(),
        runtime,
        sessions: acp::fake_sessions(storage),
        handles: Arc::new(LiveHandles::default()),
        bus: tokio::sync::broadcast::channel(32).0,
        ui: tokio::sync::broadcast::channel(32).0,
        mcp_url: acp::MCP_URL.into(),
    });
    let project = core
        .project_lifecycle()
        .create(
            "create".into(),
            "declines",
            "Declines",
            tmp.path().to_str().unwrap(),
        )
        .await
        .unwrap()
        .id;
    let connection = core
        .grants()
        .issue_external("issue".into(), None, vec![project.clone()])
        .await
        .unwrap()
        .connection;
    let grant = core
        .grants()
        .external_project(&connection.id, &project)
        .await
        .unwrap();
    let design = core.design();
    let proposal = design.propose_vision(&grant, serde_json::from_value::<VisionPropose>(
        serde_json::json!({"command_id":"vision","action":"add","field":"goals","text":"Ship"})
    ).unwrap()).await.unwrap();
    let target = DeclineTarget::Vision(proposal.id.clone());
    for _ in 0..2 {
        let answer = design
            .decline_proposal("decline".into(), &project, target.clone())
            .await
            .unwrap();
        assert_eq!(answer.id, proposal.id);
        assert_eq!(answer.kind, "vision");
    }
    let error = design
        .approve_vision_proposal("approve".into(), &project, &proposal.id)
        .await
        .unwrap_err();
    assert_eq!(error.to_string(), "this proposal was declined");
    let error = design
        .approve_vision_proposal_as_agent(&grant, Some("agent".into()), &proposal.id)
        .await
        .unwrap_err();
    assert_eq!(error.to_string(), "this proposal was declined");

    let mut previous = None;
    for version in 1..=2 {
        let revision = design
            .propose_decision(
                &grant,
                format!("decision-{version}"),
                DecisionInput {
                    id: previous.clone(),
                    expected_version: previous.as_ref().map(|_| 1),
                    title: "SQLx".into(),
                    decision: "Use SQLx".into(),
                    rationale: "Checked queries".into(),
                    source: String::new(),
                },
            )
            .await
            .unwrap();
        previous = Some(revision.id.clone());
        if version == 1 {
            design
                .accept_decision("accept-v1".into(), &project, &revision.id, 1)
                .await
                .unwrap();
        } else {
            design
                .decline_proposal(
                    "decline-v2".into(),
                    &project,
                    DeclineTarget::Decision {
                        id: revision.id,
                        version: 2,
                    },
                )
                .await
                .unwrap();
        }
    }
    let waiting = serde_json::to_value(design.waiting(&project).await.unwrap()).unwrap();
    assert_eq!(waiting["items"], serde_json::json!([]));
    let answered = waiting["answered"].as_array().unwrap();
    assert!(
        answered
            .iter()
            .any(|a| a["item"]["version"] == 1 && a["outcome"] == "approved")
    );
    assert!(
        answered
            .iter()
            .any(|a| a["item"]["version"] == 2 && a["outcome"] == "declined")
    );
    let events = core
        .events()
        .read_project_events_after(EventCursor(0), &project, 100)
        .await
        .unwrap();
    for kind in ["VisionProposalDeclined", "DecisionDeclined"] {
        assert_eq!(events.iter().filter(|event| event.kind == kind).count(), 1);
    }
}
