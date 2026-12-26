//! A conversation's own work: its agent writes in a copy, and nothing of it is in the person's
//! files before they take it in.

use std::path::Path;

use shadows_core::workspaces::{
    ApplyOutcome, Effective, Held, Mode, ModeScope, Policy, PolicyRule, Preparing, SetFor,
    Workspace, WorkspaceState,
};

use super::*;

const APP: &str = "export const title = 'Orders'\n";
const CHANGED: &str = "export const title = 'All orders'\n";

impl World {
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.dir.join(path)).unwrap()
    }

    /// The conversation's work as it stands; a taken one too.
    async fn work(&self) -> Option<Workspace> {
        let works = self.core.workspaces();
        works.find(&self.owner()).await.unwrap()
    }

    /// The person presses "take it into my files" on the conversation's card.
    async fn taken_in(&self, work: &Workspace) {
        let works = self.core.workspaces();
        let prepared = works
            .prepare(&self.project, std::slice::from_ref(&work.id))
            .await;
        let Preparing::Ready { prepared } = prepared.unwrap() else {
            panic!("nothing of the person's is in the way");
        };
        let command = format!("take-{}", work.id);
        let applied = works.apply(command, &prepared.id).await.unwrap();
        assert!(
            matches!(applied, ApplyOutcome::Applied { .. }),
            "{applied:?}"
        );
    }

    /// A turn whose agent notes `path`, writes `text` where it was told to, and ends.
    async fn changes_apart(&self, command: &str, path: &str, text: &str) -> String {
        let write = |folder: &Path| std::fs::write(folder.join(path), text).unwrap();
        self.round(command, &[path], write).await
    }

    /// A turn whose agent notes `paths`, does `write` in the folder it was told, and ends.
    async fn round(&self, command: &str, paths: &[&str], write: impl FnOnce(&Path)) -> String {
        let op = self.running(command).await;
        let folder = self.note(paths, "the title").await.folder.unwrap();
        write(Path::new(&folder));
        self.settle(&op).await;
        folder
    }

    /// Shadows was closed and started again.
    async fn restarted(&mut self) {
        let end = std::future::pending();
        let closed = self.core.shut_down(Duration::from_secs(5), end);
        closed.await.unwrap();
        // Closing ends the database's connections as well: a start opens the file again.
        let home = self._tmp.path();
        let opened = Storage::open(&home.join("s.sqlite3")).await.unwrap();
        self.storage = Arc::new(opened);
        self.core = core_over(&self.storage, home).await;
    }

    async fn takes_in_by_itself(&self) {
        let scope = ModeScope::Project {
            project_id: self.project.clone(),
        };
        let works = self.core.workspaces();
        let set = works.set_mode("autonomous".into(), scope, Some(Mode::Autonomous));
        set.await.unwrap();
    }

    /// Where this conversation's agent writes now, and why there.
    async fn mode(&self) -> Effective {
        let owner = self.owner();
        let work = Some((&owner, &["Planner"][..]));
        let works = self.core.workspaces();
        works.mode_for(&self.project, None, work).await.unwrap()
    }

    /// The question about writing in the person's own files, answered with its option `option`.
    async fn answer_once(&self, option: usize) {
        let turns = self.core.turns();
        let open = turns.open_questions().await.unwrap();
        let [open] = open.as_slice() else {
            panic!("one question: {open:?}");
        };
        let answered = turns
            .answer(
                format!("answer-{}", open.id),
                &self.thread,
                &open.id,
                option,
            )
            .await
            .unwrap();
        let Queued::Started { operation_id } = answered else {
            panic!("an idle conversation takes the answer: {answered:?}");
        };
        self.ended(&operation_id).await;
    }

    async fn permissions(&self) -> usize {
        let works = self.core.workspaces();
        works.grants(&self.project).await.unwrap().len()
    }
}

