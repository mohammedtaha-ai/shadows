//! A result whose checks did not pass, or were cut short.
use std::slice::from_ref;

use core_workspaces::{
    AcceptedOver, ApplyOutcome, Despite, Held, Prepared, UndoOutcome, WorkspaceId, WorkspaceState,
    WorkspacesError,
};

use crate::support::{World, command, git, theirs};

impl World {
    async fn over(
        &self,
        prepared: &Prepared,
        work: &WorkspaceId,
        checks: &[&str],
        reason: &str,
    ) -> Result<ApplyOutcome, WorkspacesError> {
        let checks = checks.iter().map(|check| check.to_string()).collect();
        let despite = Despite {
            reason: reason.into(),
            checks: vec![(work.clone(), checks)],
        };
        let service = &self.workspaces;
        service
            .apply_despite(command(), &prepared.id, despite)
            .await
    }
}

#[tokio::test]
async fn a_result_taken_over_its_checks_says_so_in_the_commit_and_for_good() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "one\n")]).await;
    let on = from_ref(&one.id);
    let two = world.done("two", on, &[("m.txt", "two\n")]).await;
    let prepared = world.prepared(&[&two]).await;

    let before = theirs(&world.top);
    for (checks, reason) in [
        (&["tests"][..], " "),
        (&["tests"], "two\nlines"),
        (&[], "nothing stands against it"),
    ] {
        let refused = world.over(&prepared, &two.id, checks, reason).await;
        assert!(
            matches!(refused, Err(WorkspacesError::Invalid(_))),
            "{refused:?}"
        );
    }
    assert_eq!(theirs(&world.top), before);

    let reason = "the test server is down";
    let checks = ["tests", "lint"];
    let applied = world.over(&prepared, &two.id, &checks, reason).await;
    let ApplyOutcome::Applied { commit, .. } = applied.unwrap() else {
        panic!("held");
    };
    let tree = git(&world.top, &["rev-parse", &format!("{commit}^{{tree}}")]);
    assert_eq!(tree, prepared.tree);
    let parents = ["rev-list", "--count", "--first-parent"];
    let range = format!("{}..HEAD", prepared.head);
    assert_eq!(git(&world.top, &[&parents[..], &[&range]].concat()), "2");
    let message = git(&world.top, &["log", "-1", "--format=%b"]);
    let wanted = "Accepted over checks that did not pass: lint, tests\nReason: ";
    assert_eq!(message, format!("{wanted}{reason}"));

    assert_eq!(world.now(&one).await.accepted_over, None);
    let over = world.now(&two).await.accepted_over.unwrap();
    let AcceptedOver {
        checks: kept,
        reason: why,
        ..
    } = &over;
    assert_eq!(
        (kept.as_slice(), why.as_str()),
        (&["tests".into(), "lint".into()][..], reason)
    );
    let undone = world.workspaces.undo(command(), &two.id).await.unwrap();
    assert!(matches!(undone, UndoOutcome::Undone { .. }), "{undone:?}");
    let now = world.now(&two).await;
    assert_eq!(
        (now.state, now.accepted_over),
        (WorkspaceState::Undone, Some(over))
    );
}

#[tokio::test]
async fn a_work_waits_for_its_checks_and_then_for_the_person_when_a_stop_cut_them_short() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "one\n")]).await;
    let service = &world.workspaces;
    service.hold(&work.id, Held::Checking).await.unwrap();
    assert!(service.waiting().await.unwrap().is_empty());

    let service = world.restarted();
    service.recover().await.unwrap();
    let waiting = service.waiting().await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert!(
        matches!(waiting[0].reason, Some(Held::Failed { .. })),
        "{waiting:?}"
    );
}
