use super::super::*;
use shadows_core::{Grant, MapAction, MapPropose, ProposedPart, ProposedWaiver, SendTurn};

struct Fixture {
    storage: Storage,
    core: Arc<AppCore>,
    p: ProjectId,
    grant: Grant,
    _tmp: tempfile::TempDir,
}
impl Fixture {
    async fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("proposals.sqlite3");
        let core = core_at(&path).await;
        let p = project(&core, "proposals", tmp.path()).await;
        core.plans()
            .edit_design(
                "vision".into(),
                &p,
                0,
                super::super::stage::vision("Readers"),
            )
            .await
            .unwrap();
        let thread = core
            .threads()
            .create("thread".into(), &p, "Map", None, None)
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
        let storage = Storage::open(&path).await.unwrap();
        let (grant, _) = shadows_core::Grants::issue_thread_grant_for_test(&storage, &thread.id)
            .await
            .unwrap();
        Self {
            _tmp: tmp,
            storage,
            core,
            p,
            grant,
        }
    }
    async fn close(self) {
        self.core
            .shut_down(std::time::Duration::from_secs(3), std::future::pending())
            .await
            .unwrap();
        self.storage.close().await.unwrap();
    }
}
fn first() -> MapPropose {
    MapPropose {
        command_id: None,
        action: MapAction::First,
        part_id: None,
        replaces: None,
        waivers: vec![ProposedWaiver {
            part: "frontend".into(),
            reason: "Terminal tool".into(),
        }],
        parts: ["backend", "database", "api"]
            .into_iter()
            .map(|kind| {
                let mut content = content(kind);
                content.kind = Some(kind.into());
                content.serves = vec!["G1".into()];
                content.folder = kind.into();
                content.layers = catalog_layers(kind, kind);
                ProposedPart {
                    key: kind.into(),
                    parent_key: None,
                    parent: None,
                    content,
                }
            })
            .collect(),
    }
}

#[tokio::test]
async fn a_map_proposal_names_every_finding() {
    let f = Fixture::new().await;
    let mut args = first();
    let part = &mut args.parts[0].content;
    part.folder = ".".into();
    part.contract.rules.push("UNKNOWN_RULE".into());
    part.layers.drain(..2);
    let error = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .unwrap_err();
    let message = error.to_string();
    assert_eq!(message.lines().count(), 4, "{message}");
    assert_eq!(message.matches("missing_layer:").count(), 2, "{message}");
    assert!(message.contains("invalid_path:"), "{message}");
    assert!(message.contains("unknown_rule:"), "{message}");
    let shadows_core::DesignError::MapRefused(refusal) = error else {
        panic!("expected a map refusal, got {error:?}");
    };
    let expected = [
        ("unknown_rule", "parts[0].content.contract.rules[0]"),
        ("invalid_path", "parts[0].content.folder"),
        ("missing_layer", "parts[0].content.layers"),
        ("missing_layer", "parts[0].content.layers"),
    ];
    let actual: Vec<_> = refusal
        .findings
        .iter()
        .map(|finding| (finding.code, finding.path.as_str()))
        .collect();
    assert_eq!(actual, expected);
    assert!(refusal.findings[0].allowed.iter().any(|id| id == "S1"));
    for finding in &refusal.findings[2..] {
        assert!(finding.allowed.iter().any(|id| id == "domain"));
        assert!(finding.allowed.iter().any(|id| id == "application"));
    }
    f.close().await;
}

#[tokio::test]
async fn an_added_part_finding_names_the_request_field() {
    let f = Fixture::new().await;
    approved(&f).await;
    let mut args = addition("added");
    args.parts[0]
        .content
        .contract
        .rules
        .push("UNKNOWN_RULE".into());
    let error = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .unwrap_err();
    let shadows_core::DesignError::MapRefused(refusal) = error else {
        panic!("expected a map refusal, got {error:?}");
    };
    assert_eq!(refusal.findings.len(), 1);
    assert_eq!(
        refusal.findings[0].path,
        "parts[0].content.contract.rules[0]"
    );
    f.close().await;
}

