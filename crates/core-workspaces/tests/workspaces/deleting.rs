//! Deleting a work's folder without losing what only it holds.
use std::path::Path;

use core_workspaces::{Deleted, UndoOutcome, WorkspaceState, WorkspacesError};

use crate::support::{World, command, commit_all, exists, git, read, theirs, try_git, write};

#[tokio::test]
async fn consent_to_losing_an_ignored_file_expires_when_the_file_changes() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    write(folder, "run.log", "reviewed\n");
    let old = world
        .workspaces
        .changes(&work.id)
        .await
        .unwrap()
        .loss_review;
    assert!(old.is_some());
    write(folder, "run.log", "new work since review\n");
    let result = world.workspaces.delete(command(), &work.id, old).await;
    assert!(matches!(result, Err(WorkspacesError::NotKept { .. })));
    assert_eq!(read(folder, "run.log"), "new work since review\n");
}

#[tokio::test]
async fn what_only_the_folder_held_is_kept_under_a_reference_and_counted() {
    let world = World::new().await;
    write(&world.top, "z.txt", "my edit\n");
    let before = theirs(&world.top);
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let folder = Path::new(&work.folder);
    write(folder, "a.txt", "changed after\n");
    write(folder, "إضافة.txt", "new\n");
    std::fs::remove_file(folder.join("m.txt")).unwrap();
    // Staged once, then typed over: both are somebody's work.
    write(folder, "z.txt", "staged\n");
    git(folder, &["add", "z.txt"]);
    write(folder, "z.txt", "typed over\n");

    let deleted = world.workspaces.delete(command(), &work.id, None).await;
    let deleted = deleted.unwrap();
    assert_eq!((deleted.files, deleted.commits), (4, 1));
    let kept = deleted.kept_ref.unwrap();
    assert_eq!(kept, format!("refs/shadows/kept/{}", work.id));
    let show = |path: &str| try_git(&world.top, &["show", &format!("{kept}:{path}")]);
    assert_eq!(show("a.txt").unwrap(), "changed after");
    assert_eq!(show("إضافة.txt").unwrap(), "new");
    assert_eq!(show("z.txt").unwrap(), "typed over");
    assert!(show("m.txt").is_err());
    let all = git(&world.top, &["log", "--format=%H", &kept]);
    let staged = all.lines().filter(|commit| {
        try_git(&world.top, &["show", &format!("{commit}:z.txt")]).as_deref() == Ok("staged")
    });
    assert_eq!(staged.count(), 1);
    let result = work.result.clone().unwrap();
    git(&world.top, &["merge-base", "--is-ancestor", &result, &kept]);

    assert!(!folder.exists());
    assert_eq!(git(&world.top, &["branch", "--list", "shadows/*"]), "");
    assert_eq!(git(&world.top, &["worktree", "list"]).lines().count(), 1);
    assert_eq!(theirs(&world.top), before);
    // Its changes can still be read.
    let changes = world.workspaces.changes(&work.id).await.unwrap();
    assert!(changes.files.iter().any(|file| file.file.path == "a.txt"));
}

#[tokio::test]
async fn an_applied_or_untouched_work_leaves_nothing_to_keep() {
    let world = World::new().await;
    let nothing = Deleted {
        files: 0,
        commits: 0,
        kept_ref: None,
    };
    let applied = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    world.applied(&applied).await;
    let untouched = world.work("two", &[]).await;
    for work in [&applied, &untouched] {
        let deleted = world.workspaces.delete(command(), &work.id, None).await;
        assert_eq!(deleted.unwrap(), nothing);
    }
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");

    // Its folder is gone, and the result can still be taken back out of the branch.
    let undone = world.workspaces.undo(command(), &applied.id).await.unwrap();
    assert!(matches!(undone, UndoOutcome::Undone { commit: Some(_) }));
    assert_eq!(read(&world.top, "a.txt"), "a.txt one\na.txt two\n");
    let now = world.now(&applied).await;
    assert_eq!(now.state, WorkspaceState::Deleted);
    assert_eq!(now.applied_commit, None);
}

#[tokio::test]
async fn files_git_would_not_keep_are_named_before_they_are_lost() {
    let world = World::new().await;
    write(&world.top, ".env", "SECRET=1\n");
    let carry = vec![".env".to_string()];
    let set = world
        .workspaces
        .set_carry(command(), &world.project.id, carry);
    set.await.unwrap();
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    // A plain copy of the project's own file is no loss.
    assert_eq!(read(folder, ".env"), "SECRET=1\n");
    write(folder, "run.log", "a result only this file has\n");
    write(folder, "clone/file.txt", "inside\n");
    git(folder, &["init", "-q", "clone"]);
    let before = theirs(folder);
    let changes = world.workspaces.changes(&work.id).await.unwrap();
    let refused = world.workspaces.delete(command(), &work.id, None).await;
    let Err(WorkspacesError::NotKept { mut files }) = refused else {
        panic!("{refused:?}");
    };
    files.sort();
    assert_eq!(files, ["clone/", "run.log"]);
    let mut shown = changes.not_kept;
    shown.sort();
    assert_eq!(shown, files);
    assert_eq!(theirs(folder), before);

    write(folder, ".env", "SECRET=2\n");
    let refused = world.workspaces.delete(command(), &work.id, None).await;
    let Err(error @ WorkspacesError::NotKept { .. }) = refused else {
        panic!("{refused:?}");
    };
    let text = error.to_string();
    assert!(text.contains(".env") && !text.contains("SECRET"), "{text}");
    let review = world
        .workspaces
        .changes(&work.id)
        .await
        .unwrap()
        .loss_review;
    let deleted = world.workspaces.delete(command(), &work.id, review).await;
    assert!(deleted.is_ok());
    assert!(!folder.exists());
    assert_eq!(read(&world.top, ".env"), "SECRET=1\n");
}

/// A link in the folder, as package managers make, is removed; what it leads to is not.
#[tokio::test]
async fn what_a_link_in_the_folder_leads_to_stays() {
    let world = World::new().await;
    write(&world.top, "target/shared/lib.txt", "mine\n");
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    std::fs::create_dir_all(folder.join("target")).unwrap();
    let (link, to) = (folder.join("target/link"), world.top.join("target/shared"));
    #[cfg(windows)]
    {
        let shown = |path: &Path| path.to_string_lossy().replace('/', "\\");
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J", &shown(&link), &shown(&to)])
            .output()
            .unwrap();
        assert!(made.status.success());
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&to, &link).unwrap();
    assert!(exists(&link, "lib.txt"));
    let review = world
        .workspaces
        .changes(&work.id)
        .await
        .unwrap()
        .loss_review;
    let deleted = world.workspaces.delete(command(), &work.id, review).await;
    assert!(deleted.is_ok(), "{deleted:?}");
    assert!(!folder.exists());
    assert_eq!(read(&world.top, "target/shared/lib.txt"), "mine\n");
}

/// The person checked the work's branch out to try it: it is theirs now.
#[tokio::test]
async fn a_branch_the_person_has_checked_out_stays() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", "the agent's\n")]).await;
    let folder = Path::new(&work.folder);
    git(folder, &["checkout", "-q", "--detach"]);
    git(&world.top, &["checkout", "-q", &work.branch]);
    let before = theirs(&world.top);
    let deleted = world.workspaces.delete(command(), &work.id, None).await;
    assert!(deleted.is_ok(), "{deleted:?}");
    assert_eq!(theirs(&world.top), before);
    write(&world.top, "m.txt", "mine\n");
    commit_all(&world.top, "mine");
}
