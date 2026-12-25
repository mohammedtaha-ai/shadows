//! What a stopped task taught its project: told to the next draft there and nowhere else, the
//! person's to correct and to remove, and kept without a secret. No agent runs: the attempts are
//! rows on one executor thread, their commits are real.
use super::*;
use core_runs::Lesson;
use shadows_core::{Grant, ProjectId};

const FILE: &str = "backend/app/a.php";
/// Written in two pieces, so that no scanner takes this file for a leak.
const TOKEN: &str = concat!("ghp_", "0123456789abcdefghijklmnopqrstuvwxyz");
const SAVED: &str = "synthetic-order-key";

/// A chain of four attempts at T3 of `version`, whose fourth waits for the Planner, and the fourth
/// addition, which stops the task.
async fn stopped(f: &Fixture, (workflow, version): (&WorkflowId, i64), asked: &str) {
    let first: i64 = sqlx::query_scalar("SELECT count(*) FROM run_attempts WHERE workflow_id = ?")
        .bind(workflow.as_str())
        .fetch_one(f.storage.reader())
        .await
        .unwrap();
    let thread = f.executor_thread(3).await;
    let commit = git(&f.root, &["rev-parse", "HEAD"]).trim().to_string();
    for number in 1..=4 {
        let id = format!("{}-{}", workflow.as_str(), first + number);
        let more = (number > 1).then(|| format!("{asked} ({number})"));
        sqlx::query(
            "INSERT INTO run_attempts
               (id, project_id, workflow_id, version, task, number, thread_id, model, state,
                commit_sha, report, writes_json, started_at, ended_at, released_at, command_id,
                fingerprint, addition, origin)
             VALUES (?1, ?2, ?3, ?4, 3, ?5, ?6, 'fake-large', 'committed', ?7, ?8,
                     '[\"backend/app/**\"]', '2026-10-05T00:00:00Z', '2026-10-05T00:01:00Z',
                     ?9, ?1, 'f', ?10, ?11)",
        )
        .bind(&id)
        .bind(f.project.as_str())
        .bind(workflow.as_str())
        .bind(version)
        .bind(first + number)
        .bind(thread.as_str())
        .bind(&commit)
        .bind(format!("Report {number}: {asked}"))
        .bind((number < 4).then_some("2026-10-05T00:01:00Z"))
        .bind(&more)
        .bind(if more.is_some() { "planner" } else { "start" })
        .execute(f.storage.reader())
        .await
        .unwrap();
    }
    let grant = planner_grant(f).await;
    let refused = (f.core.runs())
        .amend(&grant, workflow, 3, "once more".into())
        .await;
    assert!(
        matches!(refused, Err(RunsError::AdditionsSpent { task: 3 })),
        "{refused:?}"
    );
}

/// T3 of version 1 stopped over a file it committed, with the Planner's account of it.
async fn learned() -> Fixture {
    let f = fixture().await;
    f.put(FILE, "one\n");
    f.commit(&[FILE], "build");
    stopped(&f, (&f.workflow, 1), "add the index").await;
    explain(&f, "T3 needs an index on orders.").await.unwrap();
    f
}

async fn explain(f: &Fixture, said: &str) -> Result<core_runs::TaskLesson, RunsError> {
    let grant = planner_grant(f).await;
    let stopped_by = "The list was slow.".to_string();
    let runs = f.core.runs();
    runs.write_lesson(&grant, &f.workflow, 3, stopped_by, said.into())
        .await
}

/// An agent of `project` alone.
async fn agent(f: &Fixture, project: &ProjectId) -> Grant {
    let grants = f.core.grants();
    let name = format!("agent-{}", project.as_str());
    let issued = grants.issue_external(name, None, vec![project.clone()]);
    let connection = issued.await.unwrap().connection.id;
    let grant = grants.external_project(&connection, project).await;
    grant.unwrap()
}

/// What the answer that starts a new draft tells `grant` of its project.
async fn told(f: &Fixture, grant: &Grant, command: &str) -> Value {
    let opened = opened(f, grant, command, &format!("Next {command}")).await;
    opened["memory"].clone()
}

