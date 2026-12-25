use core_plans::for_tests::{Ops, Rules};
use core_plans::{
    AcceptanceItem, Link, LinkKind, PlanContent, PlanOp, Problem, TaskContent, TaskTier, Tier,
};

fn task(n: u32, title: &str) -> TaskContent {
    TaskContent {
        phases: Vec::new(),
        contract: None,
        number: n,
        title: title.into(),
        goal: format!("goal {n}"),
        reads: vec![],
        writes: vec![format!("src/t{n}")],
        acceptance: vec![AcceptanceItem {
            number: 1,
            text: format!("T{n} works"),
        }],
    }
}
fn empty() -> PlanContent {
    PlanContent {
        bindings: Vec::new(),
        title: "Login".into(),
        goal: "people can log in".into(),
        tasks: Default::default(),
        links: vec![],
    }
}
fn needs(task: u32, after: u32) -> Link {
    Link {
        task,
        after: after.into(),
        kind: LinkKind::Needs,
        label: "api".into(),
        waiting_items: vec![],
    }
}
fn messages(p: Vec<Problem>) -> Vec<String> {
    p.into_iter().map(|p| p.message).collect()
}

#[test]
fn adding_and_linking_in_one_edit_is_valid() {
    let a = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd {
                task: task(1, "table"),
            },
            PlanOp::TaskAdd {
                task: task(2, "api"),
            },
            PlanOp::LinkPut { link: needs(2, 1) },
        ],
    )
    .unwrap();
    assert_eq!(a.content.tasks.len(), 2);
    assert_eq!(a.changed_tasks, vec![1, 2]);
    assert_eq!(a.summary, "3 changes: added T1, added T2, linked T2 → T1");
}

#[test]
fn task_add_refuses_a_number_in_use() {
    let base = Ops::apply(
        &empty(),
        &[PlanOp::TaskAdd {
            task: task(4, "screen"),
        }],
    )
    .unwrap()
    .content;
    let err = Ops::apply(
        &base,
        &[PlanOp::TaskAdd {
            task: task(4, "other"),
        }],
    )
    .unwrap_err();
    assert_eq!(
        messages(err),
        vec!["T4 already exists; use task_update to change it"]
    );
    assert_eq!(base.tasks[&4].title, "screen");
}

#[test]
fn task_update_refuses_an_unknown_number() {
    let err = Ops::apply(&empty(), &[PlanOp::TaskUpdate { task: task(9, "x") }]).unwrap_err();
    assert_eq!(messages(err), vec!["T9 does not exist in this plan"]);
}

#[test]
fn two_operations_on_one_task_in_one_edit_are_refused() {
    let err = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(1, "a") },
            PlanOp::TaskUpdate { task: task(1, "b") },
        ],
    )
    .unwrap_err();
    assert_eq!(messages(err), vec!["two operations on T1 in one edit"]);
}

#[test]
fn removing_a_linked_task_is_refused_until_its_links_go() {
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(1, "a") },
            PlanOp::TaskAdd { task: task(2, "b") },
            PlanOp::LinkPut { link: needs(2, 1) },
        ],
    )
    .unwrap()
    .content;
    let err = Ops::apply(&base, &[PlanOp::TaskRemove { number: 1 }]).unwrap_err();
    assert_eq!(messages(err), vec!["T1 is still linked from T2"]);
    let ok = Ops::apply(
        &base,
        &[
            PlanOp::LinkRemove {
                task: 2,
                after: 1.into(),
                kind: LinkKind::Needs,
            },
            PlanOp::TaskRemove { number: 1 },
        ],
    );
    assert!(ok.is_ok());
}

#[test]
fn a_cycle_across_both_kinds_is_refused() {
    // T2 needs T4, and part of T4 waits for T2:
    // complete(T4) → start(T2) → complete(T2) → complete(T4).
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(2, "a") },
            PlanOp::TaskAdd { task: task(4, "b") },
        ],
    )
    .unwrap()
    .content;
    let err = Ops::apply(
        &base,
        &[
            PlanOp::LinkPut { link: needs(2, 4) },
            PlanOp::LinkPut {
                link: Link {
                    task: 4,
                    after: 2.into(),
                    kind: LinkKind::CompletesAfter,
                    label: "mail".into(),
                    waiting_items: vec![1],
                },
            },
        ],
    )
    .unwrap_err();
    assert_eq!(messages(err), vec!["these links form a cycle: T2, T4"]);
}

