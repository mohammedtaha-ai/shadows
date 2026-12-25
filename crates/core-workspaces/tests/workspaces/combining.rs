//! Several works together, and with what the person did meanwhile.
use std::path::Path;

use core_workspaces::{
    ApplyOutcome, Held, Preparing, UndoOutcome, WorkspaceState, WorkspacesError,
};

use crate::support::{World, command, commit_all, git, read, theirs, thread, write};

fn both(text: &str) -> String {
    format!("{text} one\n{text} two\n")
}

#[tokio::test]
async fn a_conflict_names_the_files_and_changes_no_folder() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let texts = [("a.txt", "from two\n"), ("m.txt", "from two\n")];
    let two = world.done("two", &[], &texts).await;
    let folders = [&world.top, Path::new(&one.folder), Path::new(&two.folder)];
    let before = folders.map(theirs);

    let Preparing::Conflict { work, files } = world.preparing(&[&one, &two]).await else {
        panic!("they combine");
    };
    assert_eq!(
        (work, &files[..]),
        (two.id.clone(), &["a.txt".to_string()][..])
    );
    assert_eq!(folders.map(theirs), before);
    for work in [&one, &two] {
        let now = world.now(work).await;
        assert_eq!(now.state, WorkspaceState::Ready);
        let files = files.clone();
        assert_eq!(now.reason, Some(Held::Conflict { files }));
    }
    // Each alone is fine, and a success clears the old reason.
    world.prepared(&[&two]).await;
    assert_eq!(world.now(&two).await.reason, None);
    world.applied(&two).await;

    // With the first one in the branch, the other conflicts with the branch itself.
    let Preparing::Conflict { work, .. } = world.preparing(&[&one]).await else {
        panic!("it combines");
    };
    assert_eq!(work, one.id);
}

#[tokio::test]
async fn works_that_touch_different_files_combine_into_a_tree_of_their_own() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let two = world.done("two", &[], &[("m.txt", "from two\n")]).await;

    // Alone on an unmoved branch, the combined files are the very ones that were checked.
    let alone = world.prepared(&[&one]).await;
    assert_eq!(Some(&alone.tree), one.result_tree.as_ref());
    let together = world.prepared(&[&two, &one]).await;
    assert_ne!(Some(&together.tree), one.result_tree.as_ref());
    assert_ne!(Some(&together.tree), two.result_tree.as_ref());
    assert_eq!(together.takes, [one.id.clone(), two.id.clone()]);
    let changed: Vec<_> = together.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(changed, ["a.txt", "m.txt"]);

    // The folder for fresh checks holds both, and goes with the result.
    let folder = world
        .workspaces
        .prepared_folder(&together.id)
        .await
        .unwrap();
    assert!(folder.starts_with(world.root()));
    assert_eq!(read(&folder, "a.txt"), "from one\n");
    assert_eq!(read(&folder, "m.txt"), "from two\n");
    assert_eq!(read(&world.top, "a.txt"), both("a.txt"));
    world.workspaces.discard(&alone.id).await.unwrap();
    let dropped = world.workspaces.apply(command(), &alone.id).await;
    assert!(matches!(dropped, Err(WorkspacesError::PrepareAgain(_))));

    assert!(matches!(
        world.apply(&together).await,
        ApplyOutcome::Applied { .. }
    ));
    assert_eq!(read(&world.top, "a.txt"), "from one\n");
    assert_eq!(read(&world.top, "m.txt"), "from two\n");
    assert!(!folder.exists());
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");

    // Each came with a commit of its own, so one goes and the other stays.
    let undone = world.workspaces.undo(command(), &one.id).await.unwrap();
    assert!(matches!(undone, UndoOutcome::Undone { .. }));
    assert_eq!(read(&world.top, "a.txt"), both("a.txt"));
    assert_eq!(read(&world.top, "m.txt"), "from two\n");
    assert_eq!(world.now(&two).await.state, WorkspaceState::Applied);
}