#[tokio::test]
async fn a_changed_part_names_its_own_sibling_title_collision() {
    let f = Fixture::new().await;
    approved(&f).await;
    let page = f.core.design().parts(&f.p, None, None).await.unwrap();
    let earlier = &page.items[0];
    let later = &page.items[1];
    let mut args = addition("changed");
    args.action = MapAction::Change;
    args.part_id = Some(earlier.id.clone());
    args.parts[0].content = earlier.content.clone();
    args.parts[0].content.title.clone_from(&later.content.title);
    let error = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .unwrap_err();
    let shadows_core::DesignError::MapRefused(refusal) = error else {
        panic!("expected a map refusal, got {error:?}");
    };
    assert_eq!(refusal.findings[0].code, "duplicate_sibling");
    assert_eq!(refusal.findings[0].path, "parts[0].content.title");
    f.close().await;
}

#[tokio::test]
async fn a_bad_waiver_keeps_independent_part_findings() {
    let f = Fixture::new().await;
    let mut args = first();
    args.waivers.push(ProposedWaiver {
        part: "database".into(),
        reason: "skip".into(),
    });
    let part = &mut args.parts[0].content;
    part.folder = ".".into();
    part.contract.rules.push("UNKNOWN_RULE".into());
    part.layers.drain(..2);
    let error = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .unwrap_err();
    let shadows_core::DesignError::MapRefused(refusal) = error else {
        panic!("expected a map refusal, got {error:?}");
    };
    assert_eq!(refusal.findings.len(), 5);
    assert!(refusal.findings.iter().any(|finding| {
        finding.code == "invalid_waiver"
            && finding.path == "waivers[1].part"
            && finding.allowed.iter().any(|kind| kind == "frontend")
    }));
    assert!(
        refusal
            .findings
            .iter()
            .any(|finding| finding.code == "invalid_path")
    );
    assert!(
        refusal
            .findings
            .iter()
            .any(|finding| finding.code == "unknown_rule")
    );
    assert_eq!(
        refusal
            .findings
            .iter()
            .filter(|finding| finding.code == "missing_layer")
            .count(),
        2
    );
    f.close().await;
}

#[tokio::test]
async fn roadmap_opens_once_the_map_is_approved() {
    let f = Fixture::new().await;
    let mut args = first();
    let database = args.parts.iter_mut().find(|p| p.key == "database").unwrap();
    database.parent_key = Some("backend".into());
    database.content.folder = "backend/database".into();
    database.content.layers = catalog_layers("database", "backend/database");
    database
        .content
        .layers
        .iter_mut()
        .find(|l| l.layer == "connection")
        .unwrap()
        .place = "backend/config/database.php".into();
    let proposal = f.core.design().propose_map(&f.grant, args).await.unwrap();
    f.core
        .design()
        .approve_map_proposal("approve".into(), &f.p, &proposal.id)
        .await
        .unwrap();
    let stage = f.core.design().stage(&f.p).await.unwrap();
    assert_eq!(stage.stage, shadows_core::Stage::Roadmap);
    assert!(stage.missing.is_empty(), "{:?}", stage.missing);
    assert!(!f._tmp.path().join("backend").exists());
    f.close().await;
}

#[tokio::test]
async fn equivalent_map_retries_replay_the_original_card() {
    let f = Fixture::new().await;
    let original = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let mut retry = first();
    retry.parts[0].content.title = " backend ".into();
    retry.parts[0].content.folder = "./backend/".into();
    let repeated = f
        .core
        .design()
        .propose_map(&f.grant, retry)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(original.id, repeated.id);
    let proposals = f
        .core
        .design()
        .map_proposals(&f.p)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].status, shadows_core::ProposalStatus::Pending);
    assert!(f.core.design().layout(&f.p).await.unwrap().parts.is_empty());
    f.close().await;
}

