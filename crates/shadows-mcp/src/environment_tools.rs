//! Environment's translation: what the project needs to run, and its commands.
use super::{
    refusal::{Refusal, answer},
    server::Shadows,
};
use rmcp::{
    handler::server::{tool::Extension, wrapper::Parameters},
    model::CallToolResult,
    tool, tool_router,
};
use serde::Deserialize;
use shadows_core::{CoreError, EnvironmentContent, EnvironmentError, Grant, RunOutput, Writer};
use std::time::Duration;

/// Below what the harnesses let one tool call take.
const LONGEST_WAIT: u64 = 50;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EnvironmentGetArgs {
    /// true to also read the project's files (package.json, Cargo.toml, go.mod, compose files,
    /// Makefile, .env.example, .claude/launch.json) for commands and names worth saving.
    #[serde(default)]
    suggest: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EnvironmentSaveArgs {
    /// Your id for this save: the same id with the same content saves once.
    command_id: String,
    /// The `revision` environment_get answered; 0 when nothing was saved yet.
    expected_revision: i64,
    /// The whole environment: what you leave out is removed.
    content: EnvironmentContent,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EnvironmentRunArgs {
    /// A command's id, or `setup` for the setup script.
    command: String,
    /// true to stop a running one first and start it anew.
    #[serde(default)]
    restart: bool,
    /// How many seconds to wait for it to end before answering, up to 50: for a test or a
    /// build. A server never ends, so give it 3 to 5 to see it come up.
    #[serde(default)]
    wait_seconds: u64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EnvironmentCommandArgs {
    /// The command's id, or `setup`.
    command: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EnvironmentOutputArgs {
    /// The command's id, or `setup`.
    command: String,
    /// How many of the last lines, up to 2000; 100 when left out.
    #[serde(default)]
    lines: Option<usize>,
    /// How many seconds to wait for it to end first, up to 50.
    #[serde(default)]
    wait_seconds: u64,
}

#[derive(serde::Serialize)]
struct CommandOutput {
    run: shadows_core::RunView,
    /// Lines printed before these, which a larger `lines` may still reach.
    earlier_lines: u64,
    output: String,
}

impl From<RunOutput> for CommandOutput {
    fn from(output: RunOutput) -> Self {
        Self {
            run: output.run,
            earlier_lines: output.first,
            output: output.lines.join("\n"),
        }
    }
}

impl From<EnvironmentError> for Refusal {
    fn from(error: EnvironmentError) -> Self {
        CoreError::from(error).into()
    }
}

#[tool_router(router = environment_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(
        description = "Read what this project needs to run: its variables, the names of its \
            secrets (never a value; they are set in your shell and in every command), what is \
            missing, the setup script, the named commands (dev server, tests, build) and which \
            of them run now with their address. A missing secret is the person's to fill in: ask \
            them to open the project's Environment settings, never to paste it to you."
    )]
    async fn environment_get(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<EnvironmentGetArgs>,
    ) -> CallToolResult {
        let read = async {
            let environment = self.core.environment();
            let mut view = serde_json::to_value(environment.view(&grant.project_id).await?)
                .map_err(shadows_core::StorageError::from)?;
            if args.suggest {
                let suggestion = environment.suggestion(&grant.project_id).await?;
                view["suggestion"] =
                    serde_json::to_value(suggestion).map_err(shadows_core::StorageError::from)?;
            }
            Ok::<_, Refusal>(view)
        };
        answer(read.await)
    }

    #[tool(
        description = "Save what this project needs to run, whole: read it first with \
            environment_get, change what you must and send everything back. Name a secret in \
            secret_names and never write its value anywhere. Give each command a short id, its \
            kind (dev, test, build, other), its folder inside the project, and its port or url \
            when it serves one."
    )]
    async fn environment_save(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<EnvironmentSaveArgs>,
    ) -> CallToolResult {
        let save = async {
            let writer = Writer::from_grant(&grant, None).map_err(CoreError::from)?;
            Ok::<_, Refusal>(
                self.core
                    .environment()
                    .save(
                        args.command_id,
                        &grant.project_id,
                        &writer,
                        args.expected_revision,
                        args.content,
                    )
                    .await?,
            )
        };
        answer(save.await)
    }

    #[tool(
        description = "Start one of the project's commands, or `setup`, with the project's \
            variables and secrets, and answer its state and last lines. The person sees it run \
            and can stop it. Use this for the dev server instead of your own shell: it outlives \
            your turn, everyone shares the one that runs, and Shadows ends it when it stops."
    )]
    async fn environment_run(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<EnvironmentRunArgs>,
    ) -> CallToolResult {
        let run = async {
            let environment = self.core.environment();
            let folder = self.core.runs().separate_folder(&grant).await?;
            environment
                .run_in(
                    &grant.project_id,
                    &args.command,
                    args.restart,
                    folder.as_deref(),
                )
                .await?;
            // Long enough for a command that fails at once to say so.
            let wait = match args.wait_seconds {
                0 => Duration::from_millis(500),
                seconds => Duration::from_secs(seconds.min(LONGEST_WAIT)),
            };
            let output = environment
                .output(&grant.project_id, &args.command, 60, wait)
                .await?;
            Ok::<_, Refusal>(CommandOutput::from(output))
        };
        answer(run.await)
    }

    #[tool(description = "Stop a running command of this project, with everything it started.")]
    async fn environment_stop(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<EnvironmentCommandArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .environment()
                .stop(&grant.project_id, &args.command)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read the last lines a command of this project printed in its latest run: \
            the dev server's error, the test's failure. It works while the command runs and \
            after it ended."
    )]
    async fn environment_output(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<EnvironmentOutputArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .environment()
                .output(
                    &grant.project_id,
                    &args.command,
                    args.lines.unwrap_or(100),
                    Duration::from_secs(args.wait_seconds.min(LONGEST_WAIT)),
                )
                .await
                .map(CommandOutput::from)
                .map_err(Refusal::from),
        )
    }
}