#[tokio::test]
async fn a_work_starts_from_what_it_stands_on_and_brings_it_along() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let two = world.done("two", &[], &[("m.txt", "from two\n")]).await;
    let on = [one.id.clone(), two.id.clone()];
    let three = world.work("three", &on).await;
    let folder = Path::new(&three.folder);
    assert_eq!(read(folder, "a.txt"), "from one\n");
    assert_eq!(read(folder, "m.txt"), "from two\n");
    write(folder, "z.txt", "from three\n");
    let three = world.finished(&three).await;
    let own = world.workspaces.changes(&three.id).await.unwrap().files;
    assert_eq!(own.len(), 1, "only its own work is shown: {own:?}");
    let on = [three.id.clone()];
    let four = world.done("four", &on, &[("d.txt", "4\n")]).await;

    // Rejecting the first names all that stand on it, near and far.
    let refused = world.workspaces.reject(command(), &one.id, false).await;
    let Err(WorkspacesError::StoodOn { works }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(works, [three.id.clone(), four.id.clone()]);
    let refused = world.workspaces.delete(command(), &one.id, true).await;
    assert!(matches!(refused, Err(WorkspacesError::StoodOn { .. })));

    let prepared = world.prepared(&[&four]).await;
    let ids = [&one, &two, &three, &four].map(|work| work.id.clone());
    assert_eq!(prepared.takes, ids);
    let ApplyOutcome::Applied { works, .. } = world.apply(&prepared).await else {
        panic!("held");
    };
    assert_eq!(works, ids);
    assert_eq!(read(&world.top, "z.txt"), "from three\n");
    // What others stand on cannot be taken from under them.
    let refused = world.workspaces.undo(command(), &one.id).await;
    assert!(matches!(refused, Err(WorkspacesError::StoodOn { .. })));
}

#[tokio::test]
async fn a_work_never_starts_on_results_that_conflict_or_are_not_there() {
    let world = World::new().await;
    let one = world.done("one", &[], &[("a.txt", "from one\n")]).await;
    let two = world.done("two", &[], &[("a.txt", "from two\n")]).await;
    let open = world.work("open", &[]).await;
    let service = &world.workspaces;
    let before = theirs(&world.top);

    let on = [one.id.clone(), two.id.clone()];
    let refused = world.open_work("x", &on).await;
    let Err(WorkspacesError::BaseConflict { work, files }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!((work, files), (two.id.clone(), vec!["a.txt".to_string()]));
    let on = [open.id.clone()];
    let refused = world.open_work("x", &on).await;
    assert!(matches!(refused, Err(WorkspacesError::NotReady { .. })));
    service.reject(command(), &one.id, false).await.unwrap();
    let on = [one.id.clone()];
    let refused = world.open_work("x", &on).await;
    assert!(matches!(refused, Err(WorkspacesError::TakenOut { .. })));
    assert_eq!(theirs(&world.top), before);
    assert_eq!(
        service.find(&thread("x")).await.unwrap().map(|w| w.id),
        None
    );

    // After a rejection the same owner starts anew, in another folder.
    let again = world.work("one", &[]).await;
    assert_ne!(again.id, one.id);
    assert_ne!(again.folder, one.folder);
}

#[tokio::test]
async fn hand_edits_in_the_works_folder_come_with_it_under_the_persons_name() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let folder = Path::new(&work.folder);
    write(folder, "a.txt", "the agent's\nand mine\n");
    let prepared = world.prepared(&[&work]).await;
    assert_ne!(Some(&prepared.tree), work.result_tree.as_ref());
    let now = world.now(&work).await;
    assert_eq!(Some(&prepared.tree), now.result_tree.as_ref());
    world.apply(&prepared).await;
    assert_eq!(read(&world.top, "a.txt"), "the agent's\nand mine\n");
    let last = now.result.unwrap();
    let author = git(&world.top, &["log", "-1", "--format=%an", &last]);
    assert_eq!(author, "Test Person");
}

#[tokio::test]
async fn an_applied_work_is_combined_with_commits_the_person_made_meanwhile() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    write(&world.top, "m.txt", "mine\n");
    let mine = commit_all(&world.top, "mine");
    let prepared = world.prepared(&[&work]).await;
    assert_ne!(Some(&prepared.tree), work.result_tree.as_ref());
    let ApplyOutcome::Applied { commit, .. } = world.apply(&prepared).await else {
        panic!("held");
    };
    assert_eq!(git(&world.top, &["rev-parse", &format!("{commit}^")]), mine);
    assert_eq!(read(&world.top, "m.txt"), "mine\n");
    assert_eq!(read(&world.top, "a.txt"), "the agent's\n");
}
