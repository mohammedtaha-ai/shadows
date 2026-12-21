//! MCP translation for portable mockup authoring.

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
    expected_workflow_revision: Option<i64>,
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

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct BrowseScreens {
    after: Option<String>,
    limit: Option<usize>,
    screen_id: Option<String>,
    workflow_id: Option<String>,
    version: Option<i64>,
    task: Option<u32>,
}
#[derive(serde::Deserialize, schemars::JsonSchema)]
struct ContextArgs {
    screen: ScreenRef,
}
#[tool_router(router = mockup_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Browse project Screens, navigation and implementation evidence. The \
                       selected flag marks this session's design targets."
    )]
    async fn design_screens(
        &self,
        Extension(g): Extension<Grant>,
        Parameters(q): Parameters<BrowseScreens>,
    ) -> CallToolResult {
        let filter = shadows_core::TargetFilter {
            after: q.after,
            limit: q.limit,
            screen_id: q.screen_id,
            workflow_id: q.workflow_id,
            version: q.version,
            task: q.task,
        };
        answer(
            self.core
                .turns()
                .design_screens(&g, filter)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Read the selected Screen's matched requirements and current availability \
                       of recorded source files."
    )]
    async fn design_screen_context(
        &self,
        Extension(g): Extension<Grant>,
        Parameters(q): Parameters<ContextArgs>,
    ) -> CallToolResult {
        let screen = DesignScreenRef {
            id: q.screen.id,
            revision: q.screen.revision,
        };
        answer(
            self.core
                .turns()
                .design_screen_context(&g, screen)
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Read one source file from the exact approved mockup pinned in your saved \
                       task_brief. Use the manifest paths from the brief."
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
        description = "Read the offered Screens and each Screen's expected_revision for \
                       mockup_save. Refresh after a draft conflict."
    )]
    async fn mockup_targets(&self, Extension(grant): Extension<Grant>) -> CallToolResult {
        answer(
            self.core
                .turns()
                .mockup_targets_for(&grant)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Save a Screen draft using expected_revision from mockup_targets and \
                       passing workflow_revision as expected_workflow_revision if present. Supply \
                       index.html with local CSS, inline SVG, forms and optional inline or \
                       bundled .js/.mjs scripts. JavaScript runs on demand with sample data only. \
                       No remote dependencies, form submissions or nested frames. Or supply one \
                       SVG/PNG/JPEG/WebP export and leave room for generated index.html. Attach \
                       source in any language as UTF-8 text. Use encoding utf8 for text and SVG, \
                       base64 for raster images. Max 16 files and 512 KiB decoded including \
                       index.html. Optional named regions must match data-mockup-region markers."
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
                .turns()
                .save_mockup_for(
                    &grant,
                    args.command_id,
                    input,
                    args.expected_workflow_revision,
                )
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "List saved mockup metadata for your project or offered Screens without \
                       loading file contents. A designer also sees every approved mockup of the \
                       project, to follow the style already approved."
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
        description = "Read one verified source file from the manifest of an exact mockup \
                       revision: one of your offered Screens, or any approved mockup of the \
                       project."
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
