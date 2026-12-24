//! Screen-scoped mockup revisions.

use base64::{Engine, engine::general_purpose::STANDARD};
use core_db::{StorageError, Tx};
use core_grants::{Grant, GrantKind, Grants};
use core_projects::ProjectId;
use core_threads::{DesignScreenRef, ThreadId, Threads};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    Design, DesignError, ElementContent, MockupNotes, MockupSummary, mockup_bundle::Bundle,
};

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
pub struct MockupFileInput {
    pub path: String,
    pub content: String,
    /// "utf8" (the default) or "base64".
    pub encoding: Option<String>,
}

fn first_page() -> String {
    "index.html".into()
}

/// One named area of the Screen, which a task can be asked to build.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, schemars::JsonSchema, ToSchema)]
pub struct MockupRegion {
    pub id: String,
    pub label: String,
    /// The page it is on; index.html unless given.
    #[serde(default = "first_page")]
    pub page: String,
}

/// One Screen's design to save.
#[derive(Debug, Clone, Default, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveMockup {
    /// The Screen's id, such as "E7".
    pub screen: String,
    /// The folder of your workspace holding the pages a browser opens, with its index.html:
    /// your build's output, such as "sign-in/dist". Shadows reads it from disk.
    pub folder: Option<String>,
    /// The folder of the readable source behind those pages, such as "sign-in/src". The
    /// builders read it instead of the bundle.
    pub source: Option<String>,
    /// Files sent inline instead, or on top of the folder.
    #[serde(default)]
    pub files: Vec<MockupFileInput>,
    /// Keep the latest revision's other files, and change only what this save gives.
    #[serde(default)]
    pub update: bool,
    /// Files or folders an update drops.
    #[serde(default)]
    pub remove: Vec<String>,
    /// The main areas of the Screen. The latest revision's stay when left out.
    pub regions: Option<Vec<MockupRegion>>,
    /// What the Planner and the builders read instead of your files. The latest revision's
    /// stays when left out. Colours, fonts and other CSS variables are added for you.
    pub summary: Option<MockupNotes>,
    /// Only to design over a revision another conversation saved: its number.
    pub expected_revision: Option<i64>,
}

/// What a save did with one Screen.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct MockupSaved {
    pub screen: String,
    pub mockup_id: String,
    pub revision: i64,
    /// The files are those of this revision already, so nothing new was saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unchanged: bool,
    pub pages: Vec<String>,
    pub files: usize,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// One Screen's designs as an agent lists them: what they are, never their files' content.
#[derive(Debug, Clone, Serialize)]
pub struct MockupDigest {
    pub mockup_id: String,
    pub screen: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approved: Option<RevisionDigest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<RevisionDigest>,
    /// Older revisions, readable by number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RevisionDigest {
    pub revision: i64,
    pub screen_revision: i64,
    pub regions: Vec<MockupRegion>,
    pub summary: MockupSummary,
    /// The readable files, as `path (bytes)`.
    pub files: Vec<String>,
    /// How many images, fonts and other files are not named.
    pub other_files: usize,
}

