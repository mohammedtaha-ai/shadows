//! A work in the person's own hands, from taking it over to saying that it is ready.
use std::path::Path;

use core_workspaces::{Readied, Workspace, WorkspaceState, WorkspacesError, Writer};

use crate::support::{World, command, git, read, write};

impl World {
    async fn taken(&self, work: &Workspace) -> Workspace {
        let taken = self.workspaces.take_over(command(), &work.id).await;
        taken.unwrap()
    }

    async fn ready(&self, work: &Workspace, words: &str) -> Result<Readied, WorkspacesError> {
        let service = &self.workspaces;
        service.make_ready(command(), &work.id, words).await
    }
}

#[tokio::test]
async fn a_work_the_person_finished_by_hand_enters_as_their_own_result() {
    let world = World::new().await;
    let service = &world.workspaces;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    write(folder, "a.txt", "from the agent\n");
    service.keep_agent_work(&work.id, "Codex").await.unwrap();
    let refused = world.ready(&work, "").await;
    assert!(
        matches!(refused, Err(WorkspacesError::NotTakenOver)),
        "{refused:?}"
    );

    let taken = world.taken(&work).await;
    assert!(taken.taken_over_at.is_some());
    write(folder, "m.txt", "by hand\n");
    write(folder, "target/out", "built\n");
    // The agent stopped before; what is new since is not its work, whoever asks to keep it.
    let kept = service.keep_agent_work(&work.id, "Codex").await.unwrap();
    assert_eq!(kept, None);
    let lines = world.ready(&work, "two\nlines").await;
    assert!(
        matches!(lines, Err(WorkspacesError::Invalid(_))),
        "{lines:?}"
    );

    let press = command();
    let said = " finished the second file ";
    let ready = service.make_ready(press.clone(), &work.id, said).await;
    let ready = ready.unwrap();
    assert_eq!(ready.not_taken, ["target/"], "named, and not taken");
    assert_eq!(ready.work.state, WorkspaceState::Ready);
    let words = ready.work.made_ready.as_ref().map(|by| by.words.as_str());
    assert_eq!(words, Some("finished the second file"));
    let tip = git(folder, &["rev-parse", "HEAD"]);
    assert_eq!(ready.work.result.as_deref(), Some(tip.as_str()));
    let again = service.make_ready(press, &work.id, said).await.unwrap();
    assert_eq!(
        again.not_taken, ready.not_taken,
        "a repeat answers the same"
    );

    let changes = service.changes(&work.id).await.unwrap();
    let by = |path: &str| {
        let file = changes.files.iter().find(|file| file.file.path == path);
        file.unwrap().writers.clone()
    };
    let name = "Codex".to_string();
    assert_eq!(by("a.txt"), [Writer::Agent { name }]);
    assert_eq!(by("m.txt"), [Writer::Person]);
    world.applied(&work).await;
    assert_eq!(read(&world.top, "m.txt"), "by hand\n");
    assert!(world.now(&work).await.made_ready.is_some());
}

#[tokio::test]
async fn a_work_with_nothing_new_is_not_ready_and_stays_in_the_persons_hands() {
    let world = World::new().await;
    let work = world.work("one", &[]).await;
    let folder = Path::new(&work.folder);
    let before = read(folder, "a.txt");
    write(folder, "a.txt", "an idea\n");
    let service = &world.workspaces;
    service.keep_agent_work(&work.id, "Codex").await.unwrap();
    world.taken(&work).await;
    write(folder, "a.txt", &before);
    let refused = world.ready(&work, "").await;
    assert!(
        matches!(refused, Err(WorkspacesError::EmptyResult)),
        "{refused:?}"
    );
    let now = world.now(&work).await;
    assert_eq!(now.state, WorkspaceState::Open);
    assert!(now.taken_over_at.is_some());
}

#[tokio::test]
async fn a_ready_work_goes_on_with_all_that_is_in_it() {
    let world = World::new().await;
    let service = &world.workspaces;
    let work = world.done("one", &[], &[("a.txt", "one\n")]).await;
    let folder = Path::new(&work.folder);
    let open = |work: &Workspace| {
        let (result, ready) = (&work.result, &work.made_ready);
        work.state == WorkspaceState::Open && result.is_none() && ready.is_none()
    };

    let taken = world.taken(&work).await;
    assert!(open(&taken), "{taken:?}");
    let first = world.ready(&work, "").await.unwrap().work;
    assert_eq!(first.result, work.result, "the agent's commit stands");
    write(folder, "m.txt", "more\n");
    let taken = world.taken(&work).await;
    assert!(open(&taken) && taken.taken_over_at.is_some(), "{taken:?}");
    world.ready(&work, "more").await.unwrap();

    let sent = service.send_back(command(), &work.id).await.unwrap();
    assert!(open(&sent), "{sent:?}");
    // Its agent's next turn begins with this.
    service.keep_person_work(&work.id).await.unwrap();
    assert_eq!(world.now(&work).await.taken_over_at, None);
    assert_eq!(read(folder, "a.txt"), "one\n");
    assert_eq!(read(folder, "m.txt"), "more\n");
    let refused = world.ready(&work, "").await;
    assert!(
        matches!(refused, Err(WorkspacesError::NotTakenOver)),
        "{refused:?}"
    );
}
