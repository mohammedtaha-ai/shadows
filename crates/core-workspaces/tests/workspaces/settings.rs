//! Where an agent writes, as the person set it.
use std::time::Duration;

use core_db::Storage;
use core_workspaces::{
    AgentRole, DirectRequest, Effective, Facts, Held, Judgment, Mode, ModeScope, Policy,
    PolicyRule, SavedPolicy, SetFor, Stricter, WorkspacesError,
};

use crate::support::{World, command, thread};

const EXECUTOR: Option<AgentRole> = Some(AgentRole::Executor);

impl World {
    async fn mode(&self, role: Option<AgentRole>, work: &str) -> Effective {
        let owner = thread(work);
        let mode = self
            .workspaces
            .mode_for(&self.project.id, role, Some((&owner, &["Codex"])));
        mode.await.unwrap()
    }

    async fn set(&self, scope: ModeScope, mode: Option<Mode>) {
        let set = self.workspaces.set_mode(command(), scope, mode);
        set.await.unwrap();
    }

    async fn sql(&self, text: &'static str) {
        let write = self.storage.write_txn(move |conn| {
            Box::pin(async move {
                sqlx::query(text).execute(conn).await?;
                Ok(())
            })
        });
        write.await.unwrap();
    }

    fn request(&self, work: &str, ends_at: Option<String>) -> DirectRequest {
        DirectRequest {
            project_id: self.project.id.clone(),
            owner: thread(work),
            agent: "Codex".into(),
            paths: vec!["src/**".into()],
            ends_at,
        }
    }
}

fn policy() -> Policy {
    Policy {
        max_files: Some(5),
        max_lines: Some(100),
        sensitive: Vec::new(),
        allow_new_dependencies: false,
    }
}

#[tokio::test]
async fn the_closest_setting_wins_and_nothing_set_is_isolated() {
    let world = World::new().await;
    let project_id = world.project.id.clone();
    let mode = world.mode(EXECUTOR, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Isolated, SetFor::Default));
    assert_eq!(mode.stricter_because, None);

    let set = world
        .workspaces
        .set_policy(command(), &project_id, Some(policy()));
    set.await.unwrap();
    world.set(ModeScope::Default, Some(Mode::Autonomous)).await;
    let mode = world.mode(EXECUTOR, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Autonomous, SetFor::Default));

    let project = ModeScope::Project {
        project_id: project_id.clone(),
    };
    world.set(project.clone(), Some(Mode::Isolated)).await;
    let mode = world.mode(EXECUTOR, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Isolated, SetFor::Project));

    let role = AgentRole::Executor;
    let scope = ModeScope::Role {
        project_id: project_id.clone(),
        role,
    };
    world.set(scope, Some(Mode::Autonomous)).await;
    let mode = world.mode(EXECUTOR, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Autonomous, SetFor::Role));
    let mode = world.mode(None, "one").await;
    assert_eq!(mode.from, SetFor::Project);

    let modes = world.workspaces.modes(&world.project.id).await.unwrap();
    assert_eq!(modes.set, Some(Mode::Isolated));
    assert_eq!(modes.in_force.from, SetFor::Project);
    let [executor] = &modes.roles[..] else {
        panic!("{modes:?}");
    };
    assert_eq!(executor.set, Some(Mode::Autonomous));
    assert_eq!(executor.in_force.from, SetFor::Role);

    let owner = thread("one");
    let scope = ModeScope::Work { project_id, owner };
    world.set(scope.clone(), Some(Mode::Isolated)).await;
    let mode = world.mode(EXECUTOR, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Isolated, SetFor::Work));
    let mode = world.mode(EXECUTOR, "two").await;
    assert_eq!(mode.from, SetFor::Role);
    // Cleared, the next wider one counts again.
    world.set(scope, None).await;
    assert_eq!(world.mode(None, "one").await.from, SetFor::Project);
}

