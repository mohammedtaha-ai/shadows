//! A new attempt carries on with the files an ended attempt left.
use super::*;

async fn leftover(f: &Fixture, state: &str) {
    let first = f.start("first", 3).await.unwrap();
    f.core.runs().stop(&first.id).await.unwrap();
    if state == "interrupted" {
        sqlx::query("UPDATE run_attempts SET state='interrupted' WHERE id=?")
            .bind(first.id.as_str())
            .execute(f.storage.reader())
            .await
            .unwrap();
    }
    std::fs::create_dir_all(f.root.join("backend/app")).unwrap();
    std::fs::write(f.root.join("backend/app/a.php"), "unfinished\n").unwrap();
}

async fn continued(state: &str) {
    let f = fixture().await;
    leftover(&f, state).await;
    let next = f.start("next", 3).await.unwrap();
    let entries = f.core.threads().entries(&next.thread_id).await.unwrap();
    assert!(
        entries.iter().any(|entry| {
            entry.kind == ThreadEntryKind::UserMessage && entry.body.contains("backend/app/a.php")
        }),
        "{entries:?}"
    );
    // The turn ends at once. Nothing shows who wrote the file, so it stays and is named.
    super::saved_work::freed(&f, &next.id).await;
    let saved = f.state_of(&next).await.saved.unwrap();
    assert_eq!(saved.files[0].path, "backend/app/a.php");
    assert_eq!(saved.files[0].state, core_runs::SavedState::Unproven);
    let text = std::fs::read_to_string(f.root.join("backend/app/a.php")).unwrap();
    assert_eq!(text, "unfinished\n");
    f.finish().await;
}

#[tokio::test]
async fn a_start_after_a_stopped_attempt_continues_from_its_files() {
    continued("stopped").await;
}

#[tokio::test]
async fn a_start_after_an_interrupted_attempt_continues_from_its_files() {
    continued("interrupted").await;
}

#[tokio::test]
async fn the_task_read_allows_a_start_over_leftovers() {
    let f = fixture().await;
    leftover(&f, "stopped").await;
    assert!(
        f.core
            .runs()
            .task(&f.workflow, 1, 3)
            .await
            .unwrap()
            .start
            .allowed
    );
    f.finish().await;
}

#[tokio::test]
async fn dirty_files_without_an_ended_attempt_still_refuse_start() {
    let f = fixture().await;
    std::fs::create_dir_all(f.root.join("backend/app")).unwrap();
    std::fs::write(f.root.join("backend/app/a.php"), "personal\n").unwrap();
    assert!(matches!(
        f.start("dirty", 3).await,
        Err(RunsError::DirtyScope { .. })
    ));
    let thread = f.executor_thread(3).await;
    f.chain_attempt(&thread, 3, 1, "committed", None, true)
        .await;
    f.core
        .runs()
        .mark_done("done".into(), &f.workflow, 1, 3, true, None)
        .await
        .unwrap();
    assert!(matches!(
        f.start("dirty-after-commit", 3).await,
        Err(RunsError::DirtyScope { .. })
    ));
    f.finish().await;
}

#[tokio::test]
async fn a_program_the_folders_git_settings_name_waits_for_the_person_before_a_start() {
    let f = fixture().await;
    let trace = f.root.join(".git/trace.txt");
    let at = trace.display().to_string().replace('\\', "/");
    let run = format!("sh -c 'echo ran >> \"{at}\"; cat'");
    git(&f.root, &["config", "filter.x.clean", &run]);
    std::fs::write(f.root.join(".git/info/attributes"), "* filter=x\n").unwrap();
    // Git compares this one's content, through the filter.
    std::fs::write(f.root.join("README.md"), "mine\n").unwrap();

    let refused = f.start("waits", 3).await.unwrap_err();
    assert_eq!(refused.code(), "git_programs_waiting", "{refused}");
    let task = f.core.runs().task(&f.workflow, 1, 3).await.unwrap();
    assert!(!task.start.allowed);
    assert!(!trace.exists());

    let projects = f.core.projects();
    let found = projects.repository_settings(&f.project).await.unwrap();
    let digest = found.git.digest;
    assert!(digest.is_some());
    let yes = projects.accept_repository_settings("yes".into(), &f.project, digest);
    yes.await.unwrap();
    f.start("starts", 3).await.unwrap();
    assert!(trace.exists());
    f.finish().await;
}