#[tokio::test]
async fn a_conversation_writes_apart_and_its_change_enters_on_the_persons_press() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP), ("list.md", "- one\n")]);
    w.person_wrote("list.md").await;
    let folder = w.changes_apart("t1", "src/app.ts", CHANGED).await;
    assert!(!Path::new(&folder).starts_with(&w.dir));
    assert_eq!(w.read("src/app.ts"), APP, "the person's file is as it was");

    let work = w.work().await.unwrap();
    let changes = w.changes().await;
    let [note, left] = changes.as_slice() else {
        panic!("the note, and what the turn left: {changes:?}");
    };
    assert_eq!(note.card.as_ref().unwrap()["own"]["told"], true);
    let card = left.card.as_ref().unwrap();
    assert_eq!(card["paths"], serde_json::json!(["src/app.ts"]));
    assert_eq!(card["own"]["work"], work.id.to_string());
    assert_eq!(card["own"]["result"], work.result.clone().unwrap());
    assert_eq!(card["tier"], "ordinary");
    assert_eq!(left.body, "the title");
    let told = w.said_to_the_agent("t2").await;
    assert!(told.contains("src/app.ts"), "it waits: {told}");

    w.taken_in(&work).await;
    assert_eq!(w.read("src/app.ts"), CHANGED);
    assert_eq!(w.read("list.md"), "the person's\n");

    // The agent hears once that it was taken in, and its next change starts anew.
    let told = w.said_to_the_agent("t3").await;
    assert!(told.contains("src/app.ts"), "{told}");
    let told = w.said_to_the_agent("t4").await;
    assert!(!told.contains("src/app.ts"), "told twice: {told}");
    let next = w.changes_apart("t5", "src/app.ts", APP).await;
    assert_ne!(next, folder);
    assert_eq!(w.changes().await.len(), 4);
    w.close().await;
}

/// The agent reads the project where it is and may write in this conversation's folder beside
/// it, and in no other conversation's.
#[tokio::test]
async fn the_agent_is_opened_in_the_project_with_its_conversations_folder_beside_it() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    let opened = w.report("t1").await;
    assert_eq!(
        dunce::canonicalize(opened["cwd"].as_str().unwrap()).unwrap(),
        { dunce::canonicalize(&w.dir).unwrap() }
    );
    let folders: Vec<PathBuf> = serde_json::from_value(opened["directories"].clone()).unwrap();
    let [folder] = folders.as_slice() else {
        panic!("one folder: {folders:?}");
    };
    let op = w.running("t2").await;
    let note = w.note(&["src/app.ts"], "the title").await;
    let written = PathBuf::from(note.folder.unwrap());
    assert!(written.starts_with(folder), "{written:?} in {folder:?}");
    w.settle(&op).await;
    w.close().await;
}

#[tokio::test]
async fn a_change_goes_on_in_the_work_that_waits() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP), ("src/list.ts", APP)]);
    let first = w.changes_apart("t1", "src/app.ts", CHANGED).await;
    let second = w.changes_apart("t2", "src/list.ts", CHANGED).await;
    assert_eq!(first, second);
    let changes = w.changes().await;
    let card = changes.last().unwrap().card.as_ref().unwrap();
    assert_eq!(
        card["paths"],
        serde_json::json!(["src/app.ts", "src/list.ts"])
    );
    let work = w.work().await.unwrap();
    assert_eq!(card["own"]["result"], work.result.clone().unwrap());
    w.taken_in(&work).await;
    assert_eq!(w.read("src/app.ts"), CHANGED);
    assert_eq!(w.read("src/list.ts"), CHANGED);
    w.close().await;
}

/// What the card names, what the review shows and what enters are one set, whatever the rounds
/// did to a file and whenever Shadows was started again.
#[tokio::test]
async fn every_file_of_every_round_is_on_the_card_in_the_review_and_in_what_enters() {
    let mut w = world().await;
    let files = ["again.ts", "back.ts", "gone.ts", "kept.ts", "once.ts"];
    w.committed(&files.map(|path| (path, APP)));
    let old = "one line\nand another\nand a third\n";
    std::fs::write(w.dir.join("old.ts"), old).unwrap();
    w.git(&["add", "."]);
    w.git(&["commit", "-qm", "second"]);

    let write = |folder: &Path, path: &str, text: &str| {
        std::fs::write(folder.join(path), text).unwrap();
    };
    w.round("t1", &["again.ts", "back.ts", "once.ts"], |folder| {
        write(folder, "again.ts", CHANGED);
        write(folder, "back.ts", CHANGED);
        write(folder, "once.ts", CHANGED);
    })
    .await;
    w.restarted().await;
    let twice = "export const title = 'Every order'\n";
    w.round("t2", &["again.ts", "back.ts"], |folder| {
        write(folder, "again.ts", twice);
        write(folder, "back.ts", APP);
    })
    .await;
    w.round("t3", &["gone.ts", "old.ts", "new.ts"], |folder| {
        std::fs::remove_file(folder.join("gone.ts")).unwrap();
        std::fs::rename(folder.join("old.ts"), folder.join("new.ts")).unwrap();
    })
    .await;

    let whole = ["again.ts", "gone.ts", "new.ts", "old.ts", "once.ts"];
    let changes = w.changes().await;
    let card = changes.last().unwrap().card.as_ref().unwrap();
    assert_eq!(card["paths"], serde_json::json!(whole));
    assert_eq!(card["gone"], serde_json::json!(["gone.ts", "old.ts"]));
    let work = w.work().await.unwrap();
    let works = w.core.workspaces();
    let review = works.changes(&work.id).await.unwrap();
    let named = review.files.iter().map(|one| one.file.path.as_str());
    assert_eq!(Vec::from_iter(named), whole);
    let prepared = works
        .prepare(&w.project, std::slice::from_ref(&work.id))
        .await;
    let Preparing::Ready { prepared } = prepared.unwrap() else {
        panic!("nothing is in the way");
    };
    let named = prepared.files.iter().map(|file| file.path.as_str());
    assert_eq!(Vec::from_iter(named), whole);

    w.taken_in(&work).await;
    assert_eq!(w.read("again.ts"), twice);
    assert_eq!(w.read("once.ts"), CHANGED);
    assert_eq!(w.read("new.ts"), old);
    assert_eq!(
        (w.read("back.ts"), w.read("kept.ts")),
        (APP.into(), APP.into())
    );
    assert!(!w.dir.join("gone.ts").exists() && !w.dir.join("old.ts").exists());
    w.close().await;
}

