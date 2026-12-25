//! What a project's structure decides about its map.
use super::*;
use shadows_core::{
    DesignError, Grant, MapAction, MapProposal, MapPropose, Misfit, ProposedPart, ProposedWaiver,
};

struct Fixture {
    core: Arc<AppCore>,
    storage: Storage,
    p: ProjectId,
    /// An agent outside Shadows: what it proposes is held to what the project uses now.
    agent: Grant,
    _tmp: tempfile::TempDir,
}

impl Fixture {
    async fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("structures.sqlite3");
        let core = core_at(&path).await;
        core.standards().start().await.unwrap();
        let p = project(&core, "structures", tmp.path()).await;
        let vision = super::stage::vision("Readers");
        core.plans()
            .edit_design("vision".into(), &p, 0, vision)
            .await
            .unwrap();
        let connection = core
            .grants()
            .issue_external("agent".into(), None, vec![p.clone()])
            .await
            .unwrap()
            .connection;
        let agent = core
            .grants()
            .external_project(&connection.id, &p)
            .await
            .unwrap();
        Self {
            storage: Storage::open(&path).await.unwrap(),
            core,
            p,
            agent,
            _tmp: tmp,
        }
    }

    async fn choose(&self, id: &str) {
        self.choose_version(id, 1).await;
    }

    async fn choose_version(&self, id: &str, number: i64) {
        self.core
            .standards()
            .choose_structure(format!("choose-{id}"), &self.p, id.into(), number)
            .await
            .unwrap();
    }

    async fn propose(
        &self,
        parts: Vec<PartContent>,
        waived: &[&str],
    ) -> Result<MapProposal, DesignError> {
        let args = MapPropose {
            command_id: Some(format!("propose-{}", parts[0].title)),
            action: MapAction::First,
            part_id: None,
            replaces: None,
            waivers: (waived.iter())
                .map(|kind| ProposedWaiver {
                    part: (*kind).into(),
                    reason: "Not needed".into(),
                })
                .collect(),
            parts: (parts.into_iter())
                .map(|content| ProposedPart {
                    key: content.title.clone(),
                    parent_key: None,
                    parent: None,
                    content,
                })
                .collect(),
        };
        self.core.design().propose_map(&self.agent, args).await
    }

    async fn approve(&self, proposal: &MapProposal) -> Result<(), DesignError> {
        self.core
            .design()
            .approve_map_proposal("approve".into(), &self.p, &proposal.id)
            .await
            .map(drop)
    }

    async fn parts(&self) -> Vec<shadows_core::Part> {
        let page = self.core.design().parts(&self.p, None, None).await.unwrap();
        page.items
    }

    async fn close(self) {
        self.core
            .shut_down(std::time::Duration::from_secs(5), std::future::pending())
            .await
            .unwrap();
        self.storage.close().await.unwrap();
    }
}

fn part(kind: &str, layers: &[&str]) -> PartContent {
    PartContent {
        kind: Some(kind.into()),
        serves: vec!["G1".into()],
        layers: (layers.iter())
            .map(|layer| PartLayer {
                layer: (*layer).into(),
                place: format!("{kind}/{layer}"),
                not_used: None,
            })
            .collect(),
        ..content(kind)
    }
}

fn full_map() -> Vec<PartContent> {
    ["backend", "database", "api"]
        .map(|kind| PartContent {
            layers: catalog_layers(kind, kind),
            ..part(kind, &[])
        })
        .into()
}

#[tokio::test]
async fn a_frontend_alone_is_a_whole_map_in_react() {
    let f = Fixture::new().await;
    let site = || vec![part("frontend", &["screens", "features", "data_access"])];
    let refused = f.propose(site(), &["api"]).await.unwrap_err().to_string();
    assert!(refused.contains("backend"), "{refused}");

    f.choose("react").await;
    let proposal = f.propose(site(), &[]).await.unwrap();
    f.approve(&proposal).await.unwrap();
    let stage = f.core.design().stage(&f.p).await.unwrap();
    assert_eq!(stage.stage, shadows_core::Stage::Roadmap);
    assert_eq!(stage.missing, Vec::<String>::new());
    let layout = f.core.design().layout(&f.p).await.unwrap();
    assert_eq!(
        (layout.structure.as_str(), layout.standards_base),
        ("react", 1)
    );
    assert!(!layout.parts[0].rules.iter().any(|rule| rule.id == "S10"));
    let recorded: (String, String) = sqlx::query_as(
        "SELECT p.standards_structure, v.standards_structure
           FROM design_map_proposal p JOIN design_map_version v ON v.proposal_id = p.id",
    )
    .fetch_one(f.storage.reader())
    .await
    .unwrap();
    assert_eq!(recorded, ("react".into(), "react".into()));
    f.close().await;
}

#[tokio::test]
async fn a_small_app_is_one_part_that_holds_its_own_tables() {
    let f = Fixture::new().await;
    f.choose("small").await;
    let proposal = f.propose(vec![part("app", &["features"])], &[]).await;
    f.approve(&proposal.unwrap()).await.unwrap();
    let app = f.parts().await.remove(0);
    let table = serde_json::from_value(serde_json::json!({
        "part_id": app.id,
        "content": {"kind": "table", "name": "notes", "purpose": "The notes.",
                    "columns": [{"name": "id", "type_name": "text", "primary_key": true}]}
    }));
    let written = f
        .core
        .design()
        .put_element_for(&f.agent, "table".into(), table.unwrap())
        .await
        .unwrap();
    assert_eq!(written.part_id, Some(app.id));
    f.close().await;
}