#[tokio::test]
async fn what_cannot_be_read_counts_as_isolated_and_says_so() {
    let world = World::new().await;
    let id = &world.project.id;
    world.set(ModeScope::Default, Some(Mode::Autonomous)).await;
    let stricter = |rule| Some(Stricter::Policy { rule });
    let mode = world.mode(None, "one").await;
    assert_eq!(mode.mode, Mode::Isolated);
    assert_eq!(mode.stricter_because, stricter(PolicyRule::NoPolicy));

    let mut unfinished = policy();
    unfinished.max_files = None;
    let set = world.workspaces.set_policy(command(), id, Some(unfinished));
    set.await.unwrap();
    let missing = "max_files".to_string();
    let mode = world.mode(None, "one").await;
    let rule = PolicyRule::Incomplete { missing };
    assert_eq!(mode.stricter_because, stricter(rule));

    for text in [
        "UPDATE work_project SET policy_json = '{\"max_files\":'",
        "UPDATE work_project SET policy_json = '{\"max_files\":5,\"max_lines\":5,\"newer\":1}'",
    ] {
        world.sql(text).await;
        let saved = world.workspaces.policy(id).await.unwrap();
        assert_eq!(saved, SavedPolicy::Unreadable);
        let mode = world.mode(None, "one").await;
        assert_eq!(mode.mode, Mode::Isolated);
        assert_eq!(mode.stricter_because, stricter(PolicyRule::Unreadable));
        let judged = world.workspaces.judge(id, &Facts::default()).await;
        let rule = PolicyRule::Unreadable;
        let reason = Held::Policy { rule };
        assert_eq!(judged.unwrap(), Judgment::Waits { reason });
    }

    world.sql("UPDATE work_mode SET mode = 'yolo'").await;
    let mode = world.mode(None, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Isolated, SetFor::Default));
    assert_eq!(mode.stricter_because, Some(Stricter::UnreadableSetting));
}

#[tokio::test]
async fn direct_is_one_works_permission_and_ends_with_it() {
    let world = World::new().await;
    let service = &world.workspaces;
    let project_id = world.project.id.clone();
    for scope in [ModeScope::Default, ModeScope::Project { project_id }] {
        let refused = service.set_mode(command(), scope, Some(Mode::Direct)).await;
        assert!(matches!(refused, Err(WorkspacesError::DirectIsPerWork)));
    }
    // Written there some other way, it still gives nothing.
    world.set(ModeScope::Default, Some(Mode::Isolated)).await;
    world.sql("UPDATE work_mode SET mode = 'direct'").await;
    let mode = world.mode(None, "one").await;
    assert_eq!(mode.mode, Mode::Isolated);
    assert_eq!(mode.stricter_because, Some(Stricter::NoPermission));

    let grant_id = command();
    let request = world.request("one", None);
    let grant = service.grant_direct(grant_id.clone(), request.clone());
    let grant = grant.await.unwrap();
    let again = service.grant_direct(grant_id, request).await.unwrap();
    assert_eq!(again, grant);
    let mode = world.mode(None, "one").await;
    assert_eq!((mode.mode, mode.from), (Mode::Direct, SetFor::Work));
    assert_eq!(mode.grant, Some(grant.clone()));
    assert_eq!(world.mode(None, "two").await.mode, Mode::Isolated);
    let live = service.grants(&world.project.id).await.unwrap();
    assert_eq!(live, std::slice::from_ref(&grant));

    for path in ["src/a.rs", "SRC\\deep\\b.rs", "src/x/../a.rs"] {
        assert!(grant.admits(path), "{path}");
    }
    let outside = [
        "Cargo.toml",
        "src/../Cargo.toml",
        "../src/a.rs",
        "web/src/a.rs",
        "",
    ];
    for path in outside {
        assert!(!grant.admits(path), "{path}");
    }

    let withdrawn = service.withdraw(command(), &grant.id).await.unwrap();
    assert!(withdrawn.ended_at.is_some());
    let mode = world.mode(None, "one").await;
    assert_eq!(mode.mode, Mode::Isolated);
    assert_eq!(mode.stricter_because, Some(Stricter::NoPermission));

    let request = world.request("one", None);
    service.grant_direct(command(), request).await.unwrap();
    assert_eq!(world.mode(None, "one").await.mode, Mode::Direct);
    service.work_ended(&thread("one")).await.unwrap();
    assert_eq!(world.mode(None, "one").await.mode, Mode::Isolated);
    assert!(service.grants(&world.project.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_permission_with_a_time_ends_at_it() {
    let world = World::new().await;
    let service = &world.workspaces;
    let now = time::OffsetDateTime::now_utc;
    let at = |time| Some(Storage::format_time(time));
    let past = world.request("one", at(now() - Duration::from_secs(60)));
    let refused = service.grant_direct(command(), past).await;
    assert!(matches!(refused, Err(WorkspacesError::Invalid(_))));
    let mut nowhere = world.request("one", None);
    nowhere.paths = vec!["../elsewhere".into()];
    let refused = service.grant_direct(command(), nowhere).await;
    assert!(matches!(refused, Err(WorkspacesError::Invalid(_))));

    let soon = world.request("one", at(now() + Duration::from_secs(3)));
    service.grant_direct(command(), soon).await.unwrap();
    assert_eq!(world.mode(None, "one").await.mode, Mode::Direct);
    tokio::time::sleep(Duration::from_millis(3200)).await;
    assert_eq!(world.mode(None, "one").await.mode, Mode::Isolated);
    assert!(service.grants(&world.project.id).await.unwrap().is_empty());
}
