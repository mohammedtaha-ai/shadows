//! MCP translation for portable mockup authoring.

use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{DesignScreenRef, FileLines, Grant, SaveMockup};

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
    /// A new id for each save.
    command_id: String,
    mockups: Vec<SaveMockup>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct ListArgs {
    screen_id: Option<String>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct FileArgs {
    mockup_id: String,
    revision: i64,
    path: String,
    #[serde(flatten)]
    lines: FileLines,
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
        description = "Read one file of the approved mockup pinned in your task_brief, whole or \
                       from_line to to_line. The brief's summary already says what the design \
                       is: read a file, `source/` first, for the exact pixels you build."
    )]
    async fn task_mockup_file(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<FileArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .task_mockup_file(
                    &grant,
                    &args.mockup_id,
                    args.revision,
                    &args.path,
                    args.lines,
                )
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Your Screens as they stand now. Shadows already told you them at the \
                       start and tells you what changes, so this is for when you lost track."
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
        description = "Publish designs for the person to open: one or more Screens, all of them \
                       or none. Give `folder`, the folder of your workspace a browser opens \
                       (index.html inside), and `source`, the readable code behind it; Shadows \
                       reads them from disk. Or give `files` inline; with `update` they change \
                       the latest revision and the rest of it stays. Up to 200 files and 10 MiB \
                       each. Answers each Screen's new revision and what the preview will miss."
    )]
    async fn mockup_save(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<SaveArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .turns()
                .save_mockups_for(&grant, args.command_id, args.mockups)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "The project's designs, one entry for each Screen: its approved revision \
                       and a newer draft, each with its summary (purpose, components, states, \
                       actions, data, design tokens, words on the page) and its files' names. \
                       A designer sees its own Screens and everything approved."
    )]
    async fn mockup_list(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<ListArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .mockups_for(&grant, args.screen_id)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read one file of a mockup revision, whole or from_line to to_line. \
                       mockup_list says what a design is without reading files; `source/` holds \
                       the readable code when there is any."
    )]
    async fn mockup_file(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<FileArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .design()
                .mockup_file_for(
                    &grant,
                    &args.mockup_id,
                    args.revision,
                    &args.path,
                    args.lines,
                )
                .await
                .map_err(Refusal::from),
        )
    }
}
