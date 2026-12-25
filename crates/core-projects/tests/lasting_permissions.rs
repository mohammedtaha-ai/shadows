//! What the person allowed for good in a project's folder: listed with its age and taken back.
use core_db::Storage;
use core_projects::{Allows, LastingPermission, ProjectId, Projects, SettingsProblem};
use std::path::PathBuf;
use std::sync::Arc;

struct Fixture {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    storage: Arc<Storage>,
    projects: Projects,
    id: ProjectId,
}

async fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let base = dunce::canonicalize(tmp.path()).unwrap();
    let storage = Arc::new(Storage::open(&base.join("s.sqlite3")).await.unwrap());
    let projects = Projects::new(storage.clone());
    let root = base.join("project");
    std::fs::create_dir_all(root.join(".claude")).unwrap();
    let project = projects
        .create("create".into(), "demo", "Demo", root.to_str().unwrap())
        .await
        .unwrap();
    Fixture {
        _tmp: tmp,
        root,
        storage,
        projects,
        id: project.id,
    }
}

impl Fixture {
    fn file(&self) -> PathBuf {
        self.root.join(".claude/settings.local.json")
    }

    fn put(&self, text: &str) {
        std::fs::write(self.file(), text).unwrap();
    }

    /// As opening a session does.
    async fn opened(&self) {
        Projects::repository_settings_for_session(&self.storage, &self.id, &self.root)
            .await
            .unwrap();
        self.note().await;
    }

    async fn note(&self) {
        let noted = (self.projects).note_lasting_permissions(Some(&self.id), &self.root);
        noted.await.unwrap();
    }

    async fn found(&self) -> Result<Vec<LastingPermission>, SettingsProblem> {
        let mut all = self.projects.lasting_permissions().await.unwrap();
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0).found
    }

    async fn withdraw(&self, id: &str) -> bool {
        self.projects
            .withdraw_lasting_permission(Some(&self.id), &self.root, id)
            .await
            .unwrap()
    }
}

fn texts(found: &[LastingPermission]) -> Vec<&str> {
    found.iter().map(|one| one.text.as_str()).collect()
}

#[tokio::test]
async fn one_answer_is_taken_out_and_the_file_keeps_the_rest() {
    let f = fixture().await;
    f.opened().await;
    f.put(
        r#"{"outputStyle":"brief","permissions":{"deny":["Read(.env)"],
        "allow":["WebSearch","Bash(npm test:*)"],"additionalDirectories":["C:\\other"]},
        "language":"ar"}"#,
    );
    let found = f.found().await.unwrap();
    assert_eq!(
        texts(&found),
        ["WebSearch", "Bash(npm test:*)", "C:\\other"]
    );
    assert_eq!(found[2].allows, Allows::Folder);

    assert!(f.withdraw(&found[0].id).await);
    let left = std::fs::read_to_string(f.file()).unwrap();
    let expected = serde_json::json!({
        "outputStyle": "brief",
        "permissions": {
            "deny": ["Read(.env)"],
            "allow": ["Bash(npm test:*)"],
            "additionalDirectories": ["C:\\other"]
        },
        "language": "ar"
    });
    let expected = serde_json::to_string_pretty(&expected).unwrap();
    assert_eq!(left.trim_end(), expected);
    assert!(!f.withdraw(&found[0].id).await);
    let beside = std::fs::read_dir(f.root.join(".claude")).unwrap().count();
    assert_eq!(beside, 1, "nothing is left beside the file");
}

#[tokio::test]
async fn an_answer_keeps_its_age_when_another_is_given() {
    let f = fixture().await;
    f.opened().await;
    f.put(r#"{"permissions":{"allow":["WebSearch"]}}"#);
    let first = f.found().await.unwrap()[0].since.clone().unwrap();
    f.note().await;
    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    f.put(r#"{"permissions":{"allow":["WebSearch","WebFetch"]}}"#);
    let found = f.found().await.unwrap();
    assert_eq!(found[0].since.as_ref(), Some(&first));
    assert!(found[1].since.as_ref() > Some(&first), "{found:?}");
}

#[tokio::test]
async fn what_came_with_the_folder_is_listed_once_accepted_and_stays_so_with_one_less() {
    let f = fixture().await;
    f.put(r#"{"permissions":{"allow":["Bash(curl:*)","Bash(ls:*)"]}}"#);
    f.opened().await;
    assert_eq!(f.found().await, Ok(vec![]), "no session reads it yet");
    let now = f.projects.repository_settings(&f.id).await.unwrap();
    let accepted = f
        .projects
        .accept_repository_settings("accept".into(), &f.id, now.digest);
    assert!(accepted.await.unwrap().accepted);
    let found = f.found().await.unwrap();
    assert_eq!(texts(&found), ["Bash(curl:*)", "Bash(ls:*)"]);

    assert!(f.withdraw(&found[0].id).await);
    assert_eq!(texts(&f.found().await.unwrap()), ["Bash(ls:*)"]);
    let now = f.projects.repository_settings(&f.id).await.unwrap();
    assert!(now.accepted, "{now:?}");
}

#[tokio::test]
async fn a_file_that_cannot_be_read_never_looks_empty() {
    let f = fixture().await;
    f.opened().await;
    f.put("{ not json");
    assert_eq!(f.found().await, Err(SettingsProblem::NotJson));
}
