//! A work and the person's branch that change the same lines: both versions come into the
//! work's folder, and the work can be finished there.
use std::path::Path;

use core_workspaces::{
    ApplyOutcome, Held, Pause, Preparing, Step, Workspace, WorkspaceState, WorkspacesError,
};

use crate::support::{World, command, commit_all, exists, files, git, read, theirs, write};

/// What the person has of a file both changed, and what the work has.
const MINE: &str = "a.txt one, by the person\na.txt two\n";
const ITS: &str = "a.txt one, by the agent\na.txt two\n";
const BOTH: &str = "a.txt one, by the person and the agent\na.txt two\n";

impl World {
    /// A finished work whose `a.txt` the person changed in the same line since, beside a file
    /// of their own the work never saw.
    async fn in_conflict(&self) -> Workspace {
        let texts = [("a.txt", ITS), ("m.txt", "the agent's\n")];
        let work = self.done("one", &[], &texts).await;
        write(&self.top, "a.txt", MINE);
        write(&self.top, "z.txt", "the person's\n");
        commit_all(&self.top, "mine");
        self.conflicts(&work, &["a.txt"]).await;
        work
    }

    async fn conflicts(&self, work: &Workspace, named: &[&str]) {
        match self.preparing(&[work]).await {
            Preparing::Conflict { work: of, files } => {
                assert_eq!((of, files.as_slice()), (work.id.clone(), &owned(named)[..]))
            }
            ready => panic!("{ready:?}"),
        }
    }

    async fn sent_back(&self, work: &Workspace) -> Workspace {
        let sent = self.workspaces.send_back(command(), &work.id).await;
        sent.unwrap()
    }

    /// The paths a person reads as changed by the work.
    async fn changed(&self, work: &Workspace) -> Vec<String> {
        let changes = self.workspaces.changes(&work.id).await.unwrap();
        changes
            .files
            .into_iter()
            .map(|file| file.file.path)
            .collect()
    }

    async fn dies_sending_back(&self, work: &Workspace, step: Step) -> Pause {
        let pause = self.workspaces.hold_at(step);
        let (service, id) = (self.workspaces.clone(), work.id.clone());
        tokio::spawn(async move { service.send_back("the-command".into(), &id).await });
        pause.arrived().await;
        pause
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn folder(work: &Workspace) -> &Path {
    Path::new(&work.folder)
}

/// The files a refusal for marks names.
fn marked(answer: Result<Workspace, WorkspacesError>) -> Vec<String> {
    match answer {
        Err(WorkspacesError::ConflictMarkers { files, .. }) => files,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_work_sent_back_over_a_conflict_holds_both_versions_and_then_combines() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    let before = theirs(&world.top);

    let sent = world.sent_back(&work).await;
    assert_eq!((sent.state, &sent.result), (WorkspaceState::Open, &None));
    let brought = sent.brought_in.clone().unwrap();
    assert_eq!(brought.both, ["a.txt"]);
    assert_eq!((brought.taken.len(), brought.settled), (0, false));
    assert_eq!(
        (&brought.own, &brought.theirs),
        (work.result.as_ref().unwrap(), &world.head())
    );
    let text = read(folder(&work), "a.txt");
    assert!(
        text.contains("by the person") && text.contains("by the agent"),
        "{text}"
    );
    assert_eq!(read(folder(&work), "z.txt"), "the person's\n");
    assert_eq!(git(folder(&work), &["status", "--porcelain"]), "");
    assert_eq!(theirs(&world.top), before);
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");

    // The work's own changes hold nothing of the person's: no file, no commit, no writer.
    let changes = world.workspaces.changes(&work.id).await.unwrap();
    assert_eq!(world.changed(&work).await, ["a.txt", "m.txt"]);
    let subjects: Vec<_> = changes.commits.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["Left uncommitted by Codex"]);
    assert!(changes.files.iter().all(|file| file.writers.len() == 1));

    write(folder(&work), "a.txt", BOTH);
    let ready = world.finished(&work).await;
    assert!(ready.brought_in.unwrap().settled);
    assert_eq!(world.changed(&work).await, ["a.txt", "m.txt"]);
    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), BOTH);
    assert_eq!(read(&world.top, "m.txt"), "the agent's\n");
    assert_eq!(read(&world.top, "z.txt"), "the person's\n");
}

