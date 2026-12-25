//! A setup script an agent wrote runs before no task until the person has run it.
use core_db::Storage;
use core_grants::{GrantId, Writer};
use core_projects::{ProjectId, Projects};
use core_secrets::{SecretKey, Secrets};
use project_environment::{
    Environment, EnvironmentContent, EnvironmentError, SetupScripts, Variable,
};
use std::sync::Arc;

struct Fixture {
    folder: tempfile::TempDir,
    environment: Environment,
    project: ProjectId,
}

async fn fixture() -> Fixture {
    let folder = tempfile::tempdir().unwrap();
    let storage = Arc::new(Storage::open(&folder.path().join("core.db")).await.unwrap());
    let root = folder.path().join("project");
    std::fs::create_dir_all(&root).unwrap();
    let projects = Projects::new(storage.clone());
    let project = projects
        .create("p".into(), "p", "P", root.to_str().unwrap())
        .await
        .unwrap()
        .id;
    let secrets = Secrets::new(storage.clone(), Some(SecretKey::from_bytes([7; 32])));
    Fixture {
        environment: Environment::new(storage, projects, secrets),
        folder,
        project,
    }
}

fn agent() -> Writer {
    Writer::External {
        grant: GrantId::from_literal("agent"),
    }
}

/// Appends `word` to `ran`, in either system's shell.
fn script(word: &str) -> EnvironmentContent {
    let script = Some(format!("echo {word}>>ran"));
    EnvironmentContent {
        setup: SetupScripts {
            linux: script.clone(),
            macos: script.clone(),
            windows: script,
        },
        ..Default::default()
    }
}

impl Fixture {
    async fn save(&self, writer: Writer, revision: i64, content: EnvironmentContent) {
        let command = format!("save-{revision}");
        self.environment
            .save(command, &self.project, &writer, revision, content)
            .await
            .unwrap();
    }

    fn ran(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.folder.path().join("project/ran"));
        let text = text.unwrap_or_default();
        text.lines().map(|line| line.trim().to_owned()).collect()
    }

    async fn waits(&self) -> bool {
        let refused = self.environment.ensure_setup(&self.project).await.is_err();
        let shown = self.environment.view(&self.project).await.unwrap();
        let waits = shown.setup_waits.is_some();
        assert_eq!(waits, refused, "the page and the Start agree");
        refused
    }

    /// The digest the page holds of the script it shows.
    async fn shown(&self) -> Option<String> {
        let view = self.environment.view(&self.project).await.unwrap();
        view.setup_waits.map(|waits| waits.digest)
    }

    async fn run(&self, read: Option<&str>) -> Result<(), EnvironmentError> {
        let environment = &self.environment;
        let run = environment.run_for_person(&self.project, "setup", false, read);
        run.await.map(|_| ())
    }
}

#[tokio::test]
async fn an_agents_setup_script_waits_for_the_person_once() {
    let f = fixture().await;
    f.save(agent(), 0, script("one")).await;
    assert!(f.waits().await);
    // Saving something else is no look at the script.
    let mut same = script("one");
    same.variables.push(Variable {
        name: "A".into(),
        value: "b".into(),
    });
    f.save(Writer::Person, 1, same).await;
    assert!(f.waits().await);
    assert_eq!(f.ran(), Vec::<String>::new());

    let read = f.shown().await;
    f.run(read.as_deref()).await.unwrap();
    assert!(!f.waits().await);
    assert!(!f.waits().await);
    assert_eq!(f.ran(), ["one"]);

    f.save(agent(), 2, script("two")).await;
    assert!(f.waits().await);
    assert_eq!(f.ran(), ["one"]);
}

#[tokio::test]
async fn the_person_allows_the_script_they_read_and_no_newer_one() {
    let f = fixture().await;
    let planner = Writer::Planner {
        thread: serde_json::from_value("talk".into()).unwrap(),
        grant: GrantId::from_literal("agent"),
    };
    f.save(planner, 0, script("one")).await;
    let view = f.environment.view(&f.project).await.unwrap();
    let waits = view.setup_waits.unwrap();
    assert_eq!(waits.conversation.as_deref(), Some("talk"));
    let read = waits.digest;

    f.save(agent(), 1, script("two")).await;
    for old in [Some(read.as_str()), None] {
        let refused = f.run(old).await;
        assert!(matches!(
            refused,
            Err(EnvironmentError::Stale { current: 2 })
        ));
    }
    assert!(f.waits().await);
    assert_eq!(f.ran(), Vec::<String>::new());
}

#[tokio::test]
async fn a_works_own_folder_is_set_up_once_whatever_ran_in_the_projects() {
    let f = fixture().await;
    let work = f.folder.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let ran = || std::fs::read_to_string(work.join("ran")).unwrap_or_default();
    f.save(Writer::Person, 0, script("one")).await;
    f.environment.ensure_setup(&f.project).await.unwrap();

    for _ in 0..2 {
        let setup = f.environment.ensure_setup_in(&f.project, &work);
        setup.await.unwrap();
    }
    assert_eq!(ran().lines().count(), 1, "{}", ran());
    assert_eq!(f.ran(), ["one"], "the project's folder was left alone");
    let shown = f.environment.runs(&f.project);
    assert_eq!(shown.len(), 1, "{shown:?}");

    f.save(Writer::Person, 1, script("two")).await;
    let setup = f.environment.ensure_setup_in(&f.project, &work);
    setup.await.unwrap();
    assert_eq!(ran().lines().count(), 2, "{}", ran());

    f.save(agent(), 2, script("three")).await;
    let refused = f.environment.ensure_setup_in(&f.project, &work).await;
    assert!(refused.is_err(), "an agent's script waits there too");
    assert_eq!(ran().lines().count(), 2, "{}", ran());
}

#[tokio::test]
async fn a_setup_script_the_person_wrote_waits_for_nobody() {
    let f = fixture().await;
    f.save(agent(), 0, script("one")).await;
    f.save(Writer::Person, 1, script("mine")).await;
    assert!(!f.waits().await);
    assert_eq!(f.ran(), ["mine"]);
    // An agent that saves the rest around it does not make it the agent's.
    f.save(agent(), 2, script("mine")).await;
    assert!(!f.waits().await);
    assert_eq!(f.ran(), ["mine"]);
}
