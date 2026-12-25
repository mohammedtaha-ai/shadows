//! The line ends of the person's files, through every way Shadows writes in a folder they use: a
//! byte the work did not change is the byte it was.
use std::path::Path;

use core_workspaces::{ApplyOutcome, Step, Workspace};

use crate::support::{World, command, commit_all, exists, files, git, read, theirs, write};

/// A repository of a person with this setting, whose editor writes what it likes.
async fn person(autocrlf: &str) -> World {
    World::with("repo", "", |top| {
        git(top, &["config", "core.autocrlf", autocrlf]);
        write(top, "lf.txt", "one\ntwo\nthree\nfour\n");
        write(top, "crlf.txt", "one\r\ntwo\r\nthree\r\n");
        write(top, "mixed.txt", "zero\none\r\ntwo\nthree\r\n\nlast");
        write(top, "gone.txt", "one\ntwo\n");
        write(top, "gone-mixed.txt", "one\r\ntwo\n");
        std::fs::write(top.join("letters.txt"), b"\xd3\xe1\xc7\xe3\ntwo\n").unwrap();
        std::fs::write(top.join("picture.bin"), b"\0one\ntwo\r\n").unwrap();
        commit_all(top, "first");
    })
    .await
}

const CHANGED: [&str; 5] = [
    "lf.txt",
    "crlf.txt",
    "mixed.txt",
    "letters.txt",
    "picture.bin",
];

/// `two` as the work has it, and every other byte as it is.
fn by_the_work(text: &[u8]) -> Vec<u8> {
    let at = text.windows(3).position(|word| word == b"two").unwrap();
    [&text[..at], b"2, by the work", &text[at + 3..]].concat()
}

/// A work that changes one word of each file, removes two and makes one.
async fn work(world: &World) -> Workspace {
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    for path in CHANGED {
        let at = folder.join(path);
        let text = std::fs::read(&at).unwrap();
        std::fs::write(at, by_the_work(&text)).unwrap();
    }
    std::fs::remove_file(folder.join("gone.txt")).unwrap();
    std::fs::remove_file(folder.join("gone-mixed.txt")).unwrap();
    write(folder, "new.txt", "made\n");
    world.finished(&work).await
}