impl MockupRevision {
    /// The revision without what only the web and the store use.
    pub fn digest(&self) -> RevisionDigest {
        let source = self.files.iter().any(|f| f.path.starts_with("source/"));
        let named: Vec<_> = self
            .files
            .iter()
            .filter(|f| {
                let text = f.media_type.starts_with("text/") || f.path.ends_with(".json");
                // With the source at hand, a bundled script says nothing more.
                text && !(source
                    && f.media_type == "text/javascript"
                    && !f.path.starts_with("source/"))
            })
            .take(60)
            .map(|f| format!("{} ({})", f.path, f.bytes))
            .collect();
        RevisionDigest {
            revision: self.revision,
            screen_revision: self.screen_revision,
            regions: self.regions.clone(),
            summary: self.summary.clone(),
            other_files: self.files.len() - named.len(),
            files: named,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
pub struct MockupFile {
    pub path: String,
    pub media_type: String,
    pub bytes: u32,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct MockupRevision {
    pub project_id: ProjectId,
    pub mockup_id: String,
    pub revision: i64,
    pub screen_id: String,
    pub screen_revision: i64,
    pub design_thread_id: ThreadId,
    pub created_at: String,
    pub approved_at: Option<String>,
    pub entry_file: String,
    pub regions: Vec<MockupRegion>,
    pub files: Vec<MockupFile>,
    /// What the design is, in a few lines.
    #[serde(default)]
    #[schema(required = false)]
    pub summary: MockupSummary,
    /// The Screen's name now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, schemars::JsonSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MockupQuery {
    pub screen_id: Option<String>,
    #[schemars(with = "Option<String>")]
    pub design_thread_id: Option<ThreadId>,
    pub after: Option<u64>,
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MockupPage {
    pub items: Vec<MockupRevision>,
    pub next: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MockupFileContent {
    pub path: String,
    pub encoding: &'static str,
    pub content: String,
    /// The first line given, counted from 1, and how many the file has; text files only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_lines: Option<usize>,
    /// The content stops here because it is long: ask for the lines after it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// Which lines of a text file to read, counted from 1. All of it when empty.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, schemars::JsonSchema)]
pub struct FileLines {
    pub from_line: Option<usize>,
    pub to_line: Option<usize>,
}

/// The most text one read answers: a bundled script would otherwise fill a conversation.
const READ_BYTES: usize = 40 * 1024;

impl FileLines {
    fn of(self, path: String, text: &str) -> MockupFileContent {
        let from = self.from_line.unwrap_or(1).max(1);
        let to = self.to_line.unwrap_or(usize::MAX);
        let mut content = String::new();
        let mut cut = false;
        for line in text.split_inclusive('\n').take(to).skip(from - 1) {
            let room = READ_BYTES.saturating_sub(content.len());
            if line.len() > room {
                let end = (0..=room).rev().find(|end| line.is_char_boundary(*end));
                content.push_str(&line[..end.unwrap_or(0)]);
                cut = true;
                break;
            }
            content.push_str(line);
        }
        MockupFileContent {
            path,
            encoding: "utf8",
            content,
            from_line: Some(from),
            total_lines: Some(text.lines().count()),
            cut,
        }
    }
}

impl SaveMockup {
    /// The page as the preview serves it, with what the save would warn about.
    #[cfg(feature = "test-support")]
    pub fn preview_for_test(
        &self,
        workspace: &std::path::Path,
    ) -> Result<(String, MockupSummary, Vec<String>), DesignError> {
        let (bundle, warnings) = Bundle::from_input(self, workspace, None)?;
        let summary = MockupSummary::of(self.summary.clone().unwrap_or_default(), &bundle);
        Ok((Bundle::page(bundle.text("index.html")?), summary, warnings))
    }
}

impl Design {
    /// The folder a design conversation builds in.
    pub fn design_workspace(
        &self,
        project: &ProjectId,
        thread: &ThreadId,
    ) -> Result<std::path::PathBuf, DesignError> {
        Threads::design_workspace(&self.store.data_dir, project, thread)
            .map_err(|error| StorageError::Unavailable(format!("design workspace: {error}")).into())
    }

    /// The latest saved revision and the latest approved one of a Screen.
    pub async fn mockup_state_in(
        conn: &mut Tx,
        project: &ProjectId,
        screen: &str,
    ) -> Result<(Option<MockupRevision>, Option<i64>), DesignError> {
        let head = Self::mockup_head_in(conn, project, screen).await?;
        let approved = Self::mockup_approved_in(conn, project, screen).await?;
        Ok((head, approved))
    }

    /// One command saves every Screen it names, or none of them.
    pub async fn prepare_mockups_for(
        &self,
        grant: &Grant,
        command_id: String,
        inputs: Vec<SaveMockup>,
    ) -> Result<crate::Preparation<Vec<MockupSaved>, crate::PreparedMockups>, DesignError> {
        if inputs.is_empty() || inputs.len() > 12 {
            return Err(DesignError::InvalidCommand(
                "save 1 to 12 mockups at a time".into(),
            ));
        }
        let thread = grant
            .thread_id
            .clone()
            .ok_or(core_grants::GrantsError::GrantScope)?;
        let workspace = self.design_workspace(&grant.project_id, &thread)?;
        self.store
            .prepare_mockups(grant.clone(), thread, command_id, inputs, workspace)
            .await
    }

    pub async fn mockups(
        &self,
        project: &ProjectId,
        query: MockupQuery,
    ) -> Result<MockupPage, DesignError> {
        self.store.mockup_page(project, query).await
    }

    /// The designs an agent may see, one entry for each Screen.
    pub async fn mockups_for(
        &self,
        grant: &Grant,
        screen: Option<String>,
    ) -> Result<Vec<MockupDigest>, DesignError> {
        let screens = match grant.kind {
            GrantKind::Thread => None,
            GrantKind::Designer => {
                let mut conn = self.store.storage.reader().begin().await?;
                Some(Self::designer_scope(&mut conn, grant).await?.1)
            }
            _ => {
                return Err(DesignError::GrantScope(
                    "mockups belong to the Planner or designer".into(),
                ));
            }
        };
        // A designer also reads every approved mockup of the project, so a new screen
        // follows the ones already approved; drafts stay within its offered screens.
        let designer = grant.kind == GrantKind::Designer;
        self.store
            .mockup_digests(&grant.project_id, screen, screens.as_deref(), designer)
            .await
    }

    pub async fn mockup_revision(
        &self,
        project: &ProjectId,
        id: &str,
        revision: i64,
    ) -> Result<MockupRevision, DesignError> {
        let mut conn = self.store.storage.reader().begin().await?;
        Self::mockup_revision_in(&mut conn, project, id, revision).await
    }

    pub async fn prepare_approval(
        &self,
        project: &ProjectId,
        id: &str,
        revision: i64,
        expected_screen_revision: i64,
        command_id: String,
    ) -> Result<crate::Preparation<MockupRevision, crate::PreparedApproval>, DesignError> {
        self.store
            .prepare_approval(
                project.clone(),
                id.to_owned(),
                revision,
                expected_screen_revision,
                command_id,
            )
            .await
    }

    /// One file as the preview serves it, with its media type.
    pub async fn mockup_asset(
        &self,
        project: &ProjectId,
        id: &str,
        revision: i64,
        path: &str,
    ) -> Result<(String, Vec<u8>), DesignError> {
        let revision = self.mockup_revision(project, id, revision).await?;
        let root = self.store.data_dir.clone();
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let bytes = Bundle::read_one(&root, &revision, &path)?;
            let media = Bundle::media(&path);
            if media != "text/html" {
                return Ok((media.to_owned(), bytes));
            }
            let page = Bundle::page(&String::from_utf8_lossy(&bytes));
            Ok((media.to_owned(), page.into_bytes()))
        })
        .await
        .map_err(|_| StorageError::Unavailable("preview task stopped".into()))?
    }

    pub async fn mockup_file_for(
        &self,
        grant: &Grant,
        id: &str,
        revision: i64,
        path: &str,
        lines: FileLines,
    ) -> Result<MockupFileContent, DesignError> {
        let mut conn = self.store.storage.reader().begin().await?;
        let found = Self::mockup_revision_in(&mut conn, &grant.project_id, id, revision).await?;
        match grant.kind {
            GrantKind::Thread => {}
            GrantKind::Designer => {
                let (_, screens) = Self::designer_scope(&mut conn, grant).await?;
                let offered = screens
                    .iter()
                    .any(|s| s.id == found.screen_id && s.revision == found.screen_revision);
                if !offered && found.approved_at.is_none() {
                    return Err(StorageError::NotFound("mockup revision").into());
                }
            }
            _ => {
                return Err(DesignError::GrantScope(
                    "mockup source requires a design grant".into(),
                ));
            }
        }
        conn.commit().await?;
        self.read_mockup_file(found, path, lines).await
    }

    pub async fn read_mockup_file(
        &self,
        revision: MockupRevision,
        path: &str,
        lines: FileLines,
    ) -> Result<MockupFileContent, DesignError> {
        let root = self.store.data_dir.clone();
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let bytes = Bundle::read_one(&root, &revision, &path)?;
            Ok(match String::from_utf8(bytes) {
                Ok(text) => lines.of(path, &text),
                Err(error) => MockupFileContent {
                    path,
                    encoding: "base64",
                    content: STANDARD.encode(error.as_bytes()),
                    from_line: None,
                    total_lines: None,
                    cut: false,
                },
            })
        })
        .await
        .map_err(|_| StorageError::Unavailable("mockup read task stopped".into()))?
    }

    pub(super) async fn designer_scope(
        conn: &mut Tx,
        grant: &Grant,
    ) -> Result<(ThreadId, Vec<DesignScreenRef>), DesignError> {
        let thread = grant
            .thread_id
            .clone()
            .ok_or(core_grants::GrantsError::GrantScope)?;
        Grants::check_designer_in(conn, grant, &thread).await?;
        let screens = Threads::design_targets_in(conn, &thread)
            .await?
            .into_iter()
            .map(|target| target.screen)
            .collect();
        Ok((thread, screens))
    }

    pub(super) async fn require_screen_revision(
        conn: &mut Tx,
        project: &ProjectId,
        screen: &str,
        revision: i64,
    ) -> Result<(), DesignError> {
        let current = Self::element_in(conn, project, screen, None)
            .await?
            .filter(|element| {
                !element.deleted && matches!(element.content, ElementContent::Screen(_))
            })
            .ok_or(StorageError::NotFound("Screen"))?;
        if current.revision != revision {
            return Err(StorageError::RevisionConflict {
                current: current.revision,
                summary: format!("Screen {screen} has changed"),
            }
            .into());
        }
        Ok(())
    }
}
