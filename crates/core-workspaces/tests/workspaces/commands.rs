//! The same command twice, another request under its id, and two at once.
use core_db::StorageError;
use core_workspaces::{ApplyOutcome, UndoOutcome, WorkspaceState, WorkspacesError};

use crate::support::{World, command, git, read};

fn conflict<T: std::fmt::Debug>(outcome: Result<T, WorkspacesError>) {
    assert!(
        matches!(
            outcome,
            Err(WorkspacesError::Storage(StorageError::CommandConflict))
        ),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn a_command_sent_twice_is_done_once() {
    let world = World::new().await;
    let service = &world.workspaces;
    let one = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let two = world.done("two", &[], &[("m.txt", "from two\n")]).await;
    let first = world.prepared(&[&one]).await;

    let apply = command();
    let done = service.apply(apply.clone(), &first.id).await.unwrap();
    let head = world.head();
    let second = world.prepared(&[&two]).await;
    conflict(service.apply(apply.clone(), &second.id).await);
    assert_eq!(service.apply(apply, &first.id).await.unwrap(), done);
    assert_eq!(world.head(), head);

    let undo = command();
    let undone = service.undo(undo.clone(), &one.id).await.unwrap();
    let head = world.head();
    assert_eq!(service.undo(undo.clone(), &one.id).await.unwrap(), undone);
    conflict(service.undo(undo, &two.id).await);
    assert_eq!(world.head(), head);
    let again = service.undo(command(), &one.id).await;
    assert!(matches!(again, Err(WorkspacesError::WrongState { .. })));

    let back = command();
    let open = service.send_back(back.clone(), &two.id).await.unwrap();
    assert_eq!((open.state, open.result), (WorkspaceState::Open, None));
    let two = world.finished(&two).await;
    // The same request again takes nothing back that came after it.
    let again = service.send_back(back.clone(), &two.id).await.unwrap();
    assert_eq!(again.state, WorkspaceState::Ready);
    conflict(service.send_back(back, &one.id).await);

    let reject = command();
    let rejected = service.reject(reject.clone(), &two.id, false).await;
    let rejected = rejected.unwrap();
    let again = service.reject(reject.clone(), &two.id, false).await;
    assert_eq!(again.unwrap(), rejected);
    conflict(service.reject(reject, &two.id, true).await);

    let delete = command();
    let deleted = service.delete(delete.clone(), &two.id, false).await;
    let deleted = deleted.unwrap();
    let again = service.delete(delete.clone(), &two.id, false).await;
    assert_eq!(again.unwrap(), deleted);
    conflict(service.delete(delete, &one.id, false).await);
}

#[tokio::test]
async fn two_applies_at_once_go_one_after_the_other_and_the_second_sees_the_first() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let two = world.done("two", &[], &[("m.txt", "from two\n")]).await;
    let (first, second) = (world.prepared(&[&one]).await, world.prepared(&[&two]).await);
    let service = &world.workspaces;
    let (a, b) = tokio::join!(
        service.apply(command(), &first.id),
        service.apply(command(), &second.id)
    );
    let refused = |outcome: &Result<ApplyOutcome, _>| {
        matches!(outcome, Err(WorkspacesError::PrepareAgain(_)))
    };
    let applied =
        |outcome: &Result<ApplyOutcome, _>| matches!(outcome, Ok(ApplyOutcome::Applied { .. }));
    assert!(
        (applied(&a) && refused(&b)) || (refused(&a) && applied(&b)),
        "{a:?} {b:?}"
    );
    // All of the one is there and nothing of the other, in the files and in the row.
    let (won, last, untouched) = match applied(&a) {
        true => (&first, &two, "m.txt"),
        false => (&second, &one, "a.txt"),
    };
    assert_eq!(world.head(), won.commit);
    assert_eq!(git(&world.top, &["status", "--porcelain"]), "");
    let as_it_was = format!("{untouched} one\n{untouched} two\n");
    assert_eq!(read(&world.top, untouched), as_it_was);
    assert_eq!(world.now(last).await.state, WorkspaceState::Ready);
    // The one that waited is prepared again, on top of the other.
    world.applied(last).await;
    assert_eq!(read(&world.top, "a.txt"), "from one\n");
    assert_eq!(read(&world.top, "m.txt"), "from two\n");
    let merges = git(&world.top, &["rev-list", "--count", "--merges", "HEAD"]);
    assert_eq!(merges, "2");
}

/// Accepted from two windows: two commands, one result.
#[tokio::test]
async fn one_result_accepted_twice_at_once_is_applied_once() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let (a, b) = tokio::join!(world.apply(&prepared), world.apply(&prepared));
    let commit = prepared.commit.clone();
    let works = vec![work.id.clone()];
    assert_eq!(a, ApplyOutcome::Applied { commit, works });
    assert_eq!(b, a);
    let merges = git(&world.top, &["rev-list", "--count", "--merges", "HEAD"]);
    assert_eq!(merges, "1");
}

#[tokio::test]
async fn an_operation_goes_on_when_whoever_asked_is_gone() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let pause = world
        .workspaces
        .hold_at(core_workspaces::Step::MoveRecorded);
    let (service, id) = (world.workspaces.clone(), prepared.id.clone());
    let asking = tokio::spawn(async move { service.apply(command(), &id).await });
    pause.arrived().await;
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    pause.go();
    // The next step in this repository waits for it.
    let undone = world.workspaces.undo(command(), &work.id).await.unwrap();
    assert!(matches!(undone, UndoOutcome::Undone { commit: Some(_) }));
}
