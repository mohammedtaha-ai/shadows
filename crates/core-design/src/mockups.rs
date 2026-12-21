//! Screen-scoped mockup revisions.

use base64::{Engine, engine::general_purpose::STANDARD};
use core_db::{StorageError, Tx};
use core_grants::{Grant, GrantKind, Grants};
use core_projects::ProjectId;
use core_threads::{DesignScreenRef, ThreadId, Threads};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{Design, DesignElement, DesignError, ElementContent, mockup_bundle::Bundle};

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema, ToSchema)]
pub struct MockupFileInput {
    pub path: String,
    pub encoding: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema, ToSchema)]
pub struct MockupRegion {
    pub id: String,
    pub label: String,
    pub page: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SaveMockup {
    pub screen: DesignScreenRef,
    pub expected_revision: i64,
    pub files: Vec<MockupFileInput>,
    pub regions: Vec<MockupRegion>,
}

#[derive(Debug, Serialize)]
pub struct MockupTarget {
    #[serde(flatten)]
    pub screen: DesignElement,
    pub expected_revision: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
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
    pub file: MockupFile,
    pub encoding: &'static str,
    pub content: String,
}

impl SaveMockup {
    #[cfg(feature = "test-support")]
    pub fn preview_for_test(&self) -> Result<String, DesignError> {
        Bundle::from_input(self)?.preview("index.html", None)
    }
}

impl Design {
    pub async fn mockup_targets_for(
        &self,
        grant: &Grant,
    ) -> Result<Vec<MockupTarget>, DesignError> {
        let mut conn = self.store.storage.reader().begin().await?;
        let (_, screens) = Self::designer_scope(&mut conn, grant).await?;
        let mut elements = Vec::with_capacity(screens.len());
        for screen in screens {
            let element = Self::element_in(
                &mut conn,
                &grant.project_id,
                &screen.id,
                Some(screen.revision),
            )
            .await?
            .ok_or(StorageError::NotFound("Screen revision"))?;
            let expected_revision =
                Self::mockup_head_in(&mut conn, &grant.project_id, &screen.id).await?;
            elements.push(MockupTarget {
                screen: element,
                expected_revision,
            });
        }
        Ok(elements)
    }

    pub async fn prepare_mockup_for(
        &self,
        grant: &Grant,
        command_id: String,
        input: SaveMockup,
        workflow_revision: Option<i64>,
    ) -> Result<crate::Preparation<crate::PreparedMockup>, DesignError> {
        let (input, bundle) = tokio::task::spawn_blocking(move || {
            Bundle::from_input(&input).map(|bundle| (input, bundle))
        })
        .await
        .map_err(|_| StorageError::Unavailable("mockup validation task stopped".into()))??;
        self.store
            .prepare_mockup(grant.clone(), command_id, input, bundle, workflow_revision)
            .await
    }

    pub async fn mockups(
        &self,
        project: &ProjectId,
        query: MockupQuery,
    ) -> Result<MockupPage, DesignError> {
        self.store.mockup_page(project, query, None, false).await
    }

    pub async fn mockups_for(
        &self,
        grant: &Grant,
        query: MockupQuery,
    ) -> Result<MockupPage, DesignError> {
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
            .mockup_page(&grant.project_id, query, screens.as_deref(), designer)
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
    ) -> Result<crate::Preparation<crate::PreparedApproval>, DesignError> {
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

    pub async fn mockup_preview(
        &self,
        project: &ProjectId,
        id: &str,
        revision: i64,
        page: &str,
    ) -> Result<String, DesignError> {
        let revision = self.mockup_revision(project, id, revision).await?;
        let root = self.store.data_dir.clone();
        let page = page.to_owned();
        tokio::task::spawn_blocking(move || Bundle::read(&root, &revision)?.preview(&page, None))
            .await
            .map_err(|_| StorageError::Unavailable("preview task stopped".into()))?
    }

    pub async fn mockup_file_for(
        &self,
        grant: &Grant,
        id: &str,
        revision: i64,
        path: &str,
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
        self.read_mockup_file(found, path).await
    }

    pub async fn read_mockup_file(
        &self,
        revision: MockupRevision,
        path: &str,
    ) -> Result<MockupFileContent, DesignError> {
        let root = self.store.data_dir.clone();
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let bytes = Bundle::read_one(&root, &revision, &path)?;
            let file = revision
                .files
                .into_iter()
                .find(|file| file.path == path)
                .ok_or(StorageError::NotFound("mockup file"))?;
            let (encoding, content) =
                if file.media_type.starts_with("text/") || file.media_type == "image/svg+xml" {
                    (
                        "utf8",
                        String::from_utf8(bytes).map_err(|_| {
                            StorageError::Unavailable("mockup text is not UTF-8".into())
                        })?,
                    )
                } else {
                    ("base64", STANDARD.encode(bytes))
                };
            Ok(MockupFileContent {
                file,
                encoding,
                content,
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