/// The answer that starts a new draft with `title`.
async fn opened(f: &Fixture, grant: &Grant, command: &str, title: &str) -> Value {
    let args = shadows_core::DraftStart {
        title: Some(title.into()),
        goal: Some("A usable result".into()),
        plan_id: None,
        reason: None,
        command_id: Some(command.into()),
        parts: vec![],
        outcomes: vec![],
    };
    let opened = f.core.project_state().start_draft(grant, args).await;
    let opened = serde_json::to_value(opened.unwrap()).unwrap();
    assert!(opened["workflow_id"].is_string(), "{opened}");
    opened
}

async fn lessons(f: &Fixture) -> Vec<Lesson> {
    f.core.runs().lessons(&f.project).await.unwrap()
}

#[tokio::test]
async fn a_lesson_opens_the_next_draft_until_the_person_removes_it() {
    let f = learned().await;
    let grant = agent(&f, &f.project).await;
    let memory = told(&f, &grant, "d1").await;
    let about = memory["about"].as_str().unwrap();
    assert!(about.contains("history") && about.contains("not rules"));
    let note = &memory["lessons"][0];
    assert_eq!(note["from"], "plan \"Web\" v1, T3 \"Task 3\"");
    assert_eq!(note["note"], "T3 needs an index on orders.");
    assert_eq!(note["written_by"], "planner");
    assert_eq!(note["days_ago"], 0);
    assert_eq!(note["files_changed_since"], Value::Null);

    // The file it worked on moved on since, in a commit made after the lesson.
    f.put(FILE, "two\n");
    git(&f.root, &["add", "--", FILE]);
    let later = std::process::Command::new("git")
        .current_dir(&f.root)
        .args(["commit", "-q", "-m", "later"])
        .env("GIT_COMMITTER_DATE", "@4000000000 +0000")
        .output();
    assert!(later.unwrap().status.success());
    let memory = told(&f, &grant, "d2").await;
    let changed = &memory["lessons"][0]["files_changed_since"];
    assert_eq!(*changed, serde_json::json!([FILE]));

    let lesson = lessons(&f).await.remove(0);
    assert_eq!(lesson.files, [FILE]);
    assert_eq!(lesson.files_changed.as_deref(), Some(&[FILE.into()][..]));
    let runs = f.core.runs();
    let remove = || runs.remove_lesson("gone".into(), &f.project, &lesson.task_id);
    remove().await.unwrap();
    remove().await.unwrap();
    assert_eq!(told(&f, &grant, "d3").await, Value::Null);

    // Neither the same version nor the next one brings it back, and the Planner cannot either.
    stopped(&f, (&f.workflow, 1), "add the index").await;
    let again = explain(&f, "T3 needs an index on orders.").await;
    assert!(matches!(again, Err(RunsError::NoLesson { task: 3 })));
    let next = super::carried_marks::second_version(&f).await;
    stopped(&f, (&next, 2), "add the index").await;
    assert_eq!(lessons(&f).await, []);
    assert_eq!(told(&f, &grant, "d4").await, Value::Null);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM run_lessons")
        .fetch_one(f.storage.reader())
        .await
        .unwrap();
    assert_eq!(kept, 0);
    f.finish().await;
}

#[tokio::test]
async fn the_persons_words_stand_over_the_planners() {
    let f = learned().await;
    let grant = agent(&f, &f.project).await;
    let lesson = lessons(&f).await.remove(0);
    let runs = f.core.runs();
    let say = |command: &str, words: &str| {
        runs.correct_lesson(command.into(), &f.project, &lesson.task_id, words.into())
    };
    assert!(matches!(
        say("w0", "  ").await,
        Err(RunsError::LessonWords(_))
    ));
    let corrected = say("w1", " The list needs pages, not an index. ").await;
    let corrected = corrected.unwrap().corrected.unwrap();
    assert_eq!(corrected.words, "The list needs pages, not an index.");
    let other = say("w1", "Something else").await;
    assert!(matches!(other, Err(RunsError::CommandConflict)));

    explain(&f, "T3 needs two indexes.").await.unwrap();
    let next = super::carried_marks::second_version(&f).await;
    stopped(&f, (&next, 2), "add the index").await;
    let all = lessons(&f).await;
    assert_eq!(all.len(), 1, "one lesson for a task in all its versions");
    assert_eq!((all[0].version, &all[0].corrected), (2, &Some(corrected)));
    let note = &told(&f, &grant, "d1").await["lessons"][0];
    assert_eq!(note["note"], "The list needs pages, not an index.");
    assert_eq!(note["written_by"], "person");

    // Its removal holds over their words too.
    let removed = runs.remove_lesson("gone".into(), &f.project, &all[0].task_id);
    removed.await.unwrap();
    assert!(matches!(say("w2", "Back").await, Err(RunsError::NotFound)));
    f.finish().await;
}

