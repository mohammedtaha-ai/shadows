//! Finding a message by the words a person remembers of it.
use core_db::{Actor, CommandContext, Storage};
use core_projects::{ProjectDirectory, ProjectId, Projects};
use core_threads::{NewThreadEntry, Said, SaidBy, SaidHit, ThreadEntryKind, ThreadId, Threads};
use std::sync::Arc;

struct Talks {
    _tmp: tempfile::TempDir,
    storage: Arc<Storage>,
    threads: Threads,
    project: ProjectId,
}

fn ctx(id: &str) -> CommandContext {
    CommandContext::user(id.into(), "test", serde_json::json!({ "id": id }))
}

impl Talks {
    async fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Arc::new(Storage::open(&tmp.path().join("s.sqlite3")).await.unwrap());
        let projects = Projects::new(storage.clone());
        let dir = ProjectDirectory::resolve(tmp.path()).unwrap();
        let modes = shadows_agent::policy::default_modes();
        let project = projects
            .create_for_test(&ctx("p"), "demo", "Demo", &dir, &modes)
            .await
            .unwrap();
        Self {
            _tmp: tmp,
            threads: Threads::new(storage.clone(), projects),
            storage,
            project: project.id,
        }
    }

    async fn talk(&self, title: &str) -> ThreadId {
        let id = format!("talk {title}");
        let threads = &self.threads;
        let made = threads.create(id, &self.project, title, None, None).await;
        made.unwrap().id
    }

    async fn write(&self, thread: &ThreadId, kind: ThreadEntryKind, author: Actor, body: &str) {
        let entry = NewThreadEntry {
            kind,
            author,
            body,
            refs: &[],
            card: None,
            operation_id: None,
        };
        Threads::append_thread_entry_for_test(&self.storage, thread, entry)
            .await
            .unwrap();
    }

    async fn person(&self, thread: &ThreadId, body: &str) {
        let person = Actor::user("local");
        self.write(thread, ThreadEntryKind::UserMessage, person, body)
            .await;
    }

    async fn set(&self, sql: &'static str, id: &str) {
        let id = id.to_owned();
        self.storage
            .write_txn_as(move |conn| {
                Box::pin(async move {
                    sqlx::query(sql).bind(id).execute(conn).await?;
                    Ok::<_, core_db::StorageError>(())
                })
            })
            .await
            .unwrap();
    }

    async fn said(&self, words: &str) -> Said {
        self.threads.said(words, None).await.unwrap()
    }
}

/// The marked words of a hit, read as a page reads them.
fn marked(hit: &SaidHit) -> Vec<String> {
    let units: Vec<u16> = hit.excerpt.encode_utf16().collect();
    let words = hit.marks.iter().map(|mark| {
        let start = mark.start as usize;
        String::from_utf16(&units[start..start + mark.length as usize]).unwrap()
    });
    words.collect()
}

#[tokio::test]
async fn a_message_is_found_by_its_words_and_shown_as_it_was_written() {
    let t = Talks::new().await;
    let talk = t.talk("البلدية").await;
    let long = "كلام قبل ذلك ".repeat(40);
    t.person(
        &talk,
        &format!("{long}🙂 نحتاج إلى خِطّة الأرشفة قبل يناير {long}"),
    )
    .await;
    let agent = Actor::system();
    let reply = "The ARCHIVE keeps ten years.";
    t.write(&talk, ThreadEntryKind::AgentMessage, agent, reply)
        .await;

    let said = t.said("ارشفه خطة").await;
    assert_eq!(said.hits.len(), 1);
    assert_eq!(said.next, None);
    let hit = &said.hits[0];
    assert_eq!((hit.ordinal, hit.by), (1, SaidBy::Person));
    assert_eq!(hit.title, "البلدية");
    assert!(hit.excerpt.contains("🙂 نحتاج إلى خِطّة الأرشفة قبل يناير"));
    assert!(hit.excerpt.chars().count() < 180);
    assert_eq!(marked(hit), ["خِطّة", "أرشفة"]);

    let said = t.said("ten archive").await;
    assert_eq!((said.hits[0].ordinal, said.hits[0].by), (2, SaidBy::Agent));
    assert_eq!(marked(&said.hits[0]), ["ARCHIVE", "ten"]);
    assert!(t.said("archive never").await.hits.is_empty());
}

