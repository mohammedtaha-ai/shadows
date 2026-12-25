//! The permissions that are not asked about again: listed where they hold, and taken back.
use super::permissions::{close, ended, waiting};
use super::*;
use core_projects::Projects;
use shadows_core::{PermissionScope, StandingPermission, Withdraw};

const LOCAL: &str = ".claude/settings.local.json";

async fn listed(w: &World) -> Vec<StandingPermission> {
    let list = w.core.harness().standing_permissions().await.unwrap();
    assert!(list.unread.is_empty(), "{:?}", list.unread);
    list.permissions
}

async fn withdraw(w: &World, command: &str, id: &str) -> Result<(), CoreError> {
    let withdrawn = w.core.harness().withdraw_permission(command.into(), id);
    Ok(withdrawn.await?)
}

fn allow(folder: &std::path::Path, rules: Value) {
    std::fs::create_dir_all(folder.join(".claude")).unwrap();
    let text = json!({"permissions": {"allow": rules}}).to_string();
    std::fs::write(folder.join(LOCAL), text).unwrap();
}

#[tokio::test]
async fn an_answer_for_the_session_is_listed_and_ends_with_the_next_message() {
    let w = world().await;
    let mut turn = request("fake-large", "high");
    turn.prompt = "ask-for-session".into();
    let op = w.core.turns().send(w.thread.clone(), turn).await.unwrap();
    let answer = async |command: &str, option: &str| {
        let asked = waiting(&w, 1).await.remove(0);
        w.core
            .harness()
            .answer_permission(command.into(), &w.thread, &asked.request_id, option)
            .await
            .unwrap();
    };
    answer("for-the-session", "allow-with-updates").await;
    waiting(&w, 1).await;

    let list = listed(&w).await;
    let [held] = &list[..] else {
        panic!("{list:?}")
    };
    assert_eq!(held.scope, PermissionScope::Session);
    assert_eq!(held.thread_id.as_ref(), Some(&w.thread));
    assert_eq!(held.agent.as_deref(), Some("aylul"));
    assert_eq!(held.text, "Yes, during this session");
    assert_eq!(held.asked.as_deref(), Some("Run echo probe"));
    assert_eq!(held.withdraw, Withdraw::Here);

    withdraw(&w, "take-back", &held.id).await.unwrap();
    withdraw(&w, "take-back", &held.id).await.unwrap();
    // The turn that runs still has it, and the list says so.
    assert_eq!(listed(&w).await[0].withdraw, Withdraw::Ending);
    answer("once", "allow_once").await;
    ended(&w, &op).await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while !listed(&w).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    let spawned = w.sessions.spawn_count();
    w.sessions.open(&w.thread).await.unwrap();
    assert_eq!(w.sessions.spawn_count(), spawned + 1);
    close(&w).await;
}

#[tokio::test]
async fn what_a_folder_allows_for_good_is_listed_with_its_owner_and_taken_out() {
    let w = world().await;
    w.sessions.open(&w.thread).await.unwrap();
    allow(&w.home, json!(["Bash(npm test:*)", "WebSearch"]));
    let folder = w._tmp.path().join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let project = w.core.projects();
    let project = project
        .create("create".into(), "demo", "Demo", folder.to_str().unwrap())
        .await
        .unwrap();
    // What is there before the first session is the repository's; the rest is the person's.
    Projects::repository_settings_for_session(&w.storage, &project.id, &folder)
        .await
        .unwrap();
    allow(&folder, json!(["Bash(git push:*)"]));

    let list = listed(&w).await;
    let of = |text: &str| list.iter().find(|one| one.text == text).unwrap();
    assert_eq!(list.len(), 3, "{list:?}");
    assert_eq!(of("WebSearch").scope, PermissionScope::Agent);
    assert_eq!(of("WebSearch").agent.as_deref(), Some("aylul"));
    assert_eq!(of("Bash(git push:*)").scope, PermissionScope::Project);
    assert_eq!(
        of("Bash(git push:*)").project_id.as_ref(),
        Some(&project.id)
    );
    assert!(list.iter().all(|one| one.since.is_some()));

    let search = of("WebSearch").id.clone();
    withdraw(&w, "agent", &search).await.unwrap();
    withdraw(&w, "project", &of("Bash(git push:*)").id)
        .await
        .unwrap();
    let left: Vec<_> = listed(&w).await.into_iter().map(|one| one.text).collect();
    assert_eq!(left, ["Bash(npm test:*)"]);
    let missing = withdraw(&w, "again", &search).await;
    assert!(
        matches!(missing, Err(CoreError::PermissionNotFound)),
        "{missing:?}"
    );
    close(&w).await;
}
