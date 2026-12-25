//! The person's branch: what moves it, and what does not.
use std::path::Path;

use core_workspaces::{ApplyOutcome, FileChange, WorkspacesError};

use crate::support::{World, command, commit_all, exists, git, read, theirs, try_git, write};

#[tokio::test]
async fn a_branch_that_moved_since_needs_a_new_prepare() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;
    write(&world.top, "m.txt", "mine\n");
    commit_all(&world.top, "mine");
    let before = theirs(&world.top);
    let refused = world.workspaces.apply(command(), &prepared.id).await;
    assert!(matches!(refused, Err(WorkspacesError::PrepareAgain(_))));
    assert_eq!(theirs(&world.top), before);

    let prepared = world.prepared(&[&work]).await;
    git(&world.top, &["checkout", "-q", "-b", "other"]);
    let before = theirs(&world.top);
    let refused = world.workspaces.apply(command(), &prepared.id).await;
    assert!(matches!(refused, Err(WorkspacesError::PrepareAgain(_))));
    assert_eq!(theirs(&world.top), before);
}

/// A file becomes a folder, a folder becomes a file, and a name changes only in its case.
#[tokio::test]
async fn names_that_change_their_kind_or_case_arrive_whole_and_go_back_whole() {
    let world = World::new().await;
    write(&world.top, "dir/one.txt", "one\n");
    write(&world.top, "Name.txt", "name\n");
    write(&world.top, "run.sh", "echo\n");
    commit_all(&world.top, "more");
    let before = theirs(&world.top);
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    std::fs::remove_file(folder.join("a.txt")).unwrap();
    write(folder, "a.txt/inside.txt", "inside\n");
    std::fs::remove_dir_all(folder.join("dir")).unwrap();
    write(folder, "dir", "a file now\n");
    git(folder, &["mv", "Name.txt", "name.txt"]);
    write(folder, "name.txt", "name changed\n");
    let work = world.finished(&work).await;
    let commit = world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt/inside.txt"), "inside\n");
    assert_eq!(read(&world.top, "dir"), "a file now\n");
    assert_eq!(read(&world.top, "name.txt"), "name changed\n");
    assert_eq!(git(&world.top, &["status", "--porcelain"]), "");
    assert_eq!(world.head(), commit);

    world.workspaces.undo(command(), &work.id).await.unwrap();
    let after = theirs(&world.top);
    let status = git(&world.top, &["status", "--porcelain"]);
    assert_eq!(status, "");
    assert_eq!(read(&world.top, "Name.txt"), "name\n");
    assert_eq!(read(&world.top, "a.txt"), "a.txt one\na.txt two\n");
    assert_eq!(read(&world.top, "dir/one.txt"), "one\n");
    assert_ne!(after, before, "the undo is a commit of its own");
}

#[tokio::test]
async fn a_rename_is_shown_as_both_of_its_names() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    git(Path::new(&work.folder), &["mv", "a.txt", "secret.pem"]);
    let work = world.finished(&work).await;
    let files = world.prepared(&[&work]).await.files;
    let named: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.change)).collect();
    let wanted = [
        ("a.txt", FileChange::Deleted),
        ("secret.pem", FileChange::Added),
    ];
    assert_eq!(named, wanted);
}

/// The branch had it already: there is nothing to move, and the work is applied.
#[tokio::test]
async fn a_result_the_person_merged_themselves_is_applied_without_a_commit() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    git(&world.top, &["merge", "-q", "--ff-only", &work.branch]);
    let before = theirs(&world.top);
    let prepared = world.prepared(&[&work]).await;
    assert!(prepared.files.is_empty());
    let applied = world.apply(&prepared).await;
    assert!(
        matches!(applied, ApplyOutcome::Applied { .. }),
        "{applied:?}"
    );
    assert_eq!(theirs(&world.top), before);
    // It is not Shadows' commit, so Shadows does not guess what to take back.
    let refused = world.workspaces.undo(command(), &work.id).await;
    assert!(matches!(refused, Err(WorkspacesError::NotOurMerge)));
    assert!(exists(&world.top, "a.txt"));
}

/// Its files are in the branch, so its folder can go and a work can still stand on it.
#[tokio::test]
async fn a_result_the_person_merged_themselves_stays_taken_once_its_folder_is_deleted() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    git(&world.top, &["merge", "-q", "--ff-only", &work.branch]);
    let prepared = world.prepared(&[&work]).await;
    world.apply(&prepared).await;
    let deleted = world.workspaces.delete(command(), &work.id, true).await;
    deleted.unwrap();
    let next = world.open_work("two", std::slice::from_ref(&work.id)).await;
    let next = next.unwrap().workspace;
    assert_eq!(read(Path::new(&next.folder), "a.txt"), "the agent's\n");
}

/// Git finishes no other merge than the one the person began.
#[tokio::test]
async fn a_merge_the_person_has_under_way_stops_the_move_and_stays_as_it_is() {
    let world = World::new().await;
    git(&world.top, &["checkout", "-q", "-b", "side"]);
    write(&world.top, "m.txt", "of the side\n");
    commit_all(&world.top, "side");
    git(&world.top, &["checkout", "-q", "main"]);
    write(&world.top, "m.txt", "of main\n");
    commit_all(&world.top, "main");
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let prepared = world.prepared(&[&work]).await;

    try_git(&world.top, &["merge", "side"]).unwrap_err();
    let before = theirs(&world.top);
    let held = world.apply(&prepared).await;
    assert!(matches!(held, ApplyOutcome::Held { .. }), "{held:?}");
    assert_eq!(theirs(&world.top), before);
}