#[test]
fn completes_after_alone_in_both_directions_is_a_cycle() {
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(1, "a") },
            PlanOp::TaskAdd { task: task(2, "b") },
        ],
    )
    .unwrap()
    .content;
    let wait = |t, a: u32| Link {
        task: t,
        after: a.into(),
        kind: LinkKind::CompletesAfter,
        label: "x".into(),
        waiting_items: vec![1],
    };
    let err = Ops::apply(
        &base,
        &[
            PlanOp::LinkPut { link: wait(1, 2) },
            PlanOp::LinkPut { link: wait(2, 1) },
        ],
    )
    .unwrap_err();
    assert_eq!(messages(err), vec!["these links form a cycle: T1, T2"]);
}

#[test]
fn a_task_after_a_cycle_is_not_named_in_it() {
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(1, "a") },
            PlanOp::TaskAdd { task: task(2, "b") },
            PlanOp::TaskAdd { task: task(3, "c") },
        ],
    )
    .unwrap()
    .content;
    let err = Ops::apply(
        &base,
        &[
            PlanOp::LinkPut { link: needs(1, 2) },
            PlanOp::LinkPut { link: needs(2, 1) },
            PlanOp::LinkPut { link: needs(3, 2) },
        ],
    )
    .unwrap_err();
    assert_eq!(messages(err), vec!["these links form a cycle: T1, T2"]);
}

#[test]
fn completes_after_one_way_with_needs_the_other_way_is_valid() {
    // T3 needs T2; part of T3 waits for T8 — no cycle.
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd {
                task: task(2, "api"),
            },
            PlanOp::TaskAdd {
                task: task(3, "reset"),
            },
            PlanOp::TaskAdd {
                task: task(8, "mail"),
            },
        ],
    )
    .unwrap()
    .content;
    let ok = Ops::apply(
        &base,
        &[
            PlanOp::LinkPut { link: needs(3, 2) },
            PlanOp::LinkPut {
                link: Link {
                    task: 3,
                    after: 8.into(),
                    kind: LinkKind::CompletesAfter,
                    label: "email sender".into(),
                    waiting_items: vec![1],
                },
            },
        ],
    );
    assert!(ok.is_ok());
}

#[test]
fn waiting_items_must_exist_on_the_waiting_task() {
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(1, "a") },
            PlanOp::TaskAdd { task: task(2, "b") },
        ],
    )
    .unwrap()
    .content;
    let err = Ops::apply(
        &base,
        &[PlanOp::LinkPut {
            link: Link {
                task: 2,
                after: 1.into(),
                kind: LinkKind::CompletesAfter,
                label: "x".into(),
                waiting_items: vec![5],
            },
        }],
    )
    .unwrap_err();
    assert_eq!(messages(err), vec!["T2 has no acceptance item 5"]);
}

#[test]
fn a_link_to_a_missing_task_or_to_itself_is_refused() {
    let base = Ops::apply(&empty(), &[PlanOp::TaskAdd { task: task(1, "a") }])
        .unwrap()
        .content;
    assert_eq!(
        messages(Ops::apply(&base, &[PlanOp::LinkPut { link: needs(1, 7) }]).unwrap_err()),
        vec!["the link from T1 names T7, which does not exist"]
    );
    assert_eq!(
        messages(Ops::apply(&base, &[PlanOp::LinkPut { link: needs(1, 1) }]).unwrap_err()),
        vec!["T1 cannot be linked to itself"]
    );
}

#[test]
fn a_draft_may_lack_goals_but_approval_lists_what_is_missing() {
    let mut t = task(3, "bare");
    t.goal = String::new();
    t.acceptance.clear();
    let a = Ops::apply(&empty(), &[PlanOp::TaskAdd { task: t }]).unwrap();
    assert!(Rules::edit_problems(&a.content).is_empty());
    assert_eq!(
        messages(Rules::approval_problems(&a.content)),
        vec!["T3 has no goal", "T3 has no acceptance item"]
    );
}

