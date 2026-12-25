//! What a person reads of a work before they decide about it.
use std::path::Path;

use codebase::{FileDifference, HunkOp};
use core_workspaces::{Workspace, WorkspaceState, Writer};

use crate::support::{World, command, git, write};

impl World {
    /// The lines a file's difference adds and removes.
    async fn lines(&self, work: &Workspace, path: &str) -> (Vec<String>, Vec<String>) {
        let differs = self.workspaces.difference(&work.id, path).await.unwrap();
        let FileDifference::Changed { hunks, .. } = differs else {
            panic!("{path}: {differs:?}");
        };
        let of = |op: HunkOp| -> Vec<String> {
            let lines = hunks.iter().flat_map(|hunk| &hunk.lines);
            let lines = lines.filter(|line| line.op == op);
            lines.map(|line| line.text.clone()).collect()
        };
        (of(HunkOp::Add), of(HunkOp::Remove))
    }
}

#[tokio::test]
async fn every_file_names_who_wrote_it_and_shows_its_lines_until_and_after_the_end() {
    let world = World::new().await;
    let service = &world.workspaces;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    write(folder, "a.txt", "a.txt one\nfrom the agent\n");
    write(folder, "m.txt", "from the agent\n");
    write(folder, ".env", "TOKEN=not-to-be-shown\n");
    git(folder, &["add", "-f", ".env"]);
    service.keep_agent_work(&work.id, "Codex").await.unwrap();
    write(folder, "a.txt", "a.txt one\nfrom the agent\nby hand\n");
    write(folder, "new.txt", "not kept yet\n");
    // What nobody committed yet is shown as well.
    let (added, removed) = world.lines(&work, "a.txt").await;
    assert_eq!(added, ["from the agent", "by hand"]);
    assert_eq!(removed, ["a.txt two"]);
    assert_eq!(world.lines(&work, "new.txt").await.0, ["not kept yet"]);
    service.keep_person_work(&work.id).await.unwrap();
    let work = world.finished(&work).await;

    let agent = || Writer::Agent {
        name: "Codex".into(),
    };
    let by = |changes: &core_workspaces::WorkspaceChanges, path: &str| {
        let file = changes.files.iter().find(|file| file.file.path == path);
        file.unwrap().writers.clone()
    };
    let changes = service.changes(&work.id).await.unwrap();
    assert_eq!(by(&changes, "a.txt"), [agent(), Writer::Person]);
    assert_eq!(by(&changes, "m.txt"), [agent()]);
    assert_eq!(by(&changes, "new.txt"), [Writer::Person]);

    world.applied(&work).await;
    let deleted = service.delete(command(), &work.id, true).await;
    deleted.unwrap();
    assert_eq!(world.now(&work).await.state, WorkspaceState::Deleted);
    let changes = service.changes(&work.id).await.unwrap();
    assert_eq!(by(&changes, "a.txt"), [agent(), Writer::Person]);
    let (added, _) = world.lines(&work, "a.txt").await;
    assert_eq!(added, ["from the agent", "by hand"]);
    let secret = service.difference(&work.id, ".env").await.unwrap();
    assert_eq!(secret, FileDifference::HoldsSecrets);
    let same = service.difference(&work.id, "z.txt").await.unwrap();
    assert_eq!(same, FileDifference::Unchanged);
    let outside = service.difference(&work.id, "../a.txt").await;
    assert!(outside.is_err());
}

/// A turn's leftovers are committed after its report: nobody reported or checked them.
#[tokio::test]
async fn what_an_agent_left_after_its_result_is_told_and_is_not_in_it() {
    let world = World::new().await;
    let service = &world.workspaces;
    let work = world.done("one", &[], &[("a.txt", "reported\n")]).await;
    let folder = Path::new(&work.folder);
    write(folder, "late.txt", "nobody reported this\n");
    service.keep_agent_work(&work.id, "Codex").await.unwrap();
    let paths = |changes: &core_workspaces::WorkspaceChanges| -> Vec<String> {
        let files = changes.files.iter();
        files.map(|file| file.file.path.clone()).collect()
    };
    let changes = service.changes(&work.id).await.unwrap();
    assert_eq!(paths(&changes), ["a.txt"]);
    assert_eq!(changes.left_out, ["late.txt"]);
    let late = service.difference(&work.id, "late.txt").await.unwrap();
    assert_eq!(late, FileDifference::Missing);
    let prepared = world.prepared(&[&work]).await;
    assert_eq!(world.now(&work).await.result, work.result);
    let files: Vec<_> = prepared.files.iter().map(|file| &file.path).collect();
    assert_eq!(files, ["a.txt"]);

    // The person went on from there, by hand: what they built on comes with it, and is shown.
    write(folder, "late.txt", "nobody reported this\nand mine\n");
    let prepared = world.prepared(&[&work]).await;
    let files: Vec<_> = prepared.files.iter().map(|file| &file.path).collect();
    assert_eq!(files, ["a.txt", "late.txt"]);
    assert_ne!(Some(prepared.tree), work.result_tree);
    let changes = service.changes(&work.id).await.unwrap();
    assert_eq!(changes.left_out, Vec::<String>::new());
    assert_eq!(paths(&changes), ["a.txt", "late.txt"]);
}