#[tokio::test]
async fn only_messages_of_conversations_that_can_be_opened_are_found() {
    let t = Talks::new().await;
    let kept = t.talk("Kept").await;
    t.person(&kept, "the password is on paper").await;
    for (kind, author) in [
        (ThreadEntryKind::ToolCall, Actor::system()),
        (ThreadEntryKind::PermissionRefused, Actor::system()),
        (ThreadEntryKind::UserMessage, Actor::system()),
    ] {
        t.write(&kept, kind, author, "password").await;
    }
    for (title, sql) in [
        (
            "Deleted",
            "UPDATE planning_thread SET removed_at = 'now' WHERE id = ?",
        ),
        (
            "Member",
            "UPDATE planning_thread SET hidden = 1 WHERE id = ?",
        ),
        (
            "Executor",
            "UPDATE planning_thread SET kind = 'executor' WHERE id = ?",
        ),
    ] {
        let talk = t.talk(title).await;
        t.person(&talk, "password").await;
        t.set(sql, talk.as_str()).await;
    }
    let found = t.said("password").await.hits;
    let found: Vec<_> = found.iter().map(|hit| (&*hit.title, hit.ordinal)).collect();
    assert_eq!(found, [("Kept", 1)]);

    let sql = "UPDATE project SET removed_at = 'now' WHERE id = ?";
    t.set(sql, t.project.as_str()).await;
    assert!(t.said("password").await.hits.is_empty());
}

#[tokio::test]
async fn a_fork_repeats_nothing_its_source_still_says() {
    let t = Talks::new().await;
    let source = t.talk("Source").await;
    t.person(&source, "the invoice is late").await;
    t.threads
        .record_harness_session(&source, "session")
        .await
        .unwrap();
    let at = t.threads.entries(&source).await.unwrap()[0].id.clone();
    let from = source.clone();
    let fork = t.storage.write_txn_as(move |conn| {
        Box::pin(async move {
            Threads::fork_in(conn, &ctx("fork"), &from, &at, true, &Storage::now()).await
        })
    });
    let fork = fork.await.unwrap().id;
    t.person(&fork, "the invoice came").await;

    let found = async || {
        let hits = t.said("invoice").await.hits;
        let hits = hits.into_iter().map(|hit| (hit.thread_id, hit.ordinal));
        hits.collect::<Vec<_>>()
    };
    assert_eq!(found().await, [(fork.clone(), 2), (source.clone(), 1)]);
    let removed = "UPDATE planning_thread SET removed_at = 'now' WHERE id = ?";
    t.set(removed, source.as_str()).await;
    assert_eq!(found().await, [(fork.clone(), 2), (fork, 1)]);
}

/// Twenty-five talks, each with five messages that hold the word: three of each are told.
#[tokio::test]
async fn the_answer_is_bounded_and_going_on_from_it_misses_and_repeats_nothing() {
    let t = Talks::new().await;
    for n in 0..25 {
        let talk = t.talk(&format!("Talk {n}")).await;
        for _ in 0..5 {
            t.person(&talk, "invoice").await;
        }
    }
    // Two talks last written in at one moment are still told apart.
    let same = "UPDATE thread_entry SET created_at = '2026-01-01T00:00:00Z' WHERE body = ?";
    t.set(same, "invoice").await;

    let (mut found, mut from) = (Vec::new(), None);
    loop {
        let said = t.threads.said("invoice", from.as_deref()).await.unwrap();
        assert!(said.hits.len() <= 20);
        found.extend(said.hits.into_iter().map(|hit| (hit.title, hit.ordinal)));
        from = said.next;
        if from.is_none() {
            break;
        }
    }
    assert_eq!(found.len(), 75);
    let first: Vec<_> = found[..4].iter().map(|(_, ordinal)| *ordinal).collect();
    assert_eq!(first, [5, 4, 3, 5]);
    found.sort_unstable();
    found.dedup();
    assert_eq!(found.len(), 75);
    assert!(t.threads.said(" a ", None).await.is_err());
}