#[tokio::test]
async fn a_waiting_map_is_outdated_once_the_structure_changes() {
    let f = Fixture::new().await;
    let proposal = f.propose(full_map(), &["frontend"]).await.unwrap();
    f.choose("small").await;
    assert!(f.core.design().map_proposals(&f.p).await.unwrap()[0].outdated);
    assert!(f.approve(&proposal).await.is_err());
    assert_eq!(f.parts().await.len(), 0);
    f.close().await;
}

#[tokio::test]
async fn a_map_card_names_the_structure_it_was_written_for() {
    let f = Fixture::new().await;
    f.propose(full_map(), &["frontend"]).await.unwrap();
    f.choose("small").await;
    let card = f.core.design().map_proposals(&f.p).await.unwrap().remove(0);
    let structure = card.structure.unwrap();
    assert_eq!(
        (structure.id.as_str(), structure.name.as_str()),
        ("full", "Full")
    );
    f.close().await;
}

#[tokio::test]
async fn what_a_structure_would_not_fit_is_said_before_it_is_chosen_as_it_is_after() {
    let f = Fixture::new().await;
    let proposal = f.propose(full_map(), &["frontend"]).await.unwrap();
    f.approve(&proposal).await.unwrap();
    let additions = serde_json::from_value(serde_json::json!({
        "rules": [], "parts": [{"name": "app", "owns": "The desktop shell"}]
    }));
    f.core
        .standards()
        .save_standards_additions("additions".into(), &f.p, additions.unwrap())
        .await
        .unwrap();
    let grant = shadows_core::ExceptionGrant {
        path: "legacy".into(),
        to_layer: "database.schema".into(),
        reason: "Until it is rewritten".into(),
        ends: None,
    };
    f.core
        .standards()
        .grant_exception("grant".into(), &f.p, grant)
        .await
        .unwrap();

    let offered = f.core.design().structure_options(&f.p).await.unwrap();
    assert_eq!(offered.len(), 4);
    let used = f.core.design().project_structure(&f.p).await.unwrap();
    assert_eq!(used.structure.id, "full", "looking at them chose none");
    for option in offered {
        f.choose_version(&option.id, option.number).await;
        let now = f.core.design().project_structure(&f.p).await.unwrap();
        assert_eq!(option.does_not_fit, now.does_not_fit, "{}", option.id);
    }
    f.close().await;
}

#[tokio::test]
async fn an_exception_the_new_structure_has_no_layer_for_is_named_and_no_longer_given() {
    let f = Fixture::new().await;
    let grant = shadows_core::ExceptionGrant {
        path: "legacy".into(),
        to_layer: "database.schema".into(),
        reason: "Until it is rewritten".into(),
        ends: None,
    };
    let standards = f.core.standards();
    standards
        .grant_exception("grant".into(), &f.p, grant)
        .await
        .unwrap();
    let given = f.core.design().layout(&f.p).await.unwrap().exceptions;
    assert_eq!(given.len(), 1);

    f.choose("react").await;
    let now = f.core.design().project_structure(&f.p).await.unwrap();
    let expected = Misfit::UnknownException {
        exception_id: now.exceptions[0].id.clone(),
        path: "legacy".into(),
        to_layer: "database.schema".into(),
    };
    assert_eq!(now.does_not_fit, vec![expected]);
    let given = f.core.design().layout(&f.p).await.unwrap().exceptions;
    assert_eq!(given.len(), 0);
    f.close().await;
}

#[tokio::test]
async fn changing_the_structure_names_what_no_longer_fits_and_changes_no_part() {
    let f = Fixture::new().await;
    let proposal = f.propose(full_map(), &["frontend"]).await.unwrap();
    f.approve(&proposal).await.unwrap();
    let before = f.parts().await;
    let fits = f.core.design().project_structure(&f.p).await.unwrap();
    assert_eq!(
        (fits.structure.id.as_str(), fits.does_not_fit),
        ("full", vec![])
    );

    f.choose("react").await;
    let now = f.core.design().project_structure(&f.p).await.unwrap();
    assert_eq!(now.structure.name, "React");
    let mut expected = vec![Misfit::MissingKind {
        kind: "frontend".into(),
    }];
    expected.extend(before.iter().map(|part| Misfit::UnknownKind {
        part_id: part.id.clone(),
        title: part.content.title.clone(),
        kind: part.content.kind.clone().unwrap(),
    }));
    assert_eq!(now.does_not_fit, expected);
    assert_eq!(f.parts().await, before);

    // Its files still have their owners, and one part can be put right while others wait.
    let layout = f.core.design().layout(&f.p).await.unwrap();
    assert_eq!(layout.owners("database/schema/users.sql").len(), 2);
    let revision = f.core.design().vision(&f.p).await.unwrap().revision;
    let content = part("frontend", &["screens"]);
    let fixed = DesignOp::PartPut {
        id: before[0].id.clone(),
        content,
    };
    f.core
        .plans()
        .edit_design("fix".into(), &f.p, revision, vec![fixed])
        .await
        .unwrap();
    let left = f.core.design().project_structure(&f.p).await.unwrap();
    assert_eq!(left.does_not_fit.len(), 2, "{:?}", left.does_not_fit);
    f.close().await;
}