/// Git calls nothing changed, not even the look that compares sizes only.
fn assert_clean(top: &Path) {
    assert_eq!(git(top, &["diff-files", "--name-only"]), "");
    assert_eq!(git(top, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_result_taken_in_and_out_again_changes_only_its_own_bytes() {
    for autocrlf in ["true", "false", "input"] {
        let world = person(autocrlf).await;
        let top = &world.top;
        let before = files(top);
        let work = work(&world).await;
        world.applied(&work).await;
        for path in CHANGED {
            let was = before[path].as_deref().unwrap();
            let now = std::fs::read(top.join(path)).unwrap();
            assert_eq!(now, by_the_work(was), "{path}, autocrlf {autocrlf}");
        }
        // A new file is nobody's yet: Git writes it as the person set it.
        let new = if autocrlf == "true" {
            "made\r\n"
        } else {
            "made\n"
        };
        assert_eq!(read(top, "new.txt"), new);
        assert_clean(top);
        let lines = git(top, &["diff", "--numstat", "HEAD~1", "--", "mixed.txt"]);
        assert_eq!(lines, "1\t1\tmixed.txt");

        let undone = world.workspaces.undo(command(), &work.id).await;
        undone.unwrap();
        assert_eq!(files(top), before, "autocrlf {autocrlf}");
        assert_clean(top);
    }
}

#[tokio::test]
async fn a_rule_of_the_repository_about_a_file_stands_over_what_was_on_the_disk() {
    let world = World::with("repo", "", |top| {
        git(top, &["config", "core.autocrlf", "true"]);
        let rules = "*.sh text eol=lf\n*.raw -text\n*.md text\n";
        write(top, ".gitattributes", rules);
        for path in ["run.sh", "data.raw"] {
            write(top, path, "one\r\ntwo\r\n");
        }
        // Text, and nothing said of its ends: they are the person's.
        write(top, "page.md", "one\ntwo\n");
        commit_all(top, "first");
    })
    .await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    for path in ["run.sh", "data.raw", "page.md"] {
        let text = read(folder, path);
        write(folder, path, &text.replace("two", "2"));
    }
    let work = world.finished(&work).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, "run.sh"), "one\n2\n");
    assert_eq!(read(&world.top, "data.raw"), "one\r\n2\r\n");
    assert_eq!(read(&world.top, "page.md"), "one\n2\n");
    assert_clean(&world.top);
}

/// Git has moved the branch and Shadows stops: the next start ends the lines, and leaves a file
/// the person saved in between.
#[tokio::test]
async fn a_stop_before_the_lines_are_ended_is_finished_and_the_persons_save_wins() {
    let world = person("true").await;
    let before = files(&world.top);
    let work = work(&world).await;
    let prepared = world.prepared(&[&work]).await;
    let pause = world.workspaces.hold_at(Step::BranchMoved);
    let (service, id) = (world.workspaces.clone(), prepared.id.clone());
    let stopped = tokio::spawn(async move { service.apply(command(), &id).await });
    pause.arrived().await;
    write(&world.top, "mixed.txt", "saved by the person\n");
    world.restarted().recover().await.unwrap();
    assert_eq!(read(&world.top, "mixed.txt"), "saved by the person\n");
    for path in ["lf.txt", "letters.txt"] {
        let was = before[path].as_deref().unwrap();
        let now = std::fs::read(world.top.join(path)).unwrap();
        assert_eq!(now, by_the_work(was), "{path}");
    }
    let status = git(&world.top, &["status", "--porcelain"]);
    assert_eq!(status.trim(), "M mixed.txt");
    drop(pause);
    stopped.abort();
}

/// A work goes on over a conflict, in the agent's hands and in the person's: its folder is
/// written too.
#[tokio::test]
async fn a_folder_that_gets_the_persons_version_keeps_the_ends_of_its_lines() {
    for taken_over in [false, true] {
        let world = person("true").await;
        let work = world.work("one", &[]).await;
        let folder = Path::new(&work.folder);
        write(folder, "lf.txt", "one\n2, by the work\nthree\nfour\n");
        write(folder, "crlf.txt", "1\ntwo\nthree\n");
        let work = world.finished(&work).await;
        write(&world.top, "lf.txt", "one\n2, by the person\nthree\nfour\n");
        write(&world.top, "crlf.txt", "one\r\ntwo\r\n3\r\n");
        commit_all(&world.top, "the person's");
        let before = theirs(&world.top);

        let id = &work.id;
        let service = &world.workspaces;
        let went_on = match taken_over {
            true => service.take_over(command(), id).await.map(drop),
            false => service.send_back(command(), id).await.map(drop),
        };
        went_on.unwrap();
        let both = read(folder, "lf.txt");
        assert!(both.contains("<<<<<<<") && !both.contains('\r'), "{both:?}");
        assert_eq!(read(folder, "crlf.txt"), "1\ntwo\n3\n");
        assert!(exists(folder, "gone.txt"));
        assert_clean(folder);
        assert_eq!(theirs(&world.top), before);
    }
}

#[tokio::test]
async fn a_result_on_top_of_one_keeps_the_ends_the_first_one_kept() {
    let world = person("true").await;
    let before = files(&world.top);
    let first = work(&world).await;
    world.applied(&first).await;
    let second = world.work("two", &[]).await;
    let folder = Path::new(&second.folder);
    let text = read(folder, "lf.txt");
    write(folder, "lf.txt", &text.replace("four", "4"));
    let second = world.finished(&second).await;
    let prepared = world.prepared(&[&second]).await;
    let applied = world.apply(&prepared).await;
    assert!(
        matches!(applied, ApplyOutcome::Applied { .. }),
        "{applied:?}"
    );
    assert_eq!(
        read(&world.top, "lf.txt"),
        "one\n2, by the work\nthree\n4\n"
    );
    let service = &world.workspaces;
    service.undo(command(), &first.id).await.unwrap();
    assert_eq!(read(&world.top, "lf.txt"), "one\ntwo\nthree\n4\n");
    service.undo(command(), &second.id).await.unwrap();
    assert_eq!(files(&world.top), before);
    assert_clean(&world.top);
}
