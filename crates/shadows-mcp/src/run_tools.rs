//! Runs service MCP translation.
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
use serde_json::json;
use shadows_core::{AttemptId, ConflictInput, Grant, TaskQuestion, WorkflowId};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskReportArgs {
    /// The full sha of the commit you made with `git commit` for this task.
    commit: String,
    /// What you did, what you ran or tested, and what passed or failed.
    report: String,
    /// One entry per contract check: id, passed, failed or not_run, and a short note.
    #[serde(default)]
    checks: Vec<shadows_core::ReportedCheck>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskStartArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SetExecutorArgs {
    /// Your id for this choice: the same id with the same tasks and choice answers the saved
    /// choices again; a new choice takes a new id.
    command_id: String,
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// Every task that takes this executor, in one call: [3, 4, 7].
    #[schemars(length(min = 1))]
    task_numbers: Vec<u32>,
    harness: String,
    model: String,
    /// Required when the model offers efforts.
    effort: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskDoneArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
    /// true to mark the task done, false to take the mark back.
    done: bool,
    /// Why this task is done despite a check that did not pass.
    #[serde(default)]
    reason: Option<String>,
    /// With done true: also start every task this frees, each with its saved executor.
    #[serde(default)]
    start_next: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskChecksArgs {
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    task_number: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct MessageAgentArgs {
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    task_number: u32,
    message: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskReadyArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskStopArgs {
    /// The idempotency key: the same key and attempt answer the first Stop.
    command_id: String,
    /// The attempt to stop, as a conflict notice or task_start named it.
    #[schemars(with = "String")]
    attempt_id: AttemptId,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskSplitArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
    /// Let Shadows divide it by rule into this many parts; leave out for as many as fit.
    #[serde(default)]
    count: Option<u32>,
    /// Your own division instead of the rule's.
    #[serde(default)]
    parts: Vec<shadows_core::SplitPart>,
    /// true puts a divided task back together, while none of its parts has begun.
    #[serde(default)]
    undo: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct PlanBranchArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The pull request's title.
    #[serde(default)]
    title: Option<String>,
    /// The pull request's text, in Markdown.
    #[serde(default)]
    body: Option<String>,
    /// The numbers of every task with a branch of its own; [] for none.
    #[serde(default)]
    own_tasks: Option<Vec<u32>>,
    /// true: always beside the project's own folder, such as for a plan that moves many files.
    #[serde(default)]
    separate_folder: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskDiffArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskFileArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
    /// A path inside the task's writes, as task_diff names it.
    path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskAmendArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
    /// What is missing or must be extended, as the executor should act on it.
    addition: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskLessonsArgs {
    /// The approved plan version.
    #[schemars(with = "String")]
    workflow_id: WorkflowId,
    /// The task's number: 4 for T4.
    task_number: u32,
    /// What kept the work from being done, in a few sentences: the cause, not the
    /// additions again.
    stopped_by: String,
    /// What the task should have said so the executor would not have needed an
    /// addition: its acceptance, contract, setup or reads.
    plan_should_have_said: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskWaitArgs {
    /// How long to wait, in seconds: 45 when left out, at most 50.
    #[serde(default)]
    seconds: Option<u32>,
    /// The report_id of every report an earlier task_wait answered and you have read.
    #[serde(default)]
    ack: Vec<String>,
}

/// Under the about 60 seconds an MCP client allows one tool call.
const WAIT_LIMIT_SECS: u32 = 50;
const WAIT_DEFAULT_SECS: u32 = 45;

#[tool_router(router = run_tool_router, vis = "pub(super)")]
impl Shadows {
    #[tool(description = "List the available executor CLIs, models, and each model's efforts.")]
    async fn executor_catalog(&self) -> CallToolResult {
        answer(Ok(self.core.harness().executor_catalogs().await))
    }

    #[tool(
        description = "Save one executor choice for tasks of the newest plan version. Pass every \
                       task that takes the same executor in task_numbers, in one call. Returns \
                       the saved choices, one per task in task order."
    )]
    async fn task_executor_set(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<SetExecutorArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .set_executor_for(
                    &grant,
                    args.command_id,
                    &args.workflow_id,
                    &args.task_numbers,
                    shadows_core::ExecutorInput {
                        harness: args.harness,
                        model: args.model,
                        effort: args.effort,
                    },
                )
                .await
                .map_err(Refusal::from),
        )
    }
    #[tool(
        description = "Divide a task of an approved version into smaller ones, with no new \
                       version and while other tasks run. Refused once work on it began. Shadows \
                       divides it by rule, or as your parts say: each part takes acceptance \
                       items, files, symbols and checks of the task by their ids, each once. \
                       What no part takes stays with the task, which keeps its number, waits \
                       for its parts and then closes. A part is a task like any other: part 1 \
                       of T12 is T12.1, and the number the answer gives it is what the other \
                       tools take. links in the answer says what each waits for."
    )]
    async fn task_split(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskSplitArgs>,
    ) -> CallToolResult {
        let runs = self.core.runs();
        let (workflow, task) = (&args.workflow_id, args.task_number);
        let plan = if args.undo {
            runs.unsplit_for(&grant, workflow, task).await
        } else {
            runs.split_for(&grant, workflow, task, args.count, args.parts)
                .await
        };
        answer(
            plan.map(|plan| {
                let divided: Vec<_> = (plan.tasks.iter())
                    .filter(|t| t.content.number == task || t.part_of == Some(task))
                    .collect();
                let own = |number: &u32| divided.iter().any(|t| t.content.number == *number);
                let links: Vec<_> = plan.links.iter().filter(|link| own(&link.task)).collect();
                json!({ "tasks": divided, "links": links })
            })
            .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read the branch a plan works on: its state, folder, size, pull request and \
                       checks, and what stops it. Shadows opens the branch with the first task, \
                       opens the pull request when every task is done, and mends failed checks \
                       itself; the person merges. title and body are the pull request's words, \
                       set before the last task is done; leave them out and Shadows writes them \
                       from the plan and the reports. own_tasks (every task with a branch and a \
                       pull request of its own) and separate_folder only as the person asked, \
                       before those tasks start."
    )]
    async fn plan_branch(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<PlanBranchArgs>,
    ) -> CallToolResult {
        let change = shadows_core::BranchChange {
            title: args.title,
            body: args.body,
            own_tasks: args.own_tasks,
            separate_folder: args.separate_folder,
        };
        let read = self.core.runs();
        let read = read
            .plan_branch_for(&grant, &args.workflow_id, change)
            .await;
        answer(read.map_err(Refusal::from).map(|read| {
            // Files and commits are the person's page to read; comments are strangers' words.
            let brief = |branch: &shadows_core::Branch| {
                json!({
                    "task": branch.task, "state": branch.state, "says": branch.says,
                    "note": branch.note, "branch": branch.branch, "base": branch.base,
                    "folder": branch.folder, "commits": branch.commit_count,
                    "files": branch.file_count, "added": branch.added,
                    "removed": branch.removed,
                    "pull_request": branch.pull_request.as_ref().map(|pull| json!({
                        "number": pull.number, "url": pull.url, "state": pull.state,
                        "conflicts": pull.conflicts, "checks_state": pull.checks_state,
                        "checks": pull.checks, "comments": pull.comments.len(),
                    })),
                })
            };
            json!({
                "plan": brief(&read.branch),
                "tasks": read.task_branches.iter().map(brief).collect::<Vec<_>>(),
                "choices": read.choices, "project": read.project,
            })
        }))
    }

    #[tool(description = "List attempts still holding a scope in this plan, across all versions.")]
    async fn task_runs(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskReadyArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .live_for(&grant, &args.workflow_id)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read whether one task may start now, including an attempted task. \
                       Use this before explaining a failed attempt or a requested retry. \
                       The answer gives allowed, code and reason. It reserves nothing; \
                       task_start checks again."
    )]
    async fn task_start_status(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskStartArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .start_status_for(&grant, &args.workflow_id, args.task_number)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read what a task's latest committed attempt changed: each file with its \
                       added and removed line counts and its patch. Read it before you judge \
                       an attempt; \
                       never ask the executor for file contents. After an addition it shows only \
                       that attempt's change. Patches past 2,000 lines in all are not shown: read \
                       those files with task_file."
    )]
    async fn task_diff(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskDiffArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .diff_for(&grant, &args.workflow_id, args.task_number)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read one file of a task as its latest committed attempt left it, whole: \
                       any path inside the task's writes, changed by that attempt or not. text \
                       is null for a deleted or binary file; cut is true when Shadows shortened \
                       a long file."
    )]
    async fn task_file(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskFileArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .file_for(&grant, &args.workflow_id, args.task_number, &args.path)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read your attempt's brief before you work: the approved task, the \
                       contracts it uses, the parts and owners of its paths, and the map and \
                       standards versions, as Shadows saved them when this attempt began. It \
                       does not change when the project's map or standards change later. \
                       `functions` is read now: what the functions in the files you change, \
                       call and read do, with their lines; written_for other_code means the \
                       code changed since that was written. An \
                       attempt begun before briefs were saved answers context_not_recorded."
    )]
    async fn task_brief(&self, Extension(grant): Extension<Grant>) -> CallToolResult {
        answer(
            self.core
                .runs()
                .brief_for_agent(&grant)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Ask about your own task's contract while your attempt runs. selector \
                       picks the whole task (own), one symbol (symbol_id), one output \
                       (output_id) or one source your task uses (use). planning answers \
                       what this_frozen_version of the plan promises: the selected contract, \
                       its producers and the planned consumers of its outputs, a page at a \
                       time (after, limit 1 to 50, next). A planned consumer is a task that \
                       plans to use it, not code that calls it; tasks of other versions or \
                       plans are not listed, so an empty list is not proof that nothing uses \
                       it. producer_status says whether each producer is marked done and its \
                       latest commit now. code asks the project's language server as code_lsp \
                       does, inside or outside your task's reads; code_error says the server \
                       could not answer, which is never evidence that a symbol is absent. A \
                       too large answer is question_too_large: ask a narrower selector."
    )]
    async fn task_question(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(question): Parameters<TaskQuestion>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .question(&grant, question)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Report your task's work after you committed it yourself with git. \
                       Shadows accepts the commit only if it is on the checked-out branch, \
                       made after your task started, changes only paths inside your task's \
                       writes, changes at least one file and adds no binary file; a refusal \
                       says what to fix, then report again. One accepted report per attempt."
    )]
    async fn task_report(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskReportArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .report(&grant, &args.commit, args.report, args.checks)
                .await
                .map(|a| json!({ "attempt": a.id, "state": a.state, "commit": a.commit }))
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Report that your task cannot be built as its contract or instructions \
                       say: expected is what they promise, observed what you found instead, \
                       and evidence 1 to 10 places (a project path, an optional line and a \
                       summary each). Ask task_question first; a missing symbol in an empty \
                       answer is not proof. Shadows records it on your attempt and tells the \
                       Planner. Then stop editing and end your turn at once: do not commit, do \
                       not call task_report, and leave your uncommitted files as they are. One \
                       conflict per attempt; the same command_id repeats the first answer."
    )]
    async fn task_conflict(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(input): Parameters<ConflictInput>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .conflict_for(&grant, input)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Make this project's folder a git repository when Start says it is not \
                       one: git init and a first commit, made in Shadows' name, of the files \
                       the folder already holds (none in an empty folder). It leaves out what \
                       git ignores and the secret and dependency files project_files lists as \
                       left out; those stay in the folder, untracked. Refused when the folder \
                       is already inside a repository. It writes no project file; starter \
                       files are a task's work."
    )]
    async fn project_git_init(&self, Extension(grant): Extension<Grant>) -> CallToolResult {
        answer(
            self.core
                .runs()
                .init_git(&grant)
                .await
                .map(|commit| json!({ "commit": commit }))
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "List the tasks of an approved plan version you may start together now: \
                       each never ran, is not done, has its needs done, and its writes meet \
                       no running or unjudged task nor another task of the list, in task \
                       order with its saved executor choice. It reserves nothing: each task_start \
                       checks again, and a refused one is reported, not retried from this \
                       list; ask task_ready again for what is ready now. A version that cannot \
                       start work is refused with its reason."
    )]
    async fn task_ready(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskReadyArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .ready_for(&grant, &args.workflow_id)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Start an executor on one task of an approved plan version: one the \
                       person asked you to run, or a task of the group task_ready or task_done \
                       named. Shadows checks the task again as the Start button does (an approved \
                       version, its needs links done, a git folder, \
                       no overlapping task running) and answers the attempt, or the refusal \
                       with its code. On saved_clash tell the person which files stop it: starting \
                       without them is their choice on the task page, not yours. The executor \
                       works on its own; Shadows tells you in \
                       this conversation when its attempt ends."
    )]
    async fn task_start(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskStartArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .start_for(&grant, &args.workflow_id, args.task_number)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Stop one executor's attempt of this project's plans, by its attempt id, \
                       and answer the attempt once its end is confirmed. Use it on the attempt \
                       of a contract conflict that has not ended, and on any other attempt the \
                       conflict affects; leave independent work running. A session that could \
                       not be terminated is refused and keeps its files' scope held. The same \
                       command_id answers the first Stop."
    )]
    async fn task_stop(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskStopArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .stop_for(&grant, args.command_id, &args.attempt_id)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Mark a task done (done true) only after you judged its committed work \
                       against every acceptance item, or not done (done false) to take a mark \
                       back. A done task frees the tasks whose needs links wait for it. With \
                       done true it answers next: the group task_ready would answer, as a \
                       list (empty when nothing can start, or when this version has a newer \
                       one). start_next true starts them at once and answers started, each \
                       with its attempt or why it was refused; else start each with task_start. \
                       Marking it done also closes the executor's session."
    )]
    async fn task_done(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskDoneArgs>,
    ) -> CallToolResult {
        let (runs, plan, task) = (self.core.runs(), &args.workflow_id, args.task_number);
        let marked = if args.done && args.start_next {
            runs.mark_done_and_go_on(&grant, plan, task, args.reason)
                .await
        } else {
            runs.mark_done_for(&grant, plan, task, args.done, args.reason)
                .await
        };
        answer(marked.map_err(Refusal::from))
    }

    #[tool(
        description = "Rerun the checks of every done task of this plan's project, in the \
                       background. Shadows already does this once when a plan's last task is \
                       marked done; ask for it when you suspect later work broke earlier tasks. \
                       It answers recheck_id (null when no done task has checks). Shadows tells \
                       you in this conversation only of checks that no longer pass; silence \
                       means they all still pass or were already told."
    )]
    async fn project_recheck(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskReadyArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .recheck_project_for(&grant, &args.workflow_id)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Read the latest committed attempt's checks: confirmation says whether \
        Shadows has checked it (none, waiting and for whom, running, passed, not_passed, and the \
        HEAD they ran at); checks holds each row's executor report, outcome, exit code, HEAD and \
        the output of one that did not pass. The notice of a finished task already says this: \
        read it when you need it again."
    )]
    async fn task_checks(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskChecksArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .checks_for(&grant, &args.workflow_id, args.task_number)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "What each attempt of this plan spent: tokens, tool calls and times, \
                       read from the executor's transcript and Shadows' own records; null is \
                       unknown."
    )]
    async fn plan_usage(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskReadyArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .plan_usage_for(&grant, &args.workflow_id)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Ask a task's executor a plain question (why it chose something, \
        what it ran) without changing the task: no attempt, no addition. A busy agent answers \
        when its turn ends. The reply reaches you as \"Reply from task agent · T<n>\"."
    )]
    async fn message_agent(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<MessageAgentArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .message_agent(&grant, &args.workflow_id, args.task_number, args.message)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Send the executor of a task you judged what is missing or must be \
                       extended. The task's committed attempt must be waiting for your \
                       judgment (not marked done). The executor carries on in its own session \
                       as a new attempt, and the addition is recorded on the task; the plan \
                       version does not change and needs no approval. Shadows tells you again \
                       when it ends."
    )]
    async fn task_amend(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskAmendArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .amend(&grant, &args.workflow_id, args.task_number, args.addition)
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "After a task was stopped on its three additions, record what stopped \
                       the work and what the plan should have said. Shadows keeps it with the \
                       task's additions and the commands the executor ran, to improve how \
                       plans are written."
    )]
    async fn task_lessons(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskLessonsArgs>,
    ) -> CallToolResult {
        answer(
            self.core
                .runs()
                .write_lesson(
                    &grant,
                    &args.workflow_id,
                    args.task_number,
                    args.stopped_by,
                    args.plan_should_have_said,
                )
                .await
                .map_err(Refusal::from),
        )
    }

    #[tool(
        description = "Wait for the attempts of the plans you wrote: answers ended with the \
                       reports of attempts that ended (each with its report_id), nothing_yet \
                       when seconds (default 45, at most 50) passed while work still runs, \
                       and none_running at once when nothing of yours runs or waits. Pass \
                       the report_ids you read as ack on the next call, or they are answered \
                       again. It answers reports: an attempt's end (a committed attempt's \
                       only after Shadows has run its checks, so review the commit then), a \
                       conflict, an executor's reply to your question, and a recheck. Each \
                       report says its kind."
    )]
    async fn task_wait(
        &self,
        Extension(grant): Extension<Grant>,
        Parameters(args): Parameters<TaskWaitArgs>,
    ) -> CallToolResult {
        let seconds = args
            .seconds
            .unwrap_or(WAIT_DEFAULT_SECS)
            .min(WAIT_LIMIT_SECS);
        answer(
            self.core
                .runs()
                .author_wait(
                    &grant,
                    &args.ack,
                    std::time::Duration::from_secs(seconds.into()),
                )
                .await
                .map_err(Refusal::from),
        )
    }
}
