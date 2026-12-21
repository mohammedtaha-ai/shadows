//! Waiting items and their history come from one project snapshot.

use std::sync::Arc;

use shadows_core::testing::{LiveHandles, Storage, acp};
use shadows_core::{
    AppCore, CoreParts, DecisionInput, Grant, ProjectId, SendTurn, ThreadId, VisionAction,
    VisionField, VisionPropose,
};

struct Fixture {
    core: Arc<AppCore>,
    project: ProjectId,
    grant: Grant,
    planner: Grant,
    thread: ThreadId,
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
            thread,
            _directory: directory,
        }
    }

    async fn decision(&self, command: &str, previous: Option<(&str, i64)>) -> serde_json::Value {
        self.decision_by(&self.grant, command, previous).await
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

    /// The ordinal of the card entry of `kind` in the Planner's thread.
    async fn card_ordinal(&self, kind: &str) -> i64 {
        let entries = self.core.threads().entries(&self.thread).await.unwrap();
        let entry = entries
            .iter()
            .find(|e| serde_json::to_value(e.kind).unwrap() == kind)
            .unwrap();
        entry.ordinal
    }

    async fn waiting(&self) -> serde_json::Value {
        let waiting = self.core.design().waiting(&self.project).await.unwrap();
        serde_json::to_value(waiting).unwrap()
    }
}

#[tokio::test]
async fn waiting_holds_the_latest_external_revision_and_classifies_the_older_one() {
    let f = Fixture::new().await;
    let design = f.core.design();
    let v1 = f.decision("v1", None).await;
    f.decision("v2", Some((v1["id"].as_str().unwrap(), 1)))
        .await;
    let vision = design
        .propose_vision(
            &f.grant,
            VisionPropose {
                command_id: Some("vision".into()),
                action: VisionAction::Add,
                field: Some(VisionField::Goals),
                item_id: None,
                text: Some("Sell books".into()),
                replaces: None,
            },
        )
        .await
        .unwrap();
    let response = serde_json::to_value(design.waiting(&f.project).await.unwrap()).unwrap();
    let items = response["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .any(|i| i["kind"] == "vision" && i["id"] == vision.id)
    );
    assert!(
        items
            .iter()
            .any(|i| i["kind"] == "decision" && i["version"] == 2)
    );
    let answered = response["answered"].as_array().unwrap();
    assert_eq!(answered.len(), 1);
    assert_eq!(answered[0]["outcome"], "superseded");
    assert_eq!(answered[0]["item"]["version"], 1);
    assert_eq!(answered[0]["item"]["state"], "proposed");
}

#[tokio::test]
async fn waiting_lists_the_planners_pending_cards_and_decisions() {
    let f = Fixture::new().await;
    let planner = f.planner.clone();
    let vision = f.vision(&planner, "turn-vision", "Sell books").await;
    let decision = f.decision_by(&planner, "turn-decision", None).await;
    let response = f.waiting().await;
    let items = response["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{items:#?}");
    assert_eq!(items[0]["kind"], "vision");
    assert_eq!(items[0]["id"], vision["id"]);
    assert_eq!(items[1]["kind"], "decision");
    assert_eq!(items[1]["id"], decision["id"]);
    for item in items {
        assert_eq!(item["thread_id"], f.thread.as_str());
        assert!(item["grant_id"].is_null());
    }
    assert_eq!(
        items[0]["entry_ordinal"],
        f.card_ordinal("VisionProposal").await
    );
    assert_eq!(
        items[1]["entry_ordinal"],
        f.card_ordinal("DecisionProposal").await
    );
    // The answer, like the card it wrote, carries none: a read names the entry.
    assert!(decision["entry_ordinal"].is_null());
}

#[tokio::test]
async fn waiting_answers_the_planners_approved_and_declined_cards() {
    let f = Fixture::new().await;
    let planner = f.planner.clone();
    let vision = f.vision(&planner, "turn-vision", "Sell books").await;
    let decision = f.decision_by(&planner, "turn-decision", None).await;
    let other = f.vision(&planner, "turn-other", "Lend books").await;
    let design = f.core.design();
    design
        .approve_vision_proposal("approve".into(), &f.project, vision["id"].as_str().unwrap())
        .await
        .unwrap();
    design
        .decline_proposal(
            "decline".into(),
            &f.project,
            shadows_core::DeclineTarget::Decision {
                id: decision["id"].as_str().unwrap().into(),
                version: 1,
            },
        )
        .await
        .unwrap();
    let response = f.waiting().await;
    let items = response["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], other["id"]);
    let answered = response["answered"].as_array().unwrap();
    let outcome = |id: &serde_json::Value| {
        answered
            .iter()
            .find(|a| &a["item"]["id"] == id)
            .map(|a| a["outcome"].clone())
    };
    assert_eq!(outcome(&vision["id"]), Some("approved".into()));
    assert_eq!(outcome(&decision["id"]), Some("declined".into()));
}

#[tokio::test]
async fn an_external_item_has_no_entry_ordinal() {
    let f = Fixture::new().await;
    let grant = f.grant.clone();
    f.vision(&grant, "vision", "Sell books").await;
    let response = f.waiting().await;
    let items = response["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert!(items[0]["grant_id"].is_string());
    assert!(items[0]["entry_ordinal"].is_null());
}