/// Git for Windows is set up to write `\r\n` by itself.
#[tokio::test]
async fn a_taken_change_keeps_each_files_own_line_ends() {
    let w = world().await;
    let windows = "one\r\ntwo\r\nthree\r\n";
    w.committed(&[("unix.txt", "one\ntwo\nthree\n"), ("windows.txt", windows)]);
    w.git(&["config", "core.autocrlf", "true"]);
    w.round("t1", &["unix.txt", "windows.txt"], |folder| {
        for path in ["unix.txt", "windows.txt"] {
            let text = std::fs::read_to_string(folder.join(path)).unwrap();
            std::fs::write(folder.join(path), text.replace("two", "2")).unwrap();
        }
    })
    .await;
    let work = w.work().await.unwrap();
    w.taken_in(&work).await;
    assert_eq!(w.read("unix.txt"), "one\n2\nthree\n");
    assert_eq!(w.read("windows.txt"), "one\r\n2\r\nthree\r\n");
    w.close().await;
}

/// A command its agent left running goes on after the turn: nothing would put what it wrote
/// before the person.
#[tokio::test]
async fn a_note_between_turns_opens_no_copy() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    let op = w.running("t1").await;
    w.settle(&op).await;
    let by = ChangeNoter::Planner(w.thread.clone());
    let turns = w.core.turns();
    let noted = turns.note_change(by, vec!["src/app.ts".into()], "late".into());
    assert!(noted.await.is_err());
    assert!(w.work().await.is_none() && w.changes().await.is_empty());
    w.close().await;
}

#[tokio::test]
async fn a_file_with_changes_that_are_not_committed_is_asked_about_before_anything_is_written() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    w.person_wrote("src/app.ts").await;
    let op = w.running("t1").await;
    let answer = w.note(&["src/app.ts"], "the title").await;
    assert!(!answer.noted && answer.folder.is_none());
    assert!(answer.wait.unwrap().contains("src/app.ts"));
    // An agent that asks again is not another question.
    w.note(&["src/app.ts"], "the title").await;
    w.settle(&op).await;
    assert!(
        w.work().await.is_none(),
        "no copy is made before the answer"
    );
    assert!(w.changes().await.is_empty());
    let questions = w.questions().await;
    let [question] = questions.as_slice() else {
        panic!("one question: {questions:?}");
    };
    let asked = &question.card.as_ref().unwrap()["permission"];
    assert_eq!(asked["paths"], serde_json::json!(["src/app.ts"]));
    assert_eq!(
        asked["why"],
        serde_json::json!({ "kind": "unsaved", "files": ["src/app.ts"] })
    );
    w.close().await;
}

