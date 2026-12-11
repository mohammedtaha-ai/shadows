//! MCP translation for static mockup authoring.

use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{
    DesignScreenRef, Grant, MockupFileInput, MockupQuery, MockupRegion, SaveMockup,
};

use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct ScreenRef {
    id: String,
    revision: i64,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct SaveArgs {
    command_id: String,
    screen: ScreenRef,
    expected_revision: i64,
    files: Vec<MockupFileInput>,
    #[serde(default)]
    regions: Vec<MockupRegion>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct FileArgs {
    mockup_id: String,
    revision: i64,
    path: String,
}

#[tool_router(router = mockup_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Read one source file from the exact approved mockup pinned in your saved task_brief. Use the manifest paths from the brief."
    )]
    async fn task_mockup_file(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<FileArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .task_mockup_file(&grant, &args.mockup_id, args.revision, &args.path)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Read the offered Screens and each Screen's expected_revision for mockup_save. Refresh after a draft conflict."
    )]
    async fn mockup_targets(&self, Extension(grant): Extension<Grant>) -> CallToolResult {
        answer(
            self.core
                .design()
                .mockup_targets_for(&grant)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Publish an immutable mockup draft for a selected Screen. Include index.html, optional local CSS and raster assets, and optional named regions. Use expected_revision from mockup_targets even when the Screen revision changes."
    )]
    async fn mockup_save(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<SaveArgs>,
    ) -> CallToolResult {
        let input = SaveMockup {
            screen: DesignScreenRef {
                id: args.screen.id,
                revision: args.screen.revision,
            },
            expected_revision: args.expected_revision,
            files: args.files,
            regions: args.regions,
        };
        answer(
            self.core
                .design()
                .save_mockup_for(&grant, args.command_id, input)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "List saved mockup metadata for your project or offered Screens without loading file contents."
    )]
    async fn mockup_list(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<MockupQuery>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .mockups_for(&grant, args)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read one verified source file from the manifest of an exact mockup revision."
    )]
    async fn mockup_file(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<FileArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .mockup_file_for(&grant, &args.mockup_id, args.revision, &args.path)
                .await
                .map_err(Refusal::from),
        )
    }
}