#[tokio::test]
async fn a_result_with_one_mark_left_is_refused() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    let sent = world.sent_back(&work).await;
    let text = read(folder(&work), "a.txt");
    let without = |sign: &str| -> String {
        let kept = text.lines().filter(|line| !line.starts_with(sign));
        kept.map(|line| format!("{line}\n")).collect()
    };
    let service = &world.workspaces;
    let result = async |text: &str| {
        write(folder(&work), "a.txt", text);
        service.keep_agent_work(&work.id, "Codex").await.unwrap();
        let commit = git(folder(&work), &["rev-parse", "HEAD"]);
        service.send_ready(&work.id, &commit).await
    };

    // Untouched, then with only some of the marks gone.
    let brought = sent.brought_in.unwrap();
    assert_eq!(
        marked(service.send_ready(&work.id, &brought.commit).await),
        ["a.txt"]
    );
    for sign in ["<<<<<<<", ">>>>>>>"] {
        assert_eq!(marked(result(&without(sign)).await), ["a.txt"], "{sign}");
    }
    let middle: String = (text.lines())
        .filter(|line| !line.starts_with("<<<<<<<") && !line.starts_with(">>>>>>>"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(marked(result(&middle).await), ["a.txt"]);
    // Under another name they are marks as well, and a result from before settles nothing.
    git(folder(&work), &["mv", "a.txt", "b.txt"]);
    write(folder(&work), "b.txt", &text);
    service.keep_agent_work(&work.id, "Codex").await.unwrap();
    let commit = git(folder(&work), &["rev-parse", "HEAD"]);
    assert_eq!(
        marked(service.send_ready(&work.id, &commit).await),
        ["b.txt"]
    );
    assert_eq!(
        marked(service.send_ready(&work.id, &brought.own).await),
        ["a.txt"]
    );
    assert_eq!(world.now(&work).await.state, WorkspaceState::Open);
    git(folder(&work), &["mv", "b.txt", "a.txt"]);

    // Marks of another merge, as a manual shows them, are text like any other.
    let manual = format!("{BOTH}<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> other\n");
    result(&manual).await.unwrap();
    // The person's own hand can bring them back: then nothing is taken either.
    write(folder(&work), "a.txt", &text);
    let refused = service.prepare(&world.project.id, std::slice::from_ref(&work.id));
    assert!(matches!(
        refused.await,
        Err(WorkspacesError::ConflictMarkers { .. })
    ));
}

#[tokio::test]
async fn a_branch_that_moves_on_is_brought_in_again() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    world.sent_back(&work).await;
    // Nobody settled it, and the branch moved: the folder keeps the marks it has.
    write(
        &world.top,
        "a.txt",
        "a.txt one, by the person again\na.txt two\n",
    );
    commit_all(&world.top, "again");
    let text = read(folder(&work), "a.txt");
    world.sent_back(&work).await;
    assert_eq!(read(folder(&work), "a.txt"), text);

    write(folder(&work), "a.txt", BOTH);
    let first = world.finished(&work).await;
    world.conflicts(&work, &["a.txt"]).await;
    let sent = world.sent_back(&work).await;
    let brought = sent.brought_in.unwrap();
    assert_eq!(brought.theirs, world.head());
    assert_ne!(brought.theirs, first.brought_in.unwrap().theirs);
    assert_eq!(world.changed(&work).await, ["a.txt", "m.txt"]);
    write(folder(&work), "a.txt", BOTH);
    world.finished(&work).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), BOTH);
}

#[tokio::test]
async fn a_work_that_combines_goes_on_as_it_is() {
    let world = World::new().await;
    let work = world.done("one", &[], &[("a.txt", ITS)]).await;
    write(&world.top, "z.txt", "the person's\n");
    commit_all(&world.top, "mine");
    let before = (theirs(folder(&work)), work.base.clone());
    let sent = world.sent_back(&work).await;
    assert_eq!(sent.brought_in, None);
    assert_eq!((theirs(folder(&work)), sent.base), before);
}