#[tokio::test]
async fn first_map_approval_records_waiver_and_replays_once() {
    let f = Fixture::new().await;
    let p = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert!(
        f.core
            .design()
            .parts(&f.p, None, None)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .items
            .is_empty()
    );
    let a = f
        .core
        .design()
        .approve_map_proposal("approve".into(), &f.p, &p.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let b = f
        .core
        .design()
        .approve_map_proposal("approve".into(), &f.p, &p.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(a, b);
    let proposals = f
        .core
        .design()
        .map_proposals(&f.p)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let approved = proposals.iter().find(|x| x.id == p.id).unwrap();
    assert_eq!(
        serde_json::to_value(approved).unwrap()["approved_by"]["agent"],
        "human"
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM design_map_version")
        .fetch_one(f.storage.reader())
        .await
        .unwrap();
    assert_eq!(count, 1);
    let reason: (String, String) =
        sqlx::query_as("SELECT reason,approved_by FROM design_part_waiver")
            .fetch_one(f.storage.reader())
            .await
            .unwrap();
    assert_eq!(reason, ("Terminal tool".into(), "local".into()));
    f.close().await;
}

#[tokio::test]
async fn a_map_proposal_approval_would_refuse_is_refused() {
    let f = Fixture::new().await;
    let mut args = first();
    args.parts.retain(|part| part.key != "database");
    let error = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .unwrap_err();
    let shadows_core::DesignError::MapRefused(refusal) = error else {
        panic!("expected a map refusal, got {error:?}");
    };
    assert!(
        refusal.findings.iter().any(|finding| {
            finding.code == "missing_kind" && finding.message.contains("database")
        })
    );
    approved(&f).await;
    f.close().await;
}

#[tokio::test]
async fn first_map_refuses_an_unserved_goal_without_writes() {
    let f = Fixture::new().await;
    let mut args = first();
    for part in &mut args.parts {
        part.content.serves.clear();
    }
    let error = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .unwrap_err();
    let shadows_core::DesignError::MapRefused(refusal) = error else {
        panic!("expected a map refusal, got {error:?}");
    };
    assert_eq!(refusal.findings[0].code, "unserved_goal");
    assert!(
        f.core
            .design()
            .parts(&f.p, None, None)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .items
            .is_empty()
    );
    f.close().await;
}

#[tokio::test]
async fn a_waiver_cannot_hide_a_mandatory_database() {
    let f = Fixture::new().await;
    let mut args = first();
    args.parts.retain(|p| p.key != "database");
    args.waivers.push(ProposedWaiver {
        part: "database".into(),
        reason: "skip".into(),
    });
    assert!(
        f.core
            .design()
            .propose_map(&f.grant, args)
            .await
            .map_err(shadows_core::CoreError::from)
            .is_err()
    );
    f.close().await;
}

#[tokio::test]
async fn a_waiver_naming_an_optional_kind_is_refused() {
    let f = Fixture::new().await;
    let mut args = first();
    args.waivers.push(ProposedWaiver {
        part: "integration".into(),
        reason: "no outside services".into(),
    });
    assert!(matches!(
        f.core
            .design()
            .propose_map(&f.grant, args)
            .await
            .map_err(shadows_core::CoreError::from),
        Err(CoreError::Refused {
            code: shadows_core::ErrorCode::MapRefused,
            ..
        })
    ));
    f.close().await;
}

async fn approved(f: &Fixture) -> shadows_core::PartId {
    let p = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    f.core
        .design()
        .approve_map_proposal("first".into(), &f.p, &p.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    f.core
        .design()
        .parts(&f.p, None, None)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .items[0]
        .id
        .clone()
}

fn addition(name: &str) -> MapPropose {
    let mut content = content(name);
    content.serves = vec!["G1".into()];
    MapPropose {
        command_id: None,
        action: MapAction::Add,
        parts: vec![ProposedPart {
            key: name.into(),
            parent_key: None,
            parent: None,
            content,
        }],
        part_id: None,
        waivers: vec![],
        replaces: None,
    }
}

#[tokio::test]
async fn a_part_change_is_outdated_by_its_served_item_only() {
    let f = Fixture::new().await;
    let id = approved(&f).await;
    let mut changed = f
        .core
        .plans()
        .design_part(&f.p, &id)
        .await
        .unwrap()
        .part
        .content;
    changed.title = "changed".into();
    let mut args = addition("changed");
    args.action = MapAction::Change;
    args.part_id = Some(id);
    args.parts[0].content = changed;
    let p = f
        .core
        .design()
        .propose_map(&f.grant, args)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let rev = f
        .core
        .design()
        .vision(&f.p)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .revision;
    f.core
        .plans()
        .edit_design(
            "G2".into(),
            &f.p,
            rev,
            vec![DesignOp::VisionItemAdd {
                field: shadows_core::VisionField::Goals,
                text: "new goal".into(),
            }],
        )
        .await
        .unwrap();
    assert!(
        !f.core
            .design()
            .map_proposals(&f.p)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .iter()
            .find(|i| i.id == p.id)
            .unwrap()
            .outdated
    );
    f.core
        .plans()
        .edit_design(
            "G1".into(),
            &f.p,
            rev + 1,
            vec![DesignOp::VisionItemPut {
                id: "G1".into(),
                text: "changed goal".into(),
            }],
        )
        .await
        .unwrap();
    assert!(
        f.core
            .design()
            .map_proposals(&f.p)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .iter()
            .find(|i| i.id == p.id)
            .unwrap()
            .outdated
    );
    assert!(
        f.core
            .design()
            .approve_map_proposal("stale".into(), &f.p, &p.id)
            .await
            .map_err(shadows_core::CoreError::from)
            .is_err()
    );
    f.close().await;
}

#[tokio::test]
async fn approval_rechecks_vision_completeness_for_an_independent_addition() {
    let f = Fixture::new().await;
    approved(&f).await;
    let p = f
        .core
        .design()
        .propose_map(&f.grant, addition("notifications"))
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    f.core
        .plans()
        .edit_design(
            "empty-users".into(),
            &f.p,
            2,
            vec![DesignOp::VisionItemRemove { id: "U1".into() }],
        )
        .await
        .unwrap();
    assert!(
        !f.core
            .design()
            .map_proposals(&f.p)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .iter()
            .find(|i| i.id == p.id)
            .unwrap()
            .outdated
    );
    assert!(matches!(
        f.core
            .design()
            .approve_map_proposal("incomplete".into(), &f.p, &p.id)
            .await
            .map_err(shadows_core::CoreError::from),
        Err(CoreError::Refused {
            code: shadows_core::ErrorCode::StageBlocked,
            ..
        })
    ));
    assert_eq!(
        f.core
            .design()
            .parts(&f.p, None, None)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()
            .items
            .len(),
        3
    );
    f.close().await;
}

#[tokio::test]
async fn a_second_add_with_the_same_identity_is_refused_at_approval() {
    let f = Fixture::new().await;
    approved(&f).await;
    let a = f
        .core
        .design()
        .propose_map(&f.grant, addition("notifications"))
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let mut second = addition("NOTIFICATIONS");
    second.parts[0].content.design = "other".into();
    let b = f
        .core
        .design()
        .propose_map(&f.grant, second)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    f.core
        .design()
        .approve_map_proposal("add-first".into(), &f.p, &a.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert!(
        f.core
            .design()
            .approve_map_proposal("add-second".into(), &f.p, &b.id)
            .await
            .map_err(shadows_core::CoreError::from)
            .is_err()
    );
    f.close().await;
}

#[tokio::test]
async fn proposals_pin_the_turns_standards_not_newer_additions() {
    let f = Fixture::new().await;
    f.core
        .standards()
        .save_standards_additions(
            "new-standards".into(),
            &f.p,
            shadows_core::StandardsAdditions::default(),
        )
        .await
        .unwrap();
    let p = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let pin: Option<String> = sqlx::query_scalar(
        "SELECT standards_additions_version_id FROM design_map_proposal WHERE id=?",
    )
    .bind(&p.id)
    .fetch_one(f.storage.reader())
    .await
    .unwrap();
    assert!(pin.is_none());
    assert!(
        f.core
            .design()
            .map_proposals(&f.p)
            .await
            .map_err(shadows_core::CoreError::from)
            .unwrap()[0]
            .outdated
    );
    assert!(
        f.core
            .design()
            .approve_map_proposal("stale-standards".into(), &f.p, &p.id)
            .await
            .map_err(shadows_core::CoreError::from)
            .is_err()
    );
    f.close().await;
}

/// Approves a first map where `database` sits inside `backend`; answers
/// `(backend, database, api)`.
async fn nested(
    f: &Fixture,
) -> (
    shadows_core::PartId,
    shadows_core::PartId,
    shadows_core::PartId,
) {
    let mut args = first();
    let database = args.parts.iter_mut().find(|p| p.key == "database").unwrap();
    database.parent_key = Some("backend".into());
    database.content.folder = "backend/database".into();
    database.content.layers = catalog_layers("database", "backend/database");
    database
        .content
        .layers
        .iter_mut()
        .find(|l| l.layer == "connection")
        .unwrap()
        .place = "backend/config/database.php".into();
    let proposal = f.core.design().propose_map(&f.grant, args).await.unwrap();
    f.core
        .design()
        .approve_map_proposal("nested".into(), &f.p, &proposal.id)
        .await
        .unwrap();
    let top = f.core.design().parts(&f.p, None, None).await.unwrap().items;
    let kind = |k: &str| {
        top.iter()
            .find(|p| p.content.kind.as_deref() == Some(k))
            .unwrap()
            .id
            .clone()
    };
    let (backend, api) = (kind("backend"), kind("api"));
    let database = f
        .core
        .design()
        .parts(&f.p, Some(&backend), None)
        .await
        .unwrap()
        .items[0]
        .id
        .clone();
    (backend, database, api)
}

fn change_of(
    key: &str,
    id: &shadows_core::PartId,
    parent: Option<&shadows_core::PartId>,
    folder: &str,
) -> MapPropose {
    let mut args = first();
    let mut part = args.parts.into_iter().find(|p| p.key == key).unwrap();
    part.content.folder = folder.into();
    part.content.layers = catalog_layers(key, folder);
    if key == "database" && folder.starts_with("backend/") {
        part.content
            .layers
            .iter_mut()
            .find(|l| l.layer == "connection")
            .unwrap()
            .place = "backend/config/database.php".into();
    }
    part.parent = parent.cloned();
    args.parts = vec![part];
    args.action = MapAction::Change;
    args.part_id = Some(id.clone());
    args.waivers.clear();
    args
}

async fn children(f: &Fixture, parent: Option<&shadows_core::PartId>) -> Vec<shadows_core::PartId> {
    let page = f.core.design().parts(&f.p, parent, None).await.unwrap();
    page.items.into_iter().map(|p| p.id).collect()
}

#[tokio::test]
async fn a_map_change_moves_a_part_under_another() {
    let f = Fixture::new().await;
    let (backend, _, api) = nested(&f).await;
    let args = change_of("api", &api, Some(&backend), "backend/api");
    let card = f.core.design().propose_map(&f.grant, args).await.unwrap();
    assert_eq!(card.old_parent, None);
    f.core
        .design()
        .approve_map_proposal("move".into(), &f.p, &card.id)
        .await
        .unwrap();
    assert!(children(&f, Some(&backend)).await.contains(&api));
    assert!(!children(&f, None).await.contains(&api));
    f.close().await;
}

#[tokio::test]
async fn a_map_change_with_its_current_parent_does_not_move() {
    let f = Fixture::new().await;
    let (backend, database, _) = nested(&f).await;
    let mut args = change_of("database", &database, Some(&backend), "backend/database");
    args.parts[0].content.title = "Renamed database".into();
    let card = f.core.design().propose_map(&f.grant, args).await.unwrap();
    assert_eq!(card.old_parent, Some(backend.clone()));
    f.core
        .design()
        .approve_map_proposal("keep".into(), &f.p, &card.id)
        .await
        .unwrap();
    assert_eq!(children(&f, Some(&backend)).await, vec![database]);
    f.close().await;
}

#[tokio::test]
async fn a_map_change_with_no_parent_moves_to_the_top() {
    let f = Fixture::new().await;
    let (backend, database, _) = nested(&f).await;
    let args = change_of("database", &database, None, "database");
    let card = f.core.design().propose_map(&f.grant, args).await.unwrap();
    assert_eq!(card.old_parent, Some(backend.clone()));
    f.core
        .design()
        .approve_map_proposal("top".into(), &f.p, &card.id)
        .await
        .unwrap();
    assert!(children(&f, Some(&backend)).await.is_empty());
    assert!(children(&f, None).await.contains(&database));
    f.close().await;
}

#[tokio::test]
async fn a_map_change_into_its_own_descendant_is_refused() {
    let f = Fixture::new().await;
    let (backend, database, api) = nested(&f).await;
    let args = change_of("backend", &backend, Some(&database), "backend");
    assert!(f.core.design().propose_map(&f.grant, args).await.is_err());
    let own = change_of("backend", &backend, Some(&backend), "backend");
    assert!(f.core.design().propose_map(&f.grant, own).await.is_err());

    // A deeper valid chain: backend > database > api.
    let deeper = change_of("api", &api, Some(&database), "backend/database/api");
    let card = f.core.design().propose_map(&f.grant, deeper).await.unwrap();
    f.core
        .design()
        .approve_map_proposal("deeper".into(), &f.p, &card.id)
        .await
        .unwrap();
    assert!(children(&f, Some(&database)).await.contains(&api));
    let into_grandchild = change_of("backend", &backend, Some(&api), "backend");
    assert!(
        f.core
            .design()
            .propose_map(&f.grant, into_grandchild)
            .await
            .is_err()
    );
    let top = children(&f, None).await;
    assert!(top.contains(&backend) && !top.contains(&api));
    assert!(children(&f, Some(&backend)).await.contains(&database));
    assert!(children(&f, Some(&database)).await.contains(&api));
    f.close().await;
}

#[tokio::test]
async fn a_map_change_still_refuses_parent_key() {
    let f = Fixture::new().await;
    let (_, database, _) = nested(&f).await;
    let mut args = change_of("database", &database, None, "database");
    args.parts[0].parent_key = Some("backend".into());
    assert!(matches!(
        f.core
            .design()
            .propose_map(&f.grant, args)
            .await
            .map_err(shadows_core::CoreError::from),
        Err(CoreError::Refused {
            code: shadows_core::ErrorCode::InvalidCommand,
            ..
        })
    ));
    f.close().await;
}

/// The id of the vision item whose text is `text`.
async fn item_id(f: &Fixture, text: &str) -> String {
    let vision = f
        .core
        .design()
        .vision(&f.p)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let json = serde_json::to_value(&vision).unwrap();
    fn find(value: &serde_json::Value, text: &str) -> Option<String> {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("text").and_then(|t| t.as_str()) == Some(text) {
                    return map.get("id").and_then(|i| i.as_str()).map(str::to_owned);
                }
                map.values().find_map(|v| find(v, text))
            }
            serde_json::Value::Array(items) => items.iter().find_map(|v| find(v, text)),
            _ => None,
        }
    }
    find(&json, text).unwrap()
}

async fn vision_edit(f: &Fixture, command: &str, op: DesignOp) {
    let rev = f
        .core
        .design()
        .vision(&f.p)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .revision;
    f.core
        .plans()
        .edit_design(command.into(), &f.p, rev, vec![op])
        .await
        .unwrap();
}

async fn map_card(f: &Fixture, id: &str) -> shadows_core::MapProposal {
    f.core
        .design()
        .map_proposals(&f.p)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .into_iter()
        .find(|i| i.id == id)
        .unwrap()
}

#[tokio::test]
async fn a_first_map_stays_valid_after_a_vision_change_it_does_not_serve() {
    let f = Fixture::new().await;
    let p = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .unwrap();
    let boundary = item_id(&f, "B").await;
    vision_edit(
        &f,
        "boundary",
        DesignOp::VisionItemPut {
            id: boundary,
            text: "No payments".into(),
        },
    )
    .await;
    assert!(!map_card(&f, &p.id).await.outdated);
    f.core
        .design()
        .approve_map_proposal("approve".into(), &f.p, &p.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    f.close().await;
}

#[tokio::test]
async fn a_first_map_is_outdated_by_an_edit_of_an_item_it_serves() {
    let f = Fixture::new().await;
    let p = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .unwrap();
    vision_edit(
        &f,
        "goal",
        DesignOp::VisionItemPut {
            id: "G1".into(),
            text: "changed goal".into(),
        },
    )
    .await;
    assert!(map_card(&f, &p.id).await.outdated);
    assert!(
        f.core
            .design()
            .approve_map_proposal("stale".into(), &f.p, &p.id)
            .await
            .is_err()
    );
    let parts = f.core.design().parts(&f.p, None, None).await.unwrap();
    assert!(parts.items.is_empty());
    f.close().await;
}

#[tokio::test]
async fn a_first_map_is_refused_for_a_goal_added_after_it() {
    let f = Fixture::new().await;
    let p = f
        .core
        .design()
        .propose_map(&f.grant, first())
        .await
        .unwrap();
    vision_edit(
        &f,
        "G2",
        DesignOp::VisionItemAdd {
            field: shadows_core::VisionField::Goals,
            text: "new goal".into(),
        },
    )
    .await;
    assert!(!p.unserved.contains(&"G2".to_string()));
    let card = map_card(&f, &p.id).await;
    assert!(!card.outdated);
    assert!(
        card.unserved.contains(&"G2".to_string()),
        "{:?}",
        card.unserved
    );
    let error = f
        .core
        .design()
        .approve_map_proposal("approve".into(), &f.p, &p.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap_err();
    assert!(
        matches!(
            &error,
            shadows_core::CoreError::Refused {
                code: shadows_core::ErrorCode::StageBlocked,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(error.to_string().contains("G2"), "{error}");
    let parts = f.core.design().parts(&f.p, None, None).await.unwrap();
    assert!(parts.items.is_empty());
    f.close().await;
}
