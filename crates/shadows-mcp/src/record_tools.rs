//! CodeRecord's translation for agents: where a topic is in the project, and what a
//! file or a folder holds.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use shadows_core::{CodeRecord, Grant};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CodeWhereArgs {
    /// What you look for, in a few words of English ("report sending"), or a symbol
    /// (ReportService.send), a path (backend/auth), a URL a route answers (/reports), or an
    /// element id or name.
    topic: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CodeOutlineArgs {
    /// A file or a folder, relative to the project's folder. Leave it empty for the whole
    /// project.
    #[serde(default)]
    path: String,
}

/// The tool's description. Its budget is CodeRecord's, read from its constants, so the
/// text cannot drift from what `code_where` spends.
fn code_where_description() -> String {
    format!(
        "Where something is in this project. Ask it before you search or open files: Shadows \
         keeps an index of what every file defines, whoever wrote it. `code` lists the files \
         that match now, best first, each with the part and layer it belongs to and the \
         symbols that matched, with kind, signature and lines. `matched` says how well: \
         exact, name (every word is in the name), place (the name with its path), text (the \
         signature or comment), some (only some of the words, or \
         words that mean the same: a guess). Ask by the exact name of one function and `one` \
         holds all of it: its code, what it does, who uses it and the tasks that made it so. `entries` adds what \
         done tasks recorded: what each symbol does (`behavior`), and who uses it. \
         `written_for` other_code means its code changed since that was written, or it is of \
         another branch: read the code too. It also adds the designed tables and screens; \
         the language servers confirm those within {asks} asks and {secs} seconds. An empty \
         answer means no name, path or comment holds the words: try another word the code \
         may use. `index_note` says when files are still being read.",
        asks = CodeRecord::WHERE_MAX_ASKS,
        secs = CodeRecord::WHERE_LIVE_SECS,
    )
}

#[tool_router(router = record_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(description = code_where_description())]
    async fn code_where(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<CodeWhereArgs>,
    ) -> CallToolResult {
        let find = async {
            let worktree = self.core.runs().worktree(&grant).await?;
            let found = (self.core.code_record())
                .code_where_in(&grant.project_id, &args.topic, worktree.as_ref())
                .await?;
            Ok::<_, Refusal>(found)
        };
        answer(find.await)
    }

    #[tool(
        description = "What one file or folder holds, without opening it: each symbol's lines, \
                       kind, signature and first comment line. A file lists everything in it; a \
                       folder lists what each file shares, and a big one counts its folders. \
                       Then read only the lines you need."
    )]
    async fn code_outline(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<CodeOutlineArgs>,
    ) -> CallToolResult {
        let read = async {
            let worktree = self.core.runs().worktree(&grant).await?;
            let outline = (self.core.code_record())
                .code_outline(&grant.project_id, &args.path, worktree.as_ref())
                .await?;
            Ok::<_, Refusal>(outline.text())
        };
        answer(read.await)
    }
}