/// An image, a file the person removed and one the work removed.
#[tokio::test]
async fn a_file_git_cannot_mark_takes_the_persons_version_and_is_named() {
    let world = World::new().await;
    write(&world.top, "logo.bin", "a\0b");
    commit_all(&world.top, "logo");
    let work = world.work("one", &[]).await;
    let its = folder(&work);
    write(its, "logo.bin", "a\0the agent's");
    write(its, "m.txt", "the agent's\n");
    write(its, "new.txt", "the agent's\n");
    git(its, &["rm", "-q", "z.txt"]);
    let work = world.finished(&work).await;
    write(&world.top, "logo.bin", "a\0the person's");
    git(&world.top, &["rm", "-q", "m.txt"]);
    write(&world.top, "z.txt", "the person's\n");
    commit_all(&world.top, "mine");
    let named = ["logo.bin", "m.txt", "z.txt"];
    world.conflicts(&work, &named).await;

    let brought = world.sent_back(&work).await.brought_in.unwrap();
    assert_eq!((brought.both.len(), &brought.taken), (0, &owned(&named)));
    assert_eq!(read(folder(&work), "logo.bin"), "a\0the person's");
    assert!(!exists(folder(&work), "m.txt"));
    assert_eq!(read(folder(&work), "z.txt"), "the person's\n");
    let old = format!("{}:m.txt", brought.own);
    assert_eq!(git(folder(&work), &["show", &old]), "the agent's");
    assert_eq!(world.changed(&work).await, ["new.txt"]);
    write(folder(&work), "m.txt", "settled\n");
    world.finished(&work).await;
    world.applied(&work).await;
    assert_eq!(read(&world.top, "m.txt"), "settled\n");
}

#[tokio::test]
async fn a_person_who_takes_the_work_over_settles_it_in_its_folder() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    let service = &world.workspaces;
    let taken = service.take_over("take".into(), &work.id).await.unwrap();
    assert_eq!(taken.brought_in.as_ref().unwrap().both, ["a.txt"]);
    let ready = service.make_ready(command(), &work.id, "").await;
    assert_eq!(marked(ready.map(|ready| ready.work)), ["a.txt"]);

    write(folder(&work), "a.txt", BOTH);
    // The same request again takes nothing of that back.
    service.take_over("take".into(), &work.id).await.unwrap();
    assert_eq!(read(folder(&work), "a.txt"), BOTH);
    service.make_ready(command(), &work.id, "").await.unwrap();
    world.applied(&work).await;
    assert_eq!(read(&world.top, "a.txt"), BOTH);
}

#[tokio::test]
async fn a_work_that_stands_on_another_begins_at_that_result_too() {
    let world = World::new().await;
    let under = world
        .done("under", &[], &[("m.txt", "of the first\n")])
        .await;
    let on = std::slice::from_ref(&under.id);
    let work = world.done("one", on, &[("a.txt", ITS)]).await;
    write(&world.top, "a.txt", MINE);
    commit_all(&world.top, "mine");
    world.conflicts(&work, &["a.txt"]).await;

    world.sent_back(&work).await;
    assert_eq!(world.changed(&work).await, ["a.txt"]);
    write(folder(&work), "a.txt", BOTH);
    world.finished(&work).await;
    let prepared = world.prepared(&[&work]).await;
    assert_eq!(prepared.takes, [under.id.clone(), work.id.clone()]);
    world.apply(&prepared).await;
    assert_eq!(read(&world.top, "m.txt"), "of the first\n");
    assert_eq!(read(&world.top, "a.txt"), BOTH);
}