#[test]
fn an_acceptance_item_no_check_proves_is_named_and_blocks_nothing() {
    let item = |number, text: &str| AcceptanceItem {
        number,
        text: text.into(),
    };
    let mut built = task(1, "Take orders");
    built.acceptance = vec![
        item(1, "An order is made"),
        item(2, "A retry makes one order"),
    ];
    built.contract = serde_json::from_value(serde_json::json!({
        "files": [{"path": "src/t1", "action": "create", "purpose": "The orders"}],
        "checks": [{"id": "c1", "run": ["node", "--test"], "proves": [1]}]
    }))
    .unwrap();
    let mut wording = task(2, "Reword the guide");
    wording.writes = vec!["docs/guide.md".into()];
    let tasks = [built, wording].map(|task| PlanOp::TaskAdd { task });
    let content = Ops::apply(&empty(), &tasks).unwrap().content;
    let mut tiers = TaskTier::of_plan(&content);
    let unproven = Rules::unproven(&content, &tiers);
    let named: Vec<_> = (unproven.iter().map(|u| (u.task, u.item, u.text.as_str()))).collect();
    assert_eq!(named, [(1, 2, "A retry makes one order")]);
    // The person may ask for less care, and still sees what nobody proves.
    (tiers[0].chosen, tiers[0].tier) = (Some(Tier::Words), Tier::Words);
    assert_eq!(Rules::unproven(&content, &tiers), unproven);
    assert!(Rules::approval_problems(&content).is_empty());
}

#[test]
fn removing_the_waiting_task_names_the_task_it_waits_for_once() {
    let base = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd { task: task(1, "a") },
            PlanOp::TaskAdd { task: task(2, "b") },
            PlanOp::LinkPut { link: needs(2, 1) },
        ],
    )
    .unwrap()
    .content;
    let err = Ops::apply(&base, &[PlanOp::TaskRemove { number: 2 }]).unwrap_err();
    assert_eq!(messages(err), vec!["T2 is still linked to T1"]);
}

#[test]
fn an_empty_edit_is_refused() {
    assert_eq!(
        messages(Ops::apply(&empty(), &[]).unwrap_err()),
        vec!["an edit needs at least one operation"]
    );
}

#[test]
fn a_stored_task_number_must_be_positive() {
    let mut content = empty();
    content.tasks.insert(0, task(0, "invalid"));
    assert_eq!(
        messages(Rules::edit_problems(&content)),
        vec!["T0 is not a task number; numbers start at 1"]
    );
    assert!(
        Ops::apply(
            &content,
            &[PlanOp::PlanPut {
                title: "New title".into(),
                goal: "New goal".into(),
            }]
        )
        .is_err()
    );
}

#[test]
fn two_stored_links_of_one_kind_are_refused() {
    let mut content = empty();
    content.tasks.insert(1, task(1, "a"));
    content.tasks.insert(2, task(2, "b"));
    content.links.push(needs(2, 1));
    content.links.push(needs(2, 1));
    assert_eq!(
        messages(Rules::edit_problems(&content)),
        vec!["the needs link T2 → T1 occurs more than once"]
    );
    assert!(
        Ops::apply(
            &content,
            &[PlanOp::PlanPut {
                title: "New title".into(),
                goal: "New goal".into(),
            }]
        )
        .is_err()
    );
}

#[test]
fn phase_numbers_and_acceptance_are_validated_by_the_task_owner() {
    let mut content = empty();
    let mut t = task(1, "Ship");
    t.phases = serde_json::from_value(serde_json::json!([{
        "id":"phase-one", "number":2, "title":"Build", "goal":"Deliver",
        "acceptance":[99], "waits_for":[]
    }]))
    .unwrap();
    content.tasks.insert(1, t);
    let problems = messages(Rules::edit_problems(&content)).join("; ");
    assert!(problems.contains("phase number"), "{problems}");
    assert!(problems.contains("acceptance item 99"), "{problems}");
}

#[test]
fn direct_task_operations_cannot_forge_phase_identities() {
    let mut t = task(1, "Ship");
    t.phases = serde_json::from_value(serde_json::json!([{
        "id":"forged", "number":1, "title":"Build", "goal":"Deliver",
        "acceptance":[1], "waits_for":[]
    }]))
    .unwrap();
    let error = Ops::apply(&empty(), &[PlanOp::TaskAdd { task: t }]).unwrap_err();
    assert!(messages(error).join("; ").contains("phases_set"));
}

fn phase_input(id: Option<core_plans::PhaseId>, title: &str) -> core_plans::PhaseInput {
    core_plans::PhaseInput {
        id,
        title: title.into(),
        goal: "Deliver".into(),
        acceptance: vec![1],
        waits_for: vec![],
    }
}

