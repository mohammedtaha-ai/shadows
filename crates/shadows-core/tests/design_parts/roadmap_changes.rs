//! Roadmap changes after the first: add, change and remove one outcome,
//! each outdated only by its own outcome or the parts it references.
use super::roadmap::{Fixture, refused};
use super::*;
use shadows_core::{ErrorCode, OutcomeId, RoadmapAction, RoadmapPropose};

async fn roadmap_tree(f: &Fixture) -> (OutcomeId, OutcomeId) {
    f.approve_first().await;
    let root = f
        .core
        .design()
        .outcomes(&f.p, None, None)
        .await
        .unwrap()
        .items[0]
        .id
        .clone();
    let child = f
        .core
        .design()
        .outcomes(&f.p, Some(&root), None)
        .await
        .unwrap()
        .items[0]
        .id
        .clone();
    (root, child)
}

fn remove(outcome: &OutcomeId) -> RoadmapPropose {
    RoadmapPropose {
        command_id: None,
        action: RoadmapAction::Remove,
        outcomes: vec![],
        outcome_id: Some(outcome.clone()),
        replaces: None,
    }
}

async fn link_plan(f: &Fixture, outcome: OutcomeId) {
    let plan = f
        .core
        .plans()
        .start_draft(
            &f.grant,
            DraftStart {
                title: Some("Plan".into()),
                goal: Some("Goal".into()),
                plan_id: None,
                reason: None,
                command_id: None,
                parts: vec![],
                outcomes: Vec::new(),
            },
        )
        .await
        .unwrap()
        .plan_id;
    let revision = f.core.design().vision(&f.p).await.unwrap().revision;
    f.core
        .plans()
        .edit_design(
            "link-outcome".into(),
            &f.p,
            revision,
            vec![DesignOp::PlanLinkPut {
                anchor: DesignAnchor::Outcome(outcome),
                plan,
            }],
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn a_roadmap_remove_of_a_planned_outcome_is_refused() {
    let f = Fixture::new(true).await;
    let (_, child) = roadmap_tree(&f).await;
    link_plan(&f, child.clone()).await;
    let error = f
        .core
        .plans()
        .propose_roadmap(&f.grant, remove(&child))
        .await
        .unwrap_err();
    let shadows_core::PlansError::Design(shadows_core::DesignError::MapRefused(refusal)) = error
    else {
        panic!("expected a roadmap refusal, got {error:?}");
    };
    assert_eq!(refusal.findings[0].code, "outcome_has_plans");
    f.close().await;
}

#[tokio::test]
async fn a_roadmap_change_under_its_own_child_is_refused() {
    let f = Fixture::new(true).await;
    let (root, child) = roadmap_tree(&f).await;
    let mut args = f.first();
    args.action = RoadmapAction::Change;
    args.outcome_id = Some(root);
    args.outcomes.truncate(1);
    args.outcomes[0].parent = Some(child);
    let error = f
        .core
        .plans()
        .propose_roadmap(&f.grant, args)
        .await
        .unwrap_err();
    let shadows_core::PlansError::Design(shadows_core::DesignError::MapRefused(refusal)) = error
    else {
        panic!("expected a roadmap refusal, got {error:?}");
    };
    assert_eq!(refusal.findings[0].code, "outcome_cycle");
    f.close().await;
}

#[tokio::test]
async fn a_remove_planned_after_its_proposal_is_refused_at_approval() {
    let f = Fixture::new(true).await;
    let (_, child) = roadmap_tree(&f).await;
    let card = f
        .core
        .plans()
        .propose_roadmap(&f.grant, remove(&child))
        .await
        .unwrap();
    link_plan(&f, child.clone()).await;
    refused(
        f.core
            .plans()
            .approve_roadmap_proposal("blocked".into(), &f.p, &card.id)
            .await
            .map_err(CoreError::from),
        ErrorCode::StageBlocked,
        "outcome has children or plans",
    );
    f.close().await;
}

#[tokio::test]
async fn add_change_and_remove_work_after_the_first_roadmap() {
    let f = Fixture::new(true).await;
    f.approve_first().await;
    let roots = f
        .core
        .design()
        .outcomes(&f.p, None, None)
        .await
        .unwrap()
        .items;
    let login = roots[0].clone();
    let mut add = f.first();
    add.action = RoadmapAction::Add;
    add.outcomes = vec![f.outcome("billing", None, &[2])];
    let added = f.core.plans().propose_roadmap(&f.grant, add).await.unwrap();
    f.core
        .plans()
        .approve_roadmap_proposal("add".into(), &f.p, &added.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(
        f.core
            .design()
            .outcomes(&f.p, None, None)
            .await
            .unwrap()
            .items
            .len(),
        2
    );
    let mut change = f.first();
    change.action = RoadmapAction::Change;
    change.outcome_id = Some(login.id.clone());
    change.outcomes = vec![f.outcome("login", None, &[3])];
    let changed = f
        .core
        .plans()
        .propose_roadmap(&f.grant, change)
        .await
        .unwrap();
    assert_eq!(changed.old.as_ref().unwrap().title, "login");
    f.core
        .plans()
        .approve_roadmap_proposal("change".into(), &f.p, &changed.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let view = f
        .core
        .plans()
        .design_outcome(&f.p, &login.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(view.parts, vec![f.parts[3].clone()]);
    assert_eq!(view.outcome.revision, login.revision + 1);
    let error = f
        .core
        .plans()
        .propose_roadmap(&f.grant, remove(&login.id))
        .await
        .unwrap_err();
    let shadows_core::PlansError::Design(shadows_core::DesignError::MapRefused(refusal)) = error
    else {
        panic!("expected a roadmap refusal, got {error:?}");
    };
    assert_eq!(refusal.findings[0].code, "outcome_has_children");
    let billing = f
        .core
        .design()
        .outcomes(&f.p, None, None)
        .await
        .unwrap()
        .items[1]
        .clone();
    let gone = f
        .core
        .plans()
        .propose_roadmap(&f.grant, remove(&billing.id))
        .await
        .unwrap();
    f.core
        .plans()
        .approve_roadmap_proposal("gone".into(), &f.p, &gone.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(
        f.core
            .design()
            .outcomes(&f.p, None, None)
            .await
            .unwrap()
            .items
            .len(),
        1
    );
    f.close().await;
}

#[tokio::test]
async fn a_hand_edit_of_the_outcome_outdates_its_pending_change() {
    let f = Fixture::new(true).await;
    f.approve_first().await;
    let login = f
        .core
        .design()
        .outcomes(&f.p, None, None)
        .await
        .unwrap()
        .items[0]
        .clone();
    let mut change = f.first();
    change.action = RoadmapAction::Change;
    change.outcome_id = Some(login.id.clone());
    change.outcomes = vec![f.outcome("login", None, &[0])];
    let card = f
        .core
        .plans()
        .propose_roadmap(&f.grant, change)
        .await
        .unwrap();
    let mut content = login.content.clone();
    content.intended_result = "by hand".into();
    let put = DesignOp::OutcomePut {
        id: login.id.clone(),
        content,
    };
    let revision = f.core.design().vision(&f.p).await.unwrap().revision;
    f.core
        .plans()
        .edit_design("hand".into(), &f.p, revision, vec![put])
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert!(
        f.proposals()
            .await
            .iter()
            .find(|c| c.id == card.id)
            .unwrap()
            .outdated
    );
    f.close().await;
}

#[tokio::test]
async fn a_change_moves_its_outcome_to_the_parent_it_names() {
    let f = Fixture::new(true).await;
    f.approve_first().await;
    let login = f
        .core
        .design()
        .outcomes(&f.p, None, None)
        .await
        .unwrap()
        .items[0]
        .clone();
    let sso = f
        .core
        .design()
        .outcomes(&f.p, Some(&login.id), None)
        .await
        .unwrap()
        .items[0]
        .clone();
    let mut change = f.first();
    change.action = RoadmapAction::Change;
    change.outcome_id = Some(sso.id.clone());
    change.outcomes = vec![f.outcome("sso", None, &[1])];
    let card = f
        .core
        .plans()
        .propose_roadmap(&f.grant, change)
        .await
        .unwrap();
    assert_eq!(card.old_parent.as_ref(), Some(&login.id));
    f.core
        .plans()
        .approve_roadmap_proposal("move".into(), &f.p, &card.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let moved = f
        .core
        .plans()
        .design_outcome(&f.p, &sso.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(moved.outcome.parent, None);
    let mut back = f.first();
    back.action = RoadmapAction::Change;
    back.outcome_id = Some(sso.id.clone());
    back.outcomes = vec![f.outcome("sso", None, &[1])];
    back.outcomes[0].parent = Some(login.id.clone());
    let card = f
        .core
        .plans()
        .propose_roadmap(&f.grant, back)
        .await
        .unwrap();
    f.core
        .plans()
        .approve_roadmap_proposal("back".into(), &f.p, &card.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let moved = f
        .core
        .plans()
        .design_outcome(&f.p, &sso.id)
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert_eq!(moved.outcome.parent, Some(login.id.clone()));
    f.close().await;
}

#[tokio::test]
async fn tying_a_plan_to_a_part_leaves_a_pending_card_valid() {
    let f = Fixture::new(true).await;
    f.approve_first().await;
    let mut add = f.first();
    add.action = RoadmapAction::Add;
    add.outcomes = vec![f.outcome("billing", None, &[0])];
    let card = f.core.plans().propose_roadmap(&f.grant, add).await.unwrap();
    let plan = f
        .core
        .plans()
        .start_draft(
            &f.grant,
            DraftStart {
                title: Some("Plan".into()),
                goal: Some("Goal".into()),
                plan_id: None,
                reason: None,
                command_id: None,
                parts: vec![],
                outcomes: Vec::new(),
            },
        )
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap()
        .plan_id;
    let link = DesignOp::PlanLinkPut {
        anchor: DesignAnchor::Part(f.parts[0].clone()),
        plan,
    };
    let revision = f.core.design().vision(&f.p).await.unwrap().revision;
    f.core
        .plans()
        .edit_design("link".into(), &f.p, revision, vec![link])
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let outdated = |cards: Vec<shadows_core::RoadmapProposal>| {
        cards.iter().find(|c| c.id == card.id).unwrap().outdated
    };
    assert!(
        !outdated(f.proposals().await),
        "a plan link is not a part change"
    );
    let part = f
        .core
        .plans()
        .design_part(&f.p, &f.parts[0])
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    let mut content = part.part.content.clone();
    content.responsibility = "Changed by hand".into();
    let put = DesignOp::PartPut {
        id: f.parts[0].clone(),
        content,
    };
    let revision = f.core.design().vision(&f.p).await.unwrap().revision;
    f.core
        .plans()
        .edit_design("part".into(), &f.p, revision, vec![put])
        .await
        .map_err(shadows_core::CoreError::from)
        .unwrap();
    assert!(
        outdated(f.proposals().await),
        "a content change outdates it"
    );
    f.close().await;
}
