//! A new version of a plan keeps the done marks of the tasks it did not change.
use super::*;

/// Version 1 with T3 (an attempt's commit) and T1 done; version 2 changes T1's goal
/// and is approved. Answers version 2's workflow.
pub(super) async fn second_version(f: &Fixture) -> WorkflowId {
    f.core
        .runs()
        .mark_done("done-one".into(), &f.workflow, 1, 1, true, None)
        .await
        .unwrap();
    let grant = planner_grant(f).await;
    let plans = f.core.plans();
    let plan = plans.get(&f.workflow).await.unwrap();
    let writer = Writer::Planner {
        thread: grant.thread_id.unwrap(),
        grant: grant.id,
    };
    let next = plans
        .start_draft_for_test(
            &command("next"),
            &writer,
            &f.project,
            Some(&plan.plan_id),
            Some(&f.workflow),
            None,
            Some("Correction"),
            None,
            &[],
        )
        .await
        .unwrap();
    let draft = plans.get(&next.workflow_id).await.unwrap();
    let mut one = draft
        .tasks
        .iter()
        .find(|t| t.content.number == 1)
        .unwrap()
        .content
        .clone();
    one.goal = format!("{} (changed in version 2)", one.goal);
    let edited = plans
        .edit_plan_for_test(
            &command("edit-next"),
            &writer,
            None,
            &next.workflow_id,
            draft.revision,
            &[PlanOp::TaskUpdate { task: one }],
        )
        .await
        .unwrap();
    plans
        .approve_plan_for_test(&command("approve-next"), &next.workflow_id, edited.revision)
        .await
        .unwrap();
    next.workflow_id
}

#[tokio::test]
async fn an_unchanged_task_keeps_its_done_mark_in_the_next_version() {
    let f = super::rechecks::done_task(false).await;
    let next = second_version(&f).await;
    let runs = f.core.runs();
    let three = runs.task(&next, 2, 3).await.unwrap();
    assert!(three.done, "T3 did not change: its mark carries");
    assert_eq!(three.done_reason.as_deref(), Some("carried from v1"));
    let one = runs.task(&next, 2, 1).await.unwrap();
    assert!(!one.done, "T1 changed in version 2: it is not done there");
    let progress = runs.progress(&next, 2).await.unwrap();
    let done: Vec<u32> = progress.iter().filter(|t| t.done).map(|t| t.task).collect();
    assert_eq!(done, vec![3]);
    f.finish().await;
}

#[tokio::test]
async fn a_mark_of_its_own_overrides_a_carried_one() {
    let f = super::rechecks::done_task(false).await;
    let next = second_version(&f).await;
    let runs = f.core.runs();
    runs.mark_done(
        "undone-three".into(),
        &next,
        2,
        3,
        false,
        Some("Wrong after all".into()),
    )
    .await
    .unwrap();
    assert!(!runs.task(&next, 2, 3).await.unwrap().done);
    f.finish().await;
}