#[test]
fn reordering_phases_preserves_ids_and_refuses_forged_or_duplicate_ids() {
    let base = Ops::apply(
        &empty(),
        &[PlanOp::TaskAdd {
            task: task(1, "Build"),
        }],
    )
    .unwrap()
    .content;
    let content = Ops::apply(
        &base,
        &[PlanOp::PhasesSet {
            task: 1,
            phases: vec![phase_input(None, "Prepare"), phase_input(None, "Build")],
        }],
    )
    .unwrap()
    .content;
    let old = &content.tasks[&1].phases;
    let swapped = Ops::apply(
        &content,
        &[PlanOp::PhasesSet {
            task: 1,
            phases: vec![
                phase_input(Some(old[1].id.clone()), "Build"),
                phase_input(Some(old[0].id.clone()), "Prepare"),
            ],
        }],
    )
    .unwrap()
    .content;
    assert_eq!(swapped.tasks[&1].phases[0].id, old[1].id);
    assert_eq!(swapped.tasks[&1].phases[1].number, 2);
    for ids in [
        vec![old[0].id.clone(), old[0].id.clone()],
        vec![core_plans::PhaseId::generate()],
    ] {
        assert!(
            Ops::apply(
                &content,
                &[PlanOp::PhasesSet {
                    task: 1,
                    phases: ids
                        .into_iter()
                        .map(|id| phase_input(Some(id), "Build"))
                        .collect()
                }]
            )
            .is_err()
        );
    }
    assert!(
        Ops::apply(
            &content,
            &[
                PlanOp::PhasesSet {
                    task: 1,
                    phases: vec![]
                },
                PlanOp::TaskUpdate {
                    task: task(1, "Change")
                }
            ]
        )
        .is_err()
    );
}

#[test]
fn implicit_phase_order_and_task_links_share_cycle_validation() {
    let content = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd {
                task: task(1, "Build"),
            },
            PlanOp::TaskAdd {
                task: task(2, "Prepare"),
            },
        ],
    )
    .unwrap()
    .content;
    let content = Ops::apply(
        &content,
        &[
            PlanOp::PhasesSet {
                task: 1,
                phases: vec![phase_input(None, "Build")],
            },
            PlanOp::PhasesSet {
                task: 2,
                phases: vec![phase_input(None, "Prepare")],
            },
        ],
    )
    .unwrap()
    .content;
    let mut phase = phase_input(Some(content.tasks[&1].phases[0].id.clone()), "Build");
    phase.waits_for.push(core_plans::PhaseRef::Local {
        task: 2,
        phase: content.tasks[&2].phases[0].id.clone(),
    });
    let error = Ops::apply(
        &content,
        &[
            PlanOp::PhasesSet {
                task: 1,
                phases: vec![phase],
            },
            PlanOp::LinkPut { link: needs(2, 1) },
        ],
    )
    .unwrap_err();
    let text = messages(error).join("; ");
    assert!(text.contains("cycle"), "{text}");
    assert!(text.contains("P1"), "{text}");
}

#[test]
fn removing_a_phase_still_referenced_by_another_task_is_a_named_refusal() {
    let content = Ops::apply(
        &empty(),
        &[
            PlanOp::TaskAdd {
                task: task(1, "Build"),
            },
            PlanOp::TaskAdd {
                task: task(2, "Prepare"),
            },
        ],
    )
    .unwrap()
    .content;
    let content = Ops::apply(
        &content,
        &[
            PlanOp::PhasesSet {
                task: 1,
                phases: vec![phase_input(None, "Build")],
            },
            PlanOp::PhasesSet {
                task: 2,
                phases: vec![phase_input(None, "Prepare")],
            },
        ],
    )
    .unwrap()
    .content;
    let mut input = phase_input(Some(content.tasks[&1].phases[0].id.clone()), "Build");
    input.waits_for.push(core_plans::PhaseRef::Local {
        task: 2,
        phase: content.tasks[&2].phases[0].id.clone(),
    });
    let content = Ops::apply(
        &content,
        &[PlanOp::PhasesSet {
            task: 1,
            phases: vec![input],
        }],
    )
    .unwrap()
    .content;
    let error = Ops::apply(
        &content,
        &[PlanOp::PhasesSet {
            task: 2,
            phases: vec![],
        }],
    )
    .unwrap_err();
    assert!(messages(error).join("; ").contains("missing T2 phase"));
}