/// The one press: it holds for the file it named and for the turn that hears of it.
#[tokio::test]
async fn a_permission_for_this_once_ends_with_the_turn_that_used_it() {
    let w = world().await;
    std::fs::write(w.dir.join("notes.txt"), "one\n").unwrap();
    let op = w.running("t1").await;
    let answer = w.note(&["notes.txt"], "a line more").await;
    assert!(answer.wait.is_some(), "there is no copy without Git");
    w.settle(&op).await;

    let turns = w.core.turns();
    let open = turns.open_questions().await.unwrap();
    std::fs::write(w.dir.join("stay"), "").unwrap();
    turns
        .answer("a1".into(), &w.thread, &open[0].id, 0)
        .await
        .unwrap();
    assert_eq!(w.permissions().await, 1);
    let op = turns.operations(&w.thread).await.unwrap()[0].id.clone();
    w.ended(&op).await;
    assert_eq!(
        w.permissions().await,
        0,
        "the turn is over, and so is the permission"
    );
    let mode = w.mode().await;
    assert_eq!(mode.from, SetFor::Default, "the choice went with it");
    assert_eq!((mode.mode, mode.stricter_because), (Mode::Isolated, None));
    w.close().await;
}

#[tokio::test]
async fn a_no_leaves_the_persons_files_closed() {
    let w = world().await;
    std::fs::write(w.dir.join("notes.txt"), "one\n").unwrap();
    let op = w.running("t1").await;
    w.note(&["notes.txt"], "a line more").await;
    w.settle(&op).await;
    w.answer_once(1).await;
    assert_eq!(w.permissions().await, 0);
    assert!(!w.note(&["notes.txt"], "a line more").await.noted);
    w.close().await;
}

#[tokio::test]
async fn a_permission_the_person_took_back_before_the_turn_ended_is_said_on_the_card() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP), ("src/list.ts", APP)]);
    let grant = w.in_my_files().await;
    std::fs::write(w.dir.join("stay"), "").unwrap();
    let op = w.send("t1", "edits src/app.ts").await;
    let answer = w.note(&["src/app.ts"], "the title").await;
    assert!(answer.noted && answer.folder.is_none(), "{answer:?}");
    w.until(|| w.read("src/app.ts") != APP).await;
    let works = w.core.workspaces();
    works.withdraw("w1".into(), &grant.id).await.unwrap();
    let apart = w.note(&["src/list.ts"], "the list").await;
    assert!(apart.folder.is_some(), "the next file is written apart");
    std::fs::remove_file(w.dir.join("stay")).unwrap();
    w.ended(&op).await;
    let changes = w.changes().await;
    let card = changes[0].card.as_ref().unwrap();
    assert_eq!(card["paths"], serde_json::json!(["src/app.ts"]));
    assert_eq!(card["permission_over"], true);
    w.close().await;
}

#[tokio::test]
async fn two_conversations_that_change_one_file_have_a_copy_each() {
    let mut w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    let first = w.changes_apart("t1", "src/app.ts", CHANGED).await;
    let one = w.work().await.unwrap();
    let created = Threads::create_planning_thread_for_test(
        &w.storage,
        &ctx("c3", "thread.create"),
        &w.project,
        "Other",
        policy::CLAUDE_CODE,
        None,
    )
    .await;
    w.thread = created.unwrap().id;
    let other = "export const title = 'My orders'\n";
    let second = w.changes_apart("t2", "src/app.ts", other).await;
    assert_ne!(first, second);
    let two = w.work().await.unwrap();
    w.taken_in(&one).await;
    assert_eq!(w.read("src/app.ts"), CHANGED);
    let works = w.core.workspaces();
    let prepared = works
        .prepare(&w.project, std::slice::from_ref(&two.id))
        .await
        .unwrap();
    let Preparing::Conflict { files, .. } = prepared else {
        panic!("both changed the same line: {prepared:?}");
    };
    assert_eq!(files, ["src/app.ts"]);
    assert_eq!(w.read("src/app.ts"), CHANGED);
    w.close().await;
}

/// The project takes results in by itself, and its rules allow nothing: the change waits, and
/// says which of them holds it.
#[tokio::test]
async fn a_change_waits_with_the_rule_where_the_projects_rules_allow_nothing() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    w.takes_in_by_itself().await;
    let works = w.core.workspaces();
    w.changes_apart("t1", "src/app.ts", CHANGED).await;
    let work = w.work().await.unwrap();
    assert!(
        work.reason.is_some(),
        "it says which rule holds it: {work:?}"
    );
    let rule = PolicyRule::NoPolicy;
    assert_eq!(work.reason, Some(Held::Policy { rule }));

    let unfinished = Policy {
        max_files: Some(3),
        max_lines: None,
        sensitive: Vec::new(),
        allow_new_dependencies: false,
    };
    let set = works.set_policy("p1".into(), &w.project, Some(unfinished));
    set.await.unwrap();
    let text = "export const title = 'Every order'\n";
    w.changes_apart("t2", "src/app.ts", text).await;
    let missing = "max_lines".into();
    let rule = PolicyRule::Incomplete { missing };
    let work = w.work().await.unwrap();
    assert_eq!(work.reason, Some(Held::Policy { rule }));

    // Written by a later version of Shadows.
    let written = w.storage.write_txn(|conn| {
        Box::pin(async move {
            sqlx::query("UPDATE work_project SET policy_json = '{\"new\":1}'")
                .execute(&mut *conn)
                .await?;
            Ok(())
        })
    });
    written.await.unwrap();
    w.changes_apart("t3", "src/app.ts", CHANGED).await;
    let rule = PolicyRule::Unreadable;
    let work = w.work().await.unwrap();
    assert_eq!(work.reason, Some(Held::Policy { rule }));
    assert_eq!(w.read("src/app.ts"), APP);
    w.close().await;
}

