//! What a prepared result leaves in the person's repository, where every Git program shows it.
use core_workspaces::{ApplyOutcome, WorkspaceState, WorkspacesError};

use crate::support::{World, command, git, read, theirs, write};

/// Every commit any Git program of the person's lists.
fn seen(world: &World) -> String {
    git(&world.top, &["log", "--all", "--format=%s"])
}

#[tokio::test]
async fn a_prepared_result_is_in_no_list_of_the_persons_git() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let two = world.done("two", &[], &[("m.txt", "the agent's\n")]).await;
    let shown = seen(&world);
    let refs = || git(&world.top, &["for-each-ref", "refs/shadows"]);

    // Waiting, held by an edit of the person's, and made again.
    let prepared = world.prepared(&[&one]).await;
    write(&world.top, "a.txt", "mine\n");
    assert!(matches!(
        world.apply(&prepared).await,
        ApplyOutcome::Held { .. }
    ));
    world.prepared(&[&one, &two]).await;
    assert_eq!((refs(), seen(&world)), (String::new(), shown));

    let works = &world.workspaces;
    works.reject(command(), &one.id, false).await.unwrap();
    world.applied(&two).await;
    assert_eq!(refs(), "");
    works.undo(command(), &two.id).await.unwrap();
    assert_eq!(refs(), "");
}

#[tokio::test]
async fn a_prepared_result_git_cleaned_away_is_asked_for_again() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    git(&world.top, &["prune", "--expire=now"]);
    let before = theirs(&world.top);

    let works = &world.workspaces;
    let again = |answer| matches!(answer, Err(WorkspacesError::PrepareAgain(_)));
    assert!(again(works.prepared(&prepared.id).await.map(|_| ())));
    assert!(again(works.prepared_folder(&prepared.id).await.map(|_| ())));
    assert!(again(
        works.apply(command(), &prepared.id).await.map(|_| ())
    ));
    assert_eq!(theirs(&world.top), before);
    assert_eq!(world.now(&work).await.state, WorkspaceState::Ready);

    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), "the agent's\n");
}

/// A build from before kept every prepared result under a name of its own.
#[tokio::test]
async fn a_start_removes_the_names_an_older_build_left() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    let name = format!("refs/shadows/prepared/{}", prepared.id);
    git(&world.top, &["update-ref", &name, &prepared.commit]);

    world.restarted().recover().await.unwrap();
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");
    assert_eq!(world.now(&work).await.state, WorkspaceState::Ready);
}