#[tokio::test]
async fn a_lesson_never_reaches_another_project() {
    let f = learned().await;
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path().to_str().unwrap();
    let shop = (f.core.project_lifecycle())
        .create("shop".into(), "shop", "Shop", place)
        .await
        .unwrap()
        .id;
    let home = tempfile::tempdir().unwrap();
    let aylul = (f.core.projects())
        .ensure_assistant("aylul", "AYLUL", home.path())
        .await
        .unwrap()
        .id;
    let lesson = lessons(&f).await.remove(0);
    let (runs, state) = (f.core.runs(), f.core.project_state());
    let mut elsewhere = Vec::new();
    for other in [&shop, &aylul] {
        super::cross_plan::approve_roadmap(&f.storage, other.as_str(), &[]).await;
        let grant = agent(&f, other).await;
        let command = format!("draft-{}", other.as_str());
        assert_eq!(told(&f, &grant, &command).await, Value::Null);
        assert_eq!(runs.lessons(other).await.unwrap(), []);
        let removed = runs.remove_lesson(command, other, &lesson.task_id).await;
        assert!(matches!(removed, Err(RunsError::NotFound)), "{removed:?}");
        elsewhere.push(serde_json::to_string(&state.galaxy(other).await.unwrap()).unwrap());
    }
    // What AYLUL reads over all projects at once: how each stands, and what is new in it.
    elsewhere.push(serde_json::to_string(&state.standing().await.unwrap()).unwrap());
    elsewhere.push(serde_json::to_string(&state.recent(&[]).await.unwrap()).unwrap());
    for read in elsewhere {
        assert!(!read.contains("index on orders"), "{read}");
        assert!(!read.contains("The list was slow"), "{read}");
    }
    assert_eq!(lessons(&f).await.len(), 1);

    // A plan of the same title there, with a stopped task of the same number and a lesson of its
    // own: each project is told its own and nothing of its twin's.
    let shops = agent(&f, &shop).await;
    let twin = opened(&f, &shops, "twin", "Web").await;
    let twin = WorkflowId::from_literal(twin["workflow_id"].as_str().unwrap());
    let same = [task(3, "backend/app/**")];
    let (plans, once) = (f.core.plans(), command("same"));
    let edited = plans.edit_plan_for_test(&once, &Writer::Person, None, &twin, 0, &same);
    edited.await.unwrap();
    sqlx::query(
        "INSERT INTO run_lessons (attempt_id, project_id, workflow_id, version, task,
                                  record_json, created_at, updated_at)
         SELECT 'twin', ?1, ?2, 1, 3,
                replace(replace(record_json, workflow_id, ?2), 'an index on orders', 'a cart'),
                created_at, updated_at FROM run_lessons",
    )
    .bind(shop.as_str())
    .bind(twin.as_str())
    .execute(f.storage.reader())
    .await
    .unwrap();
    let mine = agent(&f, &f.project).await;
    for (grant, said) in [(&shops, "a cart"), (&mine, "an index on orders")] {
        let memory = told(&f, grant, said).await;
        let notes = memory["lessons"].as_array().unwrap();
        assert_eq!(notes.len(), 1, "{memory}");
        assert_eq!(notes[0]["from"], "plan \"Web\" v1, T3 \"Task 3\"");
        assert_eq!(notes[0]["note"], format!("T3 needs {said}."));
        assert_eq!(memory["not_shown"], 0);
    }
    f.finish().await;
}