/// The one below is settled first, and `prepare` names it.
#[tokio::test]
async fn a_work_on_one_in_conflict_waits_for_that_one() {
    let world = World::new().await;
    let under = world.in_conflict().await;
    let on = std::slice::from_ref(&under.id);
    let refused = world.open_work("two", on).await;
    assert!(matches!(refused, Err(WorkspacesError::BaseConflict { .. })));

    git(&world.top, &["reset", "-q", "--hard", "HEAD^"]);
    let work = world.done("two", on, &[("src/lib.rs", "x\n")]).await;
    write(&world.top, "a.txt", MINE);
    commit_all(&world.top, "mine");
    match world.preparing(&[&work]).await {
        Preparing::Conflict { work, .. } => assert_eq!(work, under.id),
        ready => panic!("{ready:?}"),
    }
    let before = theirs(folder(&work));
    assert_eq!(world.sent_back(&work).await.brought_in, None);
    assert_eq!(theirs(folder(&work)), before);

    // With the one below settled, the other combines as it is.
    world.finished(&work).await;
    world.sent_back(&under).await;
    write(folder(&under), "a.txt", BOTH);
    world.finished(&under).await;
    let prepared = world.prepared(&[&work]).await;
    let held = world.apply(&prepared).await;
    assert!(matches!(held, ApplyOutcome::Applied { .. }), "{held:?}");
    assert_eq!(read(&world.top, "a.txt"), BOTH);
}

#[tokio::test]
async fn a_stop_before_the_folder_changed_leaves_the_work_as_it_was() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    let was = world.now(&work).await;
    let before = (theirs(folder(&work)), theirs(&world.top));
    let _dead = world.dies_sending_back(&work, Step::BringInRecorded).await;
    // Git had written one file when the machine stopped, and begun another.
    write(folder(&work), "z.txt", "the person's\n");
    let half = world.tmp.path().join("half");
    std::fs::write(&half, "").unwrap();
    std::fs::copy(&half, folder(&work).join("a.txt")).unwrap();

    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.taken_back, std::slice::from_ref(&work.id));
    assert_eq!((theirs(folder(&work)), theirs(&world.top)), before);
    let now = service.get(&work.id).await.unwrap();
    assert_eq!((now.state, now.result), (WorkspaceState::Ready, was.result));
    assert!(matches!(now.reason, Some(Held::Conflict { .. })));
    assert_eq!((now.base, now.brought_in), (was.base, None));
    assert_eq!(git(&world.top, &["for-each-ref", "refs/shadows"]), "");
    // The person asks again, with the very same request.
    let sent = service.send_back("the-command".into(), &work.id).await;
    assert_eq!(sent.unwrap().brought_in.unwrap().both, ["a.txt"]);
}

#[tokio::test]
async fn a_stop_after_the_folder_changed_is_finished() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    let _dead = world.dies_sending_back(&work, Step::BroughtIn).await;
    let before = files(folder(&work));

    let service = world.restarted();
    let found = service.recover().await.unwrap();
    assert_eq!(found.finished, std::slice::from_ref(&work.id));
    let now = service.get(&work.id).await.unwrap();
    assert_eq!((now.state, &now.result), (WorkspaceState::Open, &None));
    let commit = now.brought_in.unwrap().commit;
    assert_eq!(now.base, world.head());
    // A done mark that sends the old result again brings no old version into the branch.
    let old = service
        .send_ready(&work.id, work.result.as_ref().unwrap())
        .await;
    assert_eq!(marked(old), ["a.txt"]);
    let sent = service.send_back("the-command".into(), &work.id).await;
    assert_eq!(sent.unwrap().brought_in.unwrap().commit, commit);
    assert_eq!(files(folder(&work)), before);
}

/// What Git ignores in the folder is in no commit, so nothing is written over it.
#[tokio::test]
async fn an_ignored_file_in_the_way_refuses_and_changes_nothing() {
    let world = World::new().await;
    let work = world.in_conflict().await;
    write(folder(&work), ".env", "typed here\n");
    write(&world.top, ".env", "theirs\n");
    git(&world.top, &["add", "-f", ".env"]);
    commit_all(&world.top, "env");
    let before = theirs(folder(&work));

    let refused = world.workspaces.send_back(command(), &work.id).await;
    match refused {
        Err(WorkspacesError::InTheWay { files }) => assert_eq!(files, [".env"]),
        other => panic!("{other:?}"),
    }
    assert_eq!(theirs(folder(&work)), before);
    let now = world.now(&work).await;
    assert_eq!(
        (now.state, now.result),
        (WorkspaceState::Ready, work.result)
    );
}
