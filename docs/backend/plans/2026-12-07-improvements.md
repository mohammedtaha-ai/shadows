# Improvements from the Rasid run Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Status: **proposed**, waiting for Mohammed's approval. Tasks B-285 to B-290 enter
`docs/backend/stages.md` only after it. Branch: `feature/improvements` (from `4345a65d`).

**Goal:** A planner sees whether Shadows has checked an attempt yet and is refused in words that
say so; it reads and edits a large plan in parts, sets one executor for many tasks, and is
stopped from naming paths outside the project; and the person and the planner see what each
attempt spent, read from the executor CLI's own transcript.

**Architecture:** `Runs` owns the confirmation, so it gains a live map of what each waiting
confirmation waits for, a `Confirmation` read beside the check rows, and a second refusal.
`Plans` gains a summary read, a `task_patch` op, path problems and edit warnings. Usage is read,
not stored: `shadows-agent` parses each CLI's transcript file, `Harness` (which holds the CLI
programs and their homes) finds the file, and `Runs` adds up an attempt's window. Adapters
(`shadows-http`, `shadows-mcp`) translate only.

**Tech Stack:** Rust 1.94, SQLx 0.9 (SQLite), axum 0.8, utoipa-axum, rmcp 3.4.1, serde_json.

**Spec:** [executors §4 "What an attempt spent" and §5.4 "The wait is visible"](../specs/2026-11-08-executors-design.md);
[guided MCP tools §6](../specs/2026-11-28-guided-mcp-tools-design.md#6-a-large-plan-read-and-edited-in-parts-mohammed-2026-12-07).
Shared request: [`2026-12-07-improvements.md`](../../shared/requests/2026-12-07-improvements.md).
Source: the Rasid field report (2026-12-06) and Codex's review of it (2026-12-07).

## Global Constraints

- Start at `crates/shadows-core/src/app.rs`. Owners: `Runs` (confirmation, done marks, executor
  choice, usage per attempt), `Plans` (plan reads and edits), `Harness` (CLI programs and their
  homes), `ProjectState` (`next`). No new service, no second way in.
- Usage is never written to Shadows' database: no migration, no column, no cache table.
- The quiet-project rule for confirmation does not change.
- Who a confirmation waits for is in-memory state of `Runs`; nothing new is journaled.
- A transcript that is missing or does not parse gives `null` (unknown), never `0` and never an
  error answer.
- Served type changes wait for the shared request to be `accepted`, then regenerate
  `api/openapi.json` (`UPDATE_OPENAPI=1 cargo test -p shadows --test openapi`).
- Each task updates the contracts of the crates it touches and `docs/codebase/README.md` rows for
  files it adds, in its own commit.
- Tests: Rust behaviour on real git and persisted attempts as `runs_attempts` does; agent
  behaviour only in a live `#[ignore = "live: …"]` test (no new fake-acp test). Run only the
  tests a task names; the full gate runs once before the PR.

## Review Focus

1. **Checks that never ran and checks that failed, together.** One check failed, another has no
   row yet: the refusal is `checks_not_passed` (a failure wins) and names both. Pinned in B-285.
2. **A restart while waiting.** After recovery and before its confirmation runs again, the
   attempt reads `waiting` with `waiting_for: null`, never `running`. Pinned in B-285.
3. **A transcript cut mid-line or rewritten by a newer CLI.** An unparseable line is skipped,
   a file with no usage line reads `tokens: null`; a CLI field renamed reads unknown, not 0.
   Pinned in B-289.
4. **Two attempts on one executor thread.** A check return and an addition are new attempts on
   the same session: each counts only its own window. Pinned in B-289.
5. **`task_patch` of a field to empty.** `set: { reads: [] }` empties reads (given means replace);
   `set: {}` is a problem ("T4: task_patch sets nothing"). Pinned in B-287.

---

## B-285 · The confirmation is visible, and a done mark says which refusal

**Files:**
- Modify: `crates/core-runs/src/model.rs` (`Confirmation`, `ConfirmationState`, `ConfirmationWait`, `AttemptChecks`; `TaskRun.confirmation`)
- Modify: `crates/core-runs/src/checks.rs` (`wait_for_quiet` records the wait; `check_results` → `attempt_checks`)
- Modify: `crates/core-runs/src/lib.rs` (the live map in `inner`; `task` fills `confirmation`)
- Modify: `crates/core-runs/src/planner.rs` (`checks_for` answers `AttemptChecks`)
- Modify: `crates/core-runs/src/error.rs`, `crates/core-runs/src/store/marks.rs`
- Modify: `crates/core-runs/contract.yaml` (`confirmation`, `done_checks`, shapes)
- Modify: `crates/shadows-http/src/runs.rs` (checks route body, 409 description), `crates/shadows-mcp/src/run_tools.rs` (`task_checks` description)
- Modify: `crates/project-state/src/next.rs`, `crates/project-state/contract.yaml`
- Modify: `api/openapi.json` (regenerated)
- Test: `crates/shadows-core/tests/runs_attempts/checks.rs`, `crates/shadows-core/tests/runs_attempts/planner.rs`, `crates/shadows-core/tests/project_state_next.rs`, `crates/shadows/tests/runs_routes.rs`

**Interfaces:**
- Produces in `core-runs` (serde `snake_case`, `utoipa::ToSchema`):
  - `enum ConfirmationState { None, Waiting, Running, Passed, NotPassed }`
  - `enum WaitKind { Executor, Check }`; `struct ConfirmationWait { kind: WaitKind, task: Option<u32> }`
  - `struct Confirmation { state: ConfirmationState, waiting_for: Option<ConfirmationWait>, head: Option<String> }`
  - `struct AttemptChecks { confirmation: Confirmation, checks: Vec<CheckResult> }`
  - `Runs::attempt_checks(&self, id: &AttemptId) -> Result<AttemptChecks, RunsError>` (replaces `check_results` as the public read; HTTP and `checks_for` both call it)
  - `TaskRun.confirmation: Option<Confirmation>`: the latest attempt's when it is `Committed`, else `None`
  - `RunsError::ChecksNotConfirmed { checks: Vec<String> }`, code `checks_not_confirmed`, text
    `"Shadows has not checked this attempt yet: {checks}; wait for its report with task_wait, or mark it done with a reason"`
  - `RunsError::ChecksNotPassed { checks: Vec<String>, head: Option<String> }`, text
    `"checks did not pass at {head}: {checks}; mark it done only with a reason"` (`at an unknown HEAD` when `None`)
- State rule (one private method, `confirmation_of(&self, attempt, rows) -> Confirmation`):
  no due check and no `contract` due → `None`; any row finished not passed (a finished `contract`
  `not_run` excepted, as `put_mark` does) and no row unfinished → `NotPassed`; every due row
  finished passed → `Passed`; a row started and not finished → `Running`; else `Waiting` with
  the live map's entry or `None`. `head` is the last finished row's `head_after`.
- Live map: `inner.confirming: std::sync::Mutex<HashMap<AttemptId, ConfirmationWait>>`.
  `wait_for_quiet` sets `Executor { task }` for the first busy thread's attempt task
  (`RunsStore::running_task_of_thread(thread) -> Option<u32>`; `None` when the thread runs a
  question turn), the lock wait sets `Check { task }` of the attempt holding the project lock
  (keep that attempt's task beside the lock), and `confirm_attempt` removes the entry when it
  returns, on every path.
- `put_mark`: classify each expected check as missing/unfinished or finished-not-passed. Any
  finished-not-passed → `ChecksNotPassed` naming all of both kinds with the latest finished
  `head_after`; else any missing → `ChecksNotConfirmed`.
- `next.rs`: in `ResultPhase::Reporting` for a committed attempt, the `task_wait` step's text
  becomes `"hear the attempt's report; Shadows checks it once T{n}'s executor has finished"`
  (or `"…once T{n}'s check has run"`, or `"…when the project is quiet"` without a task).

- [ ] **Step 1: Write the failing tests**
  - `checks.rs` `a_waiting_confirmation_names_the_busy_executor`: two attempts; B's executor
    thread has a running operation; A committed; `attempt_checks(A).confirmation` is
    `{ state: Waiting, waiting_for: Some({ kind: Executor, task: Some(B's task) }), head: None }`;
    end B's operation; after A's confirmation `state == Passed` and `head == Some(A's commit)`.
  - `checks.rs` `after_a_restart_a_waiting_confirmation_names_no_one`: committed attempt, no
    rows, empty live map → `Waiting`, `waiting_for: None`.
  - `checks.rs` `a_task_with_no_checks_reads_none`.
  - `planner.rs` `done_before_the_checks_ran_is_not_confirmed`: `mark_done` without reason on a
    committed attempt with no rows → `ChecksNotConfirmed { checks: ["T1 build"] }`, code
    `checks_not_confirmed`.
  - `planner.rs` `a_failure_wins_over_a_missing_result`: one row `failed` at HEAD `h`, one
    missing → `ChecksNotPassed { checks: ["T1 build", "T1 test"], head: Some(h) }`.
  - `project_state_next.rs` `a_waiting_confirmation_names_whom_it_waits_for`: the `task_wait`
    step's text names `T2's executor`.
  - `runs_routes.rs` `attempt_checks_answer_their_confirmation`: `GET /api/attempts/{id}/checks`
    JSON has `confirmation.state` and `checks`.
- [ ] **Step 2:** `cargo test -p shadows-core --test runs_attempts checks:: planner::` and
  `--test project_state_next` fail on the missing types.
- [ ] **Step 3:** Implement the types, the live map, `attempt_checks`, `TaskRun.confirmation`,
  the two refusals and the `next` text; switch the HTTP route and `checks_for` to `attempt_checks`.
- [ ] **Step 4:** The commands of Step 2 pass, with `cargo test -p shadows --test runs_routes --test openapi`
  after regenerating `api/openapi.json`.
- [ ] **Step 5:** Commit `feat(backend): B-285 show what a confirmation waits for; two done refusals`.

## B-286 · The agent is told how to wait

**Files:**
- Modify: `crates/shadows-mcp/src/server.rs` (`EXTERNAL_INSTRUCTIONS`)
- Modify: `crates/shadows-mcp/src/external_tools.rs` (`TASK_START`), `crates/shadows-mcp/src/run_tools.rs` (`task_wait` description)
- Modify: `crates/shadows-mcp/src/contract.yaml`
- Test: `crates/shadows/tests/mcp_server.rs`

**Interfaces:**
- `EXTERNAL_INSTRUCTIONS` gains, after its approval sentences:
  `"A task's commit comes before Shadows checks it: do not judge an attempt from project_state or task_runs. Wait with task_wait; it answers once the checks have run, and nothing_yet means call it again. To wait in the background, use the Stop hook Shadows' Settings gives this connection, or POST /api/external/task-wait with this connection's bearer (seconds up to 540)."`
- `TASK_START` replaces "wait for its end with task_wait" by "wait for its report with task_wait (see the instructions for a background wait)".
- `task_wait` description adds "It answers after Shadows has run the attempt's checks."
- A Planner grant's instructions and tools do not change.

- [ ] **Step 1:** `external_instructions_say_how_to_wait` (initialize for an external grant contains
  `"POST /api/external/task-wait"` and `"do not judge an attempt from project_state"`) and
  `planner_instructions_carry_no_external_wait` in `mcp_server.rs`.
- [ ] **Step 2:** `cargo test -p shadows --test mcp_server` fails.
- [ ] **Step 3:** Change the three texts.
- [ ] **Step 4:** `cargo test -p shadows --test mcp_server --test mcp_tools` passes.
- [ ] **Step 5:** Commit `feat(backend): B-286 tell an external agent how to wait for a report`.

## B-287 · A large plan read in summary, a task patched by field

**Files:**
- Modify: `crates/core-plans/src/model.rs` (`PlanSummary`, `TaskSummary`), `crates/core-plans/src/lib.rs` (`summary_for`)
- Modify: `crates/core-plans/src/ops.rs` (`PlanOp::TaskPatch`, `TaskFields`), `crates/core-plans/contract.yaml`
- Modify: `crates/shadows-mcp/src/plan_tools.rs` (`summary` on `PlanArgs`; `plan_edit` schema text)
- Modify: `api/openapi.json` (regenerated: `PlanOp` is served)
- Test: `crates/core-plans/tests/workflow_rules.rs`, `crates/shadows/tests/planner_mcp.rs`

**Interfaces:**
- `struct TaskSummary { number: u32, title: String, reads: usize, writes: usize, acceptance: usize }`
- `struct PlanSummary { id, plan_id, version, revision, state, plan_state, title, goal, links: Vec<Link>, blockers: Vec<Problem>, tasks: Vec<TaskSummary> }` (types as on `Plan`)
- `impl From<&Plan> for PlanSummary`; `Plans::summary_for(&self, grant, named, project) -> Result<PlanSummary, PlansError>` calls `get_for` and converts (one scope rule; add the pair to the contract's `agreements`).
- `PlanArgs.summary: Option<bool>`; `workflow_get` answers `summary_for` when `Some(true)`.
  Description adds: "On a large plan pass summary: true and read tasks with task_get."
- `PlanOp::TaskPatch { number: u32, set: TaskFields }`;
  `struct TaskFields { title: Option<String>, goal: Option<String>, reads: Option<Vec<String>>, writes: Option<Vec<String>>, acceptance: Option<Vec<AcceptanceItem>>, contract: Option<TaskContract> }`
  (`#[serde(default, deny_unknown_fields)]`). `object()` is `Object::Task(number)`. Applying it
  on a task that does not exist is the problem `"T{n} does not exist"`; with every field `None`
  it is `"T{n}: task_patch sets nothing"`. `changed_tasks` and `summary` count it as an update.

- [ ] **Step 1:** In `workflow_rules.rs`: `task_patch_replaces_only_the_fields_it_sets` (reads
  changed, writes, goal and contract unchanged), `task_patch_to_an_empty_list_empties_it`,
  `task_patch_of_nothing_is_a_problem`, `task_patch_of_a_missing_task_is_a_problem`,
  `task_patch_and_task_update_of_one_task_in_one_batch_are_refused`. In `planner_mcp.rs`:
  `workflow_get_summary_lists_tasks_without_their_content` (no `contract`, `steps` or
  `acceptance` key under `tasks`; `tasks[0].acceptance` is a count).
- [ ] **Step 2:** `cargo test -p core-plans --test workflow_rules` and `cargo test -p shadows --test planner_mcp` fail.
- [ ] **Step 3:** Implement the types, the op and the read.
- [ ] **Step 4:** Both pass, with `cargo test -p shadows --test openapi` after regenerating.
- [ ] **Step 5:** Commit `feat(backend): B-287 summary plan read and task_patch`.

## B-288 · Paths stay in the project; missing reads warn; returns say `()`; one executor for many tasks

**Files:**
- Modify: `crates/core-plans/src/rules.rs` (path problem), `crates/core-plans/src/task_contract.rs` (return text, schema doc on `returns`)
- Modify: `crates/core-plans/src/lib.rs` (`edit` computes warnings through `present_files`), `crates/core-plans/src/model.rs` (`EditOutcome.warnings`)
- Modify: `crates/core-plans/contract.yaml`
- Modify: `crates/core-runs/src/planner.rs` (`set_executor_for` takes tasks), `crates/core-runs/contract.yaml`
- Modify: `crates/shadows-mcp/src/run_tools.rs` (`SetExecutorArgs.task_numbers`), `crates/shadows-mcp/src/contract.yaml`
- Modify: `api/openapi.json` (regenerated: `EditOutcome`)
- Test: `crates/core-plans/tests/workflow_rules.rs`, `crates/core-plans/tests/task_contract.rs`, `crates/shadows-core/tests/runs_attempts/executor_choice.rs`, `crates/shadows/tests/planner_mcp.rs`

**Interfaces:**
- Edit problem, for each `reads`/`writes` entry `p` of a task: `p` starts with `/`, contains `\`
  or `:`, or has a `..` part → `"T{n} {reads|writes} `{p}` leaves the project"`.
- `EditOutcome.warnings: Vec<String>`: for each exact `reads` path (no `*`, `?`, `[`) of a task the
  batch adds or changes, not in `present_files` and not in any task's `writes` of this version →
  `"T{n} reads `{p}`, which is not in the project and no task of this plan writes it"`. When the
  file list cannot answer, no warning. `present_files` gains those paths in its query.
- Return text: `"`{id}` needs a return type; write {\"type_name\": \"()\"} for one that returns nothing"`;
  the `returns` field doc: "What it answers: `()` for nothing; null for a class."
- `Runs::set_executor_for(&self, grant, workflow, tasks: &[u32], input: ExecutorInput) -> Result<Vec<ExecutorChoice>, RunsError>`:
  every task checked to exist in the newest version before any save; one missing →
  `NotFound` and nothing saved; then `save_executor` per task in task order.
  `SetExecutorArgs.task_numbers: Vec<u32>` (non-empty) replaces `task_number`.

- [ ] **Step 1:** `a_path_that_leaves_the_project_is_a_problem` (four forms: `/etc/x`, `C:/x`,
  `a\\b`, `../x`), `a_missing_exact_read_warns_and_a_pattern_does_not`,
  `a_read_another_task_writes_does_not_warn`, `a_function_without_a_return_names_the_spelling`,
  `one_call_sets_the_executor_of_many_tasks`, `an_unknown_task_saves_no_choice`.
- [ ] **Step 2:** The four test commands of **Files** fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** They pass, with `cargo test -p shadows --test openapi` after regenerating.
- [ ] **Step 5:** Commit `feat(backend): B-288 path problems, read warnings, returns spelling, executor for many tasks`.

## B-289 · What an attempt spent, read from the CLI's transcript

**Files:**
- Create: `crates/shadows-agent/src/transcript.rs` (one job: reading a CLI's session file into usage)
- Modify: `crates/shadows-agent/src/lib.rs` (module and re-exports)
- Modify: `crates/core-harness/src/lib.rs` (`transcript`), `crates/core-harness/contract.yaml`
- Create: `crates/core-runs/src/usage.rs` (one job: adding up attempts' usage)
- Modify: `crates/core-runs/src/lib.rs`, `crates/core-runs/src/model.rs`, `crates/core-runs/contract.yaml`
- Modify: `crates/shadows-http/src/runs.rs`, `crates/shadows-http/src/routes/core.rs`, `crates/shadows-http/src/contract.yaml`
- Modify: `crates/shadows-mcp/src/run_tools.rs` (`plan_usage`), `crates/core-grants/src/tools.rs` (tool lists), `crates/shadows-mcp/src/contract.yaml`
- Modify: `docs/codebase/README.md`, `api/openapi.json`
- Test: `crates/shadows-agent/tests/transcript.rs` (new), `crates/shadows-core/tests/runs_attempts/usage.rs` (new, `mod usage;` in `runs_attempts.rs`), `crates/shadows/tests/runs_routes.rs`, `crates/shadows/tests/runs_routes/live.rs`

**Interfaces:**
- In `shadows-agent::transcript` (no free `pub fn`):
  - `pub struct Transcript { kind: TranscriptKind, path: PathBuf }`; `pub enum TranscriptKind { Claude, Codex }`
  - `Transcript::claude(config_dir: &Path, cwd: &Path, session: &str) -> Transcript`: path
    `<config_dir>/projects/<cwd with every char not [A-Za-z0-9] replaced by '-'>/<session>.jsonl`
  - `Transcript::codex(home: &Path, session: &str) -> Option<Transcript>`: the one file
    `<home>/sessions/**/rollout-*-<session>.jsonl`
  - `Transcript::spent(&self, from: &str, to: Option<&str>) -> Spent` over lines whose
    `timestamp` (RFC 3339) is `>= from` and `< to`. A missing or unreadable file gives
    `Spent { tokens: None, tool_calls: None }`; a read file with no usage line in the window gives
    `tokens: None`; `tool_calls` of a read file is its count, 0 included.
  - `pub struct Spent { pub tokens: Option<Tokens>, pub tool_calls: Option<u32> }`;
    `pub struct Tokens { pub input: u64, pub output: u64, pub cache_read: u64, pub cache_write: u64 }` (serde, ToSchema)
  - Claude lines: `type == "assistant"`; usage is `message.usage`, kept once per `message.id`
    (the last line of that id wins): `input_tokens`, `output_tokens`,
    `cache_read_input_tokens`, `cache_creation_input_tokens`. Tool calls: distinct `id`s of
    `message.content[]` items with `type == "tool_use"`.
  - Codex lines: `type == "event_msg"` with `payload.type == "token_count"`: add
    `payload.info.last_token_usage`; `input = input_tokens - cached_input_tokens`,
    `cache_read = cached_input_tokens`, `cache_write = cache_write_input_tokens`,
    `output = output_tokens`. Tool calls: `type == "response_item"` whose `payload.type` ends in `_call`.
- `Harness::transcript(&self, harness: &str, cwd: &Path, session: &str) -> Option<Transcript>`:
  `claude-code` → `Transcript::claude` with the executor's config folder (`CLAUDE_CONFIG_DIR` the
  executor runs with, else `<home>/.claude` from `HOME`, else `USERPROFILE`); `codex` →
  `Transcript::codex` with the `CodexProgram`'s home; else `None`.
- In `core-runs` (serde, ToSchema):
  - `struct AttemptUsage { attempt_id: AttemptId, number: u32, spent: Spent, work_seconds: Option<u64>, check_wait_seconds: Option<u64>, check_seconds: Option<u64> }`
  - `struct TaskUsage { task: u32, attempts: Vec<AttemptUsage> }`; `struct PlanUsage { tasks: Vec<TaskUsage>, total: Spent }`
  - `Runs::plan_usage(&self, workflow: &WorkflowId, version: i64) -> Result<PlanUsage, RunsError>` and
    `Runs::plan_usage_for(&self, grant: &Grant, workflow: &WorkflowId) -> Result<PlanUsage, RunsError>` (scope as `checks_for`, then the same method).
  - An attempt's window: `[started_at, next attempt on the same thread's started_at)`, open when
    it is the thread's last. Session: the thread's `harness_session_id` (through `Threads`); no
    session → `Spent { None, None }`. `work_seconds = ended_at - started_at`;
    `check_wait_seconds = min(check started_at) - ended_at`; `check_seconds = max(finished_at) - min(started_at)`;
    each `None` when a time is missing. `total` adds every known `Tokens` and `tool_calls`; it is
    `None` only when no attempt is known.
- HTTP: `GET /api/workflows/{workflow}/versions/{version}/usage` → `PlanUsage` (404 as `progress`).
- MCP: `plan_usage { workflow_id }` for Planner and external grants: "What each attempt of this
  plan spent: tokens, tool calls and times, read from the executor's transcript; null is unknown."

- [ ] **Step 1: Write the failing tests**
  - `transcript.rs`: `claude_usage_counts_each_message_once` (two lines of one `message.id`, one
    of another; tokens are the last line of each id summed), `claude_counts_tool_uses`,
    `codex_usage_adds_last_token_usage_and_splits_cached`, `codex_counts_calls`,
    `a_window_keeps_only_its_lines`, `a_missing_file_is_unknown`,
    `a_broken_line_is_skipped`, `claude_path_encodes_the_folder`
    (`C:\work\rasid` → `C--work-rasid`). Fixture lines are written in the test with the shapes above.
  - `usage.rs`: `each_attempt_counts_only_its_window` (two attempts on one thread, a transcript
    file under a temp `CLAUDE_CONFIG_DIR` with lines in both windows), `times_come_from_the_attempt_and_its_checks`,
    `an_attempt_with_no_transcript_is_unknown_and_the_total_skips_it`.
  - `runs_routes.rs`: `plan_usage_is_served`.
  - `runs_routes/live.rs` `#[ignore = "live: Claude subscription"]`
    `live_an_executors_usage_reads_from_its_transcript`: a real executor attempt; `plan_usage`
    gives `tokens.output > 0` and `tool_calls > 0`.
- [ ] **Step 2:** `cargo test -p shadows-agent --test transcript` and `cargo test -p shadows-core --test runs_attempts usage::` fail.
- [ ] **Step 3:** Implement the reader, `Harness::transcript`, `Runs::plan_usage`, the route and the tool.
- [ ] **Step 4:** Step 2 passes, with `cargo test -p shadows --test runs_routes --test openapi --test codemap`;
  then the live test with `-- --ignored live_an_executors_usage`.
- [ ] **Step 5:** Commit `feat(backend): B-289 what an attempt spent, from the executor's transcript`.

## B-290 · Acceptance: the Rasid gaps, live

**Owner:** Mohammed with the controller; no code.

Run, on a fresh `testing` project through `shadows serve`, an external Claude Code and the browser:
1. Two tasks started together; while one runs, the other's checks read "waiting for T<n>'s
   executor" in `task_checks` and on the task page; `task_done` before them answers
   `checks_not_confirmed`.
2. The agent waits with `task_wait` (or the Stop hook), not by polling.
3. `workflow_get` with `summary: true` on a plan of 8 or more tasks; one `task_patch`; one
   `task_executor_set` for every task.
4. A `reads` path outside the project is refused; a missing one warns.
5. `plan_usage` and the task page show tokens, tool calls and times that match the executor's
   own transcript (summed by hand for one attempt).

**Done when:** `docs/evidence/<date>-improvements-live.md` records the five runs and their findings.
