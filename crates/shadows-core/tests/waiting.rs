//! Waiting items and their history come from one project snapshot.

use std::sync::Arc;

use shadows_core::testing::{LiveHandles, Storage, acp};
use shadows_core::{
    AppCore, CoreParts, DecisionInput, Grant, ProjectId, VisionAction, VisionField, VisionPropose,
};

struct Fixture {
    core: Arc<AppCore>,
    project: ProjectId,
    grant: Grant,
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
        Self {
            core,
            project,
            grant,
            _directory: directory,
        }
    }

    async fn decision(&self, command: &str, previous: Option<(&str, i64)>) -> serde_json::Value {
        let revision = self
            .core
            .design()
            .propose_decision(
                &self.grant,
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