#[tokio::test]
async fn a_new_draft_is_told_no_more_than_it_can_read() {
    let f = learned().await;
    let grant = agent(&f, &f.project).await;
    let long = "كلمة ".repeat(700);
    let design = f.core.design();
    for number in 0..14 {
        let input = shadows_core::DecisionInput {
            id: None,
            expected_version: None,
            title: format!("Decision {number}"),
            decision: format!("{long} in {FILE}"),
            rationale: "Agreed.".into(),
            source: "README.md".into(),
        };
        let proposed = design.propose_decision(&grant, format!("p{number}"), input);
        let proposed = proposed.await.unwrap();
        if number > 0 {
            let accept = format!("a{number}");
            let accepted = design.accept_decision(accept, &f.project, &proposed.id, 1);
            accepted.await.unwrap();
        }
    }
    let memory = told(&f, &grant, "d1").await;
    let decisions = memory["decisions"].as_array().unwrap();
    assert_eq!(decisions[0]["from"], "D14 v1, from: README.md");
    assert_eq!(decisions[0]["title"], "Decision 13");
    let titles: Vec<_> = decisions.iter().map(|note| &note["title"]).collect();
    assert!(!titles.contains(&&Value::from("Decision 0")), "{titles:?}");
    assert_eq!(memory["not_shown"], 13 - decisions.len());
    let whole = memory.to_string().chars().count();
    assert!((1..=9_000).contains(&whole), "{whole}");
    f.finish().await;
}

#[tokio::test]
async fn a_report_and_a_lesson_are_kept_without_secrets() {
    let f = fixture().await;
    let environment = f.core.environment();
    let saved = environment.set_secret("s".into(), &f.project, "ORDER_KEY", SAVED);
    saved.await.unwrap();
    let (_, grant) = f.begin(3).await;
    f.put(FILE, "one\n");
    let sha = f.commit(&[FILE], "build");
    let words = format!("Used {SAVED}, then {TOKEN}.");
    let kept = "Used [secret ORDER_KEY], then [hidden token].";
    let runs = f.core.runs();
    let reported = runs
        .report(
            &grant,
            &sha,
            words.clone(),
            vec![],
            Some(vec![words.clone()]),
        )
        .await
        .unwrap();
    assert_eq!(reported.report.as_deref(), Some(kept));
    assert_eq!(reported.not_verified, Some(vec![kept.to_string()]));

    stopped(&f, (&f.workflow, 1), &words).await;
    explain(&f, &words).await.unwrap();
    let lesson = lessons(&f).await.remove(0);
    // What Runs wrote: the report of the first attempt, and the lesson, which quotes the reports
    // of the four that `stopped` puts in by hand.
    let texts: Vec<String> = sqlx::query_scalar(
        "SELECT report FROM run_attempts WHERE id = ?1
         UNION ALL SELECT not_verified_json FROM run_attempts WHERE id = ?1
         UNION ALL SELECT record_json FROM run_lessons",
    )
    .bind(reported.id.as_str())
    .fetch_all(f.storage.reader())
    .await
    .unwrap();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[2].contains("Report 1: Used "), "{texts:?}");
    for text in texts {
        assert!(!text.contains(SAVED) && !text.contains(TOKEN), "{text}");
        assert!(text.contains("[secret ORDER_KEY]"), "{text}");
    }

    // The person's words are theirs: they stay as written, and an agent is told them without.
    let corrected = runs.correct_lesson("w".into(), &f.project, &lesson.task_id, words.clone());
    assert_eq!(corrected.await.unwrap().corrected.unwrap().words, words);
    let memory = told(&f, &agent(&f, &f.project).await, "d1").await;
    assert_eq!(memory["lessons"][0]["note"], kept);
    assert_eq!(
        lessons(&f).await[0].corrected.as_ref().unwrap().words,
        words
    );
    f.finish().await;
}

#[tokio::test]
async fn a_draft_is_told_the_persons_words_whole() {
    let f = learned().await;
    let grant = agent(&f, &f.project).await;
    let words = "كلمة ".repeat(400).trim().to_string();
    let task = lessons(&f).await.remove(0).task_id;
    let corrected = (f.core.runs()).correct_lesson("w".into(), &f.project, &task, words.clone());
    corrected.await.unwrap();
    let memory = told(&f, &grant, "d1").await;
    assert_eq!(memory["lessons"][0]["note"], words);
    f.finish().await;
}