/// A plan holding T4 with reads, a contract and two acceptance items.
fn patchable() -> PlanContent {
    let mut t4 = task(4, "screen");
    t4.reads = vec!["docs/a.md".into()];
    t4.contract = Some(
        serde_json::from_value(serde_json::json!({
            "files": [{"path": "src/t4/a.rs", "action": "create", "purpose": "The screen"}],
        }))
        .unwrap(),
    );
    Ops::apply(&empty(), &[PlanOp::TaskAdd { task: t4 }])
        .unwrap()
        .content
}

fn patch(set: serde_json::Value) -> PlanOp {
    serde_json::from_value(serde_json::json!({"op": "task_patch", "number": 4, "set": set}))
        .unwrap()
}

#[test]
fn task_patch_replaces_only_the_fields_it_sets() {
    let base = patchable();
    let applied = Ops::apply(&base, &[patch(serde_json::json!({"reads": ["docs/b.md"]}))]).unwrap();
    let (before, after) = (&base.tasks[&4], &applied.content.tasks[&4]);
    assert_eq!(after.reads, vec!["docs/b.md".to_string()]);
    assert_eq!(after.writes, before.writes);
    assert_eq!(after.goal, before.goal);
    assert_eq!(after.contract, before.contract);
    assert_eq!(applied.changed_tasks, vec![4]);
    assert_eq!(applied.summary, "1 change: updated T4");
}

#[test]
fn task_patch_to_an_empty_list_empties_it() {
    let applied = Ops::apply(&patchable(), &[patch(serde_json::json!({"reads": []}))]).unwrap();
    assert!(applied.content.tasks[&4].reads.is_empty());
}

#[test]
fn task_patch_of_nothing_is_a_problem() {
    let err = Ops::apply(&patchable(), &[patch(serde_json::json!({}))]).unwrap_err();
    assert_eq!(messages(err), vec!["T4: task_patch sets nothing"]);
}

#[test]
fn task_patch_of_a_missing_task_is_a_problem() {
    let err = Ops::apply(&empty(), &[patch(serde_json::json!({"goal": "x"}))]).unwrap_err();
    assert_eq!(messages(err), vec!["T4 does not exist in this plan"]);
}

#[test]
fn task_patch_without_contract_keeps_it_and_null_removes_it() {
    let base = patchable();
    let kept = Ops::apply(&base, &[patch(serde_json::json!({"goal": "new"}))]).unwrap();
    assert!(kept.content.tasks[&4].contract.is_some());
    let removed = Ops::apply(&base, &[patch(serde_json::json!({"contract": null}))]).unwrap();
    assert!(removed.content.tasks[&4].contract.is_none());
    let refused: Result<PlanOp, _> = serde_json::from_value(serde_json::json!({
        "op": "task_patch", "number": 4, "set": {"reads": null},
    }));
    assert!(refused.is_err(), "null is refused for a list");
}

#[test]
fn task_patch_round_trips_absent_and_null_contract() {
    for set in [
        serde_json::json!({"goal": "new"}),
        serde_json::json!({"goal": "new", "contract": null}),
    ] {
        let op = patch(set.clone());
        let json = serde_json::to_value(&op).unwrap();
        assert_eq!(json["set"], set, "the JSON keeps absent and null apart");
        let again: PlanOp = serde_json::from_value(json).unwrap();
        assert_eq!(again, op);
    }
}

#[test]
fn task_patch_and_task_update_of_one_task_in_one_batch_are_refused() {
    let err = Ops::apply(
        &patchable(),
        &[
            patch(serde_json::json!({"goal": "new"})),
            PlanOp::TaskUpdate {
                task: task(4, "screen"),
            },
        ],
    )
    .unwrap_err();
    assert_eq!(messages(err), vec!["two operations on T4 in one edit"]);
}

#[test]
fn a_path_that_leaves_the_project_is_a_problem() {
    for (reads, writes) in [
        ("/etc/x", "src/a"),
        ("src/a", "C:/x"),
        ("a\\b", "src/a"),
        ("src/a", "../x"),
    ] {
        let mut t1 = task(1, "edge");
        t1.reads = vec![reads.into()];
        t1.writes = vec![writes.into()];
        let err = Ops::apply(&empty(), &[PlanOp::TaskAdd { task: t1 }]).unwrap_err();
        let bad = if reads == "src/a" {
            format!("T1 writes `{writes}` leaves the project")
        } else {
            format!("T1 reads `{reads}` leaves the project")
        };
        assert_eq!(messages(err), vec![bad]);
    }
}