/// The widest rules a person can write admit this file and its size. Nothing checked it, so it
/// still waits for them.
#[tokio::test]
async fn a_change_nothing_checked_waits_whatever_the_projects_rules_allow() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    w.takes_in_by_itself().await;
    let widest = Policy {
        max_files: Some(u32::MAX),
        max_lines: Some(u32::MAX),
        sensitive: Vec::new(),
        allow_new_dependencies: true,
    };
    let works = w.core.workspaces();
    let set = works.set_policy("p1".into(), &w.project, Some(widest));
    set.await.unwrap();
    assert_eq!(w.mode().await.mode, Mode::Autonomous);
    w.changes_apart("t1", "src/app.ts", CHANGED).await;
    let work = w.work().await.unwrap();
    assert_eq!(work.state, WorkspaceState::Ready);
    assert_eq!(work.reason, Some(Held::NoChecks));
    assert_eq!(w.read("src/app.ts"), APP);
    w.close().await;
}

/// The person had chosen their own files for this conversation: where a change goes to a copy
/// all the same, its card says why.
#[tokio::test]
async fn a_change_says_why_it_is_apart_where_the_person_had_chosen_their_files() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP), ("list.md", "- one\n")]);
    w.takes_in_by_itself().await;
    let works = w.core.workspaces();
    let request = DirectRequest {
        project_id: w.project.clone(),
        owner: w.owner(),
        agent: "Planner".into(),
        paths: vec!["*.md".into()],
        ends_at: None,
    };
    let grant = works.grant_direct("g1".into(), request).await.unwrap();
    let why = async || {
        let changes = w.changes().await;
        let card = changes.last().unwrap().card.as_ref().unwrap();
        assert!(card["own"]["result"].is_string(), "{card}");
        card["own"]["apart"].clone()
    };
    w.changes_apart("t1", "src/app.ts", CHANGED).await;
    assert_eq!(why().await, "other_files");
    works.withdraw("w1".into(), &grant.id).await.unwrap();
    w.changes_apart("t2", "list.md", "- two\n").await;
    assert_eq!(why().await, "permission_ended");
    let work = w.work().await.unwrap();
    let rule = PolicyRule::NoPolicy;
    assert_eq!(work.reason, Some(Held::Policy { rule }));
    assert_eq!(w.read("list.md"), "- one\n");
    w.close().await;
}

/// The daemon stopped in the middle of the turn.
#[tokio::test]
async fn a_change_the_agent_had_written_when_shadows_stopped_is_put_before_the_person() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    let op = w.running("t1").await;
    let folder = w.note(&["src/app.ts"], "the title").await.folder.unwrap();
    std::fs::write(Path::new(&folder).join("src/app.ts"), CHANGED).unwrap();
    w.core
        .turns()
        .settle_interrupted(std::slice::from_ref(&op))
        .await;
    let changes = w.changes().await;
    let card = changes.last().unwrap().card.as_ref().unwrap();
    assert_eq!(card["paths"], serde_json::json!(["src/app.ts"]));
    let work = w.work().await.unwrap();
    assert_eq!(card["own"]["result"], work.result.clone().unwrap());
    w.settle(&op).await;
    assert_eq!(w.changes().await.len(), 2, "it is put there once");
    w.close().await;
}

#[tokio::test]
async fn a_note_that_nothing_followed_leaves_no_copy_behind() {
    let w = world().await;
    w.committed(&[("src/app.ts", APP)]);
    let op = w.running("t1").await;
    let folder = w.note(&["src/app.ts"], "the title").await.folder.unwrap();
    w.settle(&op).await;
    assert!(!Path::new(&folder).exists());
    let works = w.core.workspaces().waiting().await.unwrap();
    assert!(works.is_empty(), "{works:?}");
    w.close().await;
}
