//! What the person did not commit survives everything the service does.
use std::path::Path;
use std::slice::from_ref;

use core_workspaces::{ApplyOutcome, Held, UndoOutcome, WorkspaceState};

use crate::support::{World, command, commit_all, exists, git, read, theirs, write};

fn in_the_way(outcome: &ApplyOutcome) -> &[String] {
    match outcome {
        ApplyOutcome::Held {
            reason: Held::YourEdits { files },
        } => files,
        other => panic!("{other:?}"),
    }
}

/// Each thing a person can have in the way, how to put it there, and what is named.
type Obstacle = (&'static str, fn(&Path), &'static str);

const OBSTACLES: &[Obstacle] = &[
    ("an edit", |top| write(top, "a.txt", "mine\n"), "a.txt"),
    (
        "a staged edit, put back in the folder",
        |top| {
            let was = read(top, "a.txt");
            write(top, "a.txt", "mine\n");
            git(top, &["add", "a.txt"]);
            write(top, "a.txt", &was);
        },
        "a.txt",
    ),
    (
        "a removal",
        |top| std::fs::remove_file(top.join("a.txt")).unwrap(),
        "a.txt",
    ),
    (
        "an edit Git was told not to look at",
        |top| {
            git(top, &["update-index", "--assume-unchanged", "a.txt"]);
            write(top, "a.txt", "mine\n");
        },
        "a.txt",
    ),
    (
        "an edit to a file the work removes",
        |top| write(top, "old/gone.txt", "mine\n"),
        "old/gone.txt",
    ),
    (
        "a file Git does not know",
        |top| write(top, "new.txt", "mine\n"),
        "new.txt",
    ),
    (
        "a file Git ignores",
        |top| write(top, "made.log", "mine\n"),
        "made.log",
    ),
    (
        "an ignored file in a folder where a file goes",
        |top| write(top, "new.txt/deep/x.log", "mine\n"),
        "new.txt/deep/x.log",
    ),
    (
        "an ignored file where a folder goes",
        |top| {
            write(top, ".git/info/exclude", "/pkg\n");
            write(top, "pkg", "mine\n");
        },
        "pkg",
    ),
];

#[tokio::test]
async fn nothing_moves_while_the_persons_work_is_in_the_way() {
    for (what, place, named) in OBSTACLES {
        let world = World::new().await;
        let work = world.work("one", &[]).await;
        let folder = Path::new(&work.folder);
        write(folder, "a.txt", "the agent's\n");
        write(folder, "new.txt", "the agent's\n");
        write(folder, "made.log", "the agent's\n");
        write(folder, "pkg/mod.txt", "the agent's\n");
        std::fs::remove_file(folder.join("old/gone.txt")).unwrap();
        git(folder, &["add", "-f", "made.log"]);
        let work = world.finished(&work).await;
        let prepared = world.prepared(&[&work]).await;

        place(&world.top);
        let before = theirs(&world.top);
        let outcome = world.apply(&prepared).await;
        assert_eq!(in_the_way(&outcome), [*named], "{what}");
        assert_eq!(theirs(&world.top), before, "{what}");
        let now = world.now(&work).await;
        assert_eq!(now.state, WorkspaceState::Ready, "{what}");
        assert!(matches!(now.reason, Some(Held::YourEdits { .. })), "{what}");
    }
}

#[tokio::test]
async fn an_apply_and_its_undo_leave_edits_to_other_files_as_they_are() {
    let world = World::new().await;
    write(&world.top, "z.txt", "my edit\n");
    write(&world.top, "notes.txt", "mine\n");
    write(&world.top, "own.log", "mine\n");
    git(&world.top, &["add", "z.txt"]);
    write(&world.top, "z.txt", "my edit\nand more\n");
    let before = theirs(&world.top);
    let texts = [("a.txt", "the agent's\n"), ("made/new.txt", "new\n")];
    let work = world.done("one", &[], &texts).await;
    let commit = world.applied(&work).await;

    assert_eq!(world.head(), commit);
    assert_eq!(read(&world.top, "a.txt"), "the agent's\n");
    let staged = git(&world.top, &["show", ":z.txt"]);
    let check = |what: &str| {
        assert_eq!(read(&world.top, "z.txt"), "my edit\nand more\n", "{what}");
        assert_eq!(read(&world.top, "notes.txt"), "mine\n", "{what}");
        assert_eq!(read(&world.top, "own.log"), "mine\n", "{what}");
        assert_eq!(git(&world.top, &["show", ":z.txt"]), staged, "{what}");
    };
    check("applied");
    assert_eq!(world.now(&work).await.applied_commit, Some(commit.clone()));

    let undone = world.workspaces.undo(command(), &work.id).await.unwrap();
    let UndoOutcome::Undone { commit: Some(back) } = undone else {
        panic!("{undone:?}");
    };
    check("undone");
    assert_eq!(read(&world.top, "a.txt"), "a.txt one\na.txt two\n");
    assert!(!exists(&world.top, "made"));
    assert_eq!(world.now(&work).await.state, WorkspaceState::Undone);
    // One new commit on top: what was there is still in the history.
    assert_eq!(git(&world.top, &["rev-parse", &format!("{back}^")]), commit);
    let status = git(&world.top, &["status", "--porcelain", "--ignored", "-uall"]);
    assert!(
        format!("{before:?}").contains(&format!("{status:?}")),
        "{status}"
    );
}

#[tokio::test]
async fn an_undo_waits_for_an_edit_in_its_way() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    world.applied(&work).await;
    write(&world.top, "a.txt", "the agent's\nand mine\n");
    let before = theirs(&world.top);
    let held = world.workspaces.undo(command(), &work.id).await.unwrap();
    let files = vec!["a.txt".to_string()];
    let reason = Held::YourEdits { files };
    assert_eq!(held, UndoOutcome::Held { reason });
    assert_eq!(theirs(&world.top), before);
    let now = world.now(&work).await;
    assert_eq!((now.state, now.reason), (WorkspaceState::Applied, None));

    // Committed, the edit is part of the branch, and the undo conflicts with it.
    commit_all(&world.top, "mine");
    let before = theirs(&world.top);
    let held = world.workspaces.undo(command(), &work.id).await.unwrap();
    let files = vec!["a.txt".to_string()];
    let reason = Held::Conflict { files };
    assert_eq!(held, UndoOutcome::Held { reason });
    assert_eq!(theirs(&world.top), before);
}

#[tokio::test]
async fn rejecting_changes_no_file_anywhere() {
    let world = World::new().await;
    write(&world.top, "z.txt", "my edit\n");
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    write(Path::new(&work.folder), "half.txt", "typed there\n");
    let before = (theirs(&world.top), theirs(Path::new(&work.folder)));
    let works = world.workspaces.reject(command(), &work.id, false).await;
    assert_eq!(works.unwrap(), from_ref(&work.id));
    let after = (theirs(&world.top), theirs(Path::new(&work.folder)));
    assert_eq!(after, before);
    assert_eq!(world.now(&work).await.state, WorkspaceState::Rejected);
}
