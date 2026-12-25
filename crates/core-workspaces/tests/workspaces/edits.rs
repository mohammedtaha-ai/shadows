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

/// An editor wrote the same lines with other line ends. Git refuses to write over that file, so
/// it is named like any other edit.
#[tokio::test]
async fn a_file_with_only_its_line_ends_changed_is_named_and_stays() {
    let world = World::new().await;
    git(&world.top, &["config", "core.autocrlf", "true"]);
    std::fs::remove_file(world.top.join("a.txt")).unwrap();
    git(&world.top, &["checkout", "-q", "--", "a.txt"]);
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let theirs = read(&world.top, "a.txt").replace("\r\n", "\n");
    write(&world.top, "a.txt", &theirs);
    let (prepared, head) = (world.prepared(&[&work]).await, world.head());

    let held = world.apply(&prepared).await;
    assert_eq!(in_the_way(&held), ["a.txt"]);
    assert_eq!((read(&world.top, "a.txt"), world.head()), (theirs, head));
    git(&world.top, &["add", "a.txt"]);
    world.applied(&work).await;
}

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
    // In a folder the work writes in as well.
    write(&world.top, "src/lib.rs", "my code\n");
    write(&world.top, "src/idea.rs", "mine\n");
    let before = theirs(&world.top);
    let texts = [
        ("a.txt", "the agent's\n"),
        ("made/new.txt", "new\n"),
        ("src/new.rs", "new\n"),
    ];
    let work = world.done("one", &[], &texts).await;
    let commit = world.applied(&work).await;

    assert_eq!(world.head(), commit);
    assert_eq!(read(&world.top, "a.txt"), "the agent's\n");
    let staged = git(&world.top, &["show", ":z.txt"]);
    let check = |what: &str| {
        assert_eq!(read(&world.top, "z.txt"), "my edit\nand more\n", "{what}");
        assert_eq!(read(&world.top, "notes.txt"), "mine\n", "{what}");
        assert_eq!(read(&world.top, "own.log"), "mine\n", "{what}");
        assert_eq!(read(&world.top, "src/lib.rs"), "my code\n", "{what}");
        assert_eq!(read(&world.top, "src/idea.rs"), "mine\n", "{what}");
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
    assert!(!exists(&world.top, "made") && !exists(&world.top, "src/new.rs"));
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

/// In the very files the works change, typed after the works were opened and sent.
#[tokio::test]
async fn what_the_person_types_after_a_work_opened_outlives_every_end_of_it() {
    let world = World::new().await;
    let service = &world.workspaces;
    let texts = [("a.txt", "the agent's\n"), ("made.txt", "new\n")];
    let taken = world.done("taken", &[], &texts).await;
    let refused = world.done("refused", &[], &texts).await;
    let prepared = world.prepared(&[&taken]).await;
    write(&world.top, "a.txt", "typed by me\n");
    write(&world.top, "made.txt", "mine as well\n");
    write(&world.top, "z.txt", "and here\n");
    let mine = theirs(&world.top);

    let outcome = world.apply(&prepared).await;
    assert_eq!(in_the_way(&outcome), ["a.txt", "made.txt"]);
    assert_eq!(theirs(&world.top), mine);
    let works = service.reject(command(), &refused.id, false).await;
    assert_eq!(works.unwrap(), from_ref(&refused.id));
    assert_eq!(theirs(&world.top), mine);
    let deleted = service.delete(command(), &refused.id, false).await;
    assert!(deleted.unwrap().kept_ref.is_some());
    assert_eq!(theirs(&world.top), mine);

    // Out of the way, with the third file still open.
    git(&world.top, &["checkout", "-q", "--", "a.txt"]);
    std::fs::remove_file(world.top.join("made.txt")).unwrap();
    let outcome = world.apply(&prepared).await;
    assert!(
        matches!(outcome, ApplyOutcome::Applied { .. }),
        "{outcome:?}"
    );
    assert_eq!(read(&world.top, "z.txt"), "and here\n");
    write(&world.top, "a.txt", "the agent's\nand mine\n");
    let mine = theirs(&world.top);

    let files = vec!["a.txt".to_string()];
    let reason = Held::YourEdits { files };
    let held = UndoOutcome::Held { reason };
    let undone = service.undo(command(), &taken.id).await.unwrap();
    assert_eq!(undone, held);
    assert_eq!(theirs(&world.top), mine);
    service.delete(command(), &taken.id, false).await.unwrap();
    assert_eq!(theirs(&world.top), mine);
    let undone = service.undo(command(), &taken.id).await.unwrap();
    assert_eq!(undone, held);
    assert_eq!(theirs(&world.top), mine);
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
