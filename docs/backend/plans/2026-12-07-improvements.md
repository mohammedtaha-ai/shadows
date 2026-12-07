# Improvements from the Rasid run Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Status: **approved** by Mohammed on 2026-12-07, after three Codex reviews. Its tasks B-285 to
B-290 are in `docs/backend/stages.md`. Branch: `feature/improvements` (from `4345a65d`).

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
4. **Two attempts and a question on one executor thread.** A check return and an addition are
   new attempts on the same session, and a question is another turn there: each attempt counts
   only its own operation, a question counts in none. Pinned in B-289.
5. **`task_patch` of a field to empty.** `set: { reads: [] }` empties reads (given means replace);
   `set: {}` is a problem ("T4: task_patch sets nothing"). Pinned in B-287.
6. **A page open while the checks start.** The checks panel moves `waiting → running → passed`
   with no reload. Pinned in B-285 (the event) and F-166 (the panel).
7. **A `contract` check that could not run.** It ends the wait; the attempt never stays
   `waiting`. Pinned in B-285.

---

## B-285 · The confirmation is visible, and a done mark says which refusal

**Files:**
- Modify: `crates/core-runs/src/model.rs` (`Confirmation`, `ConfirmationState`, `ConfirmationWait`, `AttemptChecks`; `TaskRun.confirmation`)
- Modify: `crates/core-runs/src/checks.rs` (`wait_for_quiet` records the wait; the lock's holder; `check_results` → `attempt_checks`)
- Modify: `crates/core-runs/src/recheck.rs` (a batch sets and clears `Holder::Recheck` around the lock)
- Modify: `crates/core-runs/src/store/mod.rs` (`task_of_thread`, beside the other attempt reads)
- Modify: `crates/core-runs/src/lib.rs` (the live map in `inner`; `task` fills `confirmation`)
- Modify: `crates/core-runs/src/planner.rs` (`checks_for` answers `AttemptChecks`)
- Modify: `crates/core-runs/src/error.rs`, `crates/core-runs/src/store/marks.rs`
- Modify: `crates/core-runs/contract.yaml` (`confirmation`, `done_checks`, shapes)
- Modify: `crates/shadows-http/src/runs.rs` (checks route body, 409 description), `crates/shadows-mcp/src/run_tools.rs` (`task_checks` description)
- Modify: `crates/project-state/src/next.rs`, `crates/project-state/contract.yaml`
- Modify: `api/openapi.json` (regenerated)
- Modify: `crates/core-runs/src/store/checks.rs` (`start_check` journals progress)
- Test: `crates/shadows-core/tests/runs_attempts/checks.rs`, `crates/shadows-core/tests/runs_attempts/planner.rs`, `crates/shadows-core/tests/runs_attempts/progress_events.rs`, `crates/shadows-core/tests/project_state_next.rs`, `crates/shadows/tests/runs_routes.rs`

**Interfaces:**
- Produces in `core-runs` (serde `snake_case`, `utoipa::ToSchema`):
  - `enum ConfirmationState { None, Waiting, Running, Passed, NotPassed }`
  - `enum WaitKind { Executor, Check, Recheck }`; `struct ConfirmationWait { kind: WaitKind, task: Option<u32> }`
  - `struct Confirmation { state: ConfirmationState, waiting_for: Option<ConfirmationWait>, head: Option<String> }`
  - `struct AttemptChecks { confirmation: Confirmation, checks: Vec<CheckResult> }`
  - `Runs::attempt_checks(&self, id: &AttemptId) -> Result<AttemptChecks, RunsError>` (replaces `check_results` as the public read; HTTP and `checks_for` both call it)
  - `TaskRun.confirmation: Option<Confirmation>`: the latest attempt's when it is `Committed`, else `None`
  - `RunsError::ChecksNotConfirmed { checks: Vec<String> }`, code `checks_not_confirmed`, text
    `"Shadows has not checked this attempt yet: {checks}; wait for its report with task_wait, or mark it done with a reason"`
  - `RunsError::ChecksNotPassed { checks: Vec<String>, head: String }` (see `HeadLine` below)
- State rule (one private method, `confirmation_of(&self, attempt, rows, live) -> Confirmation`),
  first match wins:
  1. No due check and no `contract` due → `None`.
  2. Every due check has a finished row (`finished_at` set) → `NotPassed` when one of them is
     not `passed`, else `Passed`. A finished `contract` row with outcome `not_run` is not a
     failure (as `put_mark` reads it); the row itself still reads `not_run`. Finished results
     win over the live map, so a read between the last finish and the map's clearing is final.
  3. The live map says `Running` → `Running`.
  4. Otherwise → `Waiting`, with the live map's wait or `None`. This covers a due check with no
     row, a row `task_report` wrote with neither `started_at` nor `finished_at`, and a row started
     and not finished that a restart left (before recovery reaches it).
- `head`: `Some(h)` only when every finished row has `head_before == head_after == h`, the same
  `h` for all; otherwise `None`. `CheckResult` already carries `head_before` and `head_after`;
  the screen shows a row's own `head_before → head_after` when they differ.
- One private `HeadLine::of(rows) -> String` spells it for text: `"at abc1234"` (one HEAD),
  `"at several HEADs"`, or `"at an unknown HEAD"` (no finished row). `ChecksNotPassed` and
  `project_state` use it; each name in `checks` adds `" (abc1234 → def5678)"` for a row whose HEAD
  moved during its run.
- `start_check` journals `TaskProgressChanged` for the attempt (`attempt_progress_in`) in the
  same write that records the row's start, as `finish_check` already does.
- Whom a wait names changes when another attempt's turn ends or its check finishes; those
  events name the other attempt, so the web refreshes every waiting checks read of the project on
  them (F-166). Runs writes nothing for it.
- Live map: `inner.confirming: std::sync::Mutex<HashMap<AttemptId, Live>>`, private
  `enum Live { Quiet(Option<u32>), Lock, Running }`, plus `inner.check_holders:
  std::sync::Mutex<HashMap<ProjectId, Holder>>`, private `enum Holder { Task(u32), Recheck }`, set
  right after the project's check lock is taken (by `confirm_attempt`, by a recheck batch) and
  removed right before it is released.
  - `wait_for_quiet` sets `Live::Quiet(task)` on **each pass** of its once-a-second loop, for
    that pass's first busy thread, so the task named is always the one busy now; `task` from
    `RunsStore::task_of_thread(thread) -> Option<u32>`:
    `SELECT task FROM run_attempts WHERE thread_id=? ORDER BY started_at, id LIMIT 1` (an
    executor thread serves one task; a Planner or question thread has no row → `None`).
  - Before taking the lock, `confirm_attempt` sets `Live::Lock`. Who holds the lock is **not
    copied** into the entry: `confirmation_of` reads `check_holders` for the attempt's project at
    the time of the read, so when T2 releases and T3 takes the lock before T1, the next read
    names T3. `Holder::Task(n)` → `{ kind: Check, task: Some(n) }`; `Holder::Recheck` →
    `{ kind: Recheck, task: None }`; no holder at that moment (between one release and the next
    take) → `{ kind: Check, task: None }`.
  - `Live::Quiet(task)` reads `{ kind: Executor, task }`.
  - Once it holds the lock and the second quiet wait passed, `Live::Running`.
  - `confirm_attempt` removes the entry on every return path (a guard type whose `Drop` removes
    it, so an early `?` cannot leave it).
- `WaitKind` gains `Recheck` (a project recheck holds the lock: up to minutes in `testing8`).
- `put_mark`: classify each expected check as finished-not-passed, or without a finished row.
  Any finished-not-passed → `ChecksNotPassed { checks, head: HeadLine::of(rows) }` naming both
  kinds; else any without a finished row → `ChecksNotConfirmed`. `ChecksNotPassed.head` becomes a
  `String` (the spelled line), its text `"checks did not pass {head}: {checks}; mark it done only
  with a reason"`.
- `next.rs`: in `ResultPhase::Reporting` for a committed attempt, the `task_wait` step's text
  becomes `"hear the attempt's report; Shadows checks it once T{n}'s executor has finished"`
  (or `"…once T{n}'s check has run"`, `"…once the project recheck ends"`, or `"…when the
  project is quiet"` without a task).

- [ ] **Step 1: Write the failing tests**
  - `checks.rs` `a_waiting_confirmation_names_the_busy_executor`: two attempts; B's executor
    thread has a running operation; A committed; `attempt_checks(A).confirmation` is
    `{ state: Waiting, waiting_for: Some({ kind: Executor, task: Some(B's task) }), head: None }`;
    end B's operation; after A's confirmation `state == Passed` and `head == Some(A's commit)`.
  - `checks.rs` `after_a_restart_a_waiting_confirmation_names_no_one`: committed attempt, no
    rows, empty live map → `Waiting`, `waiting_for: None`; the same with one row started and not
    finished (as a restart leaves it) → still `Waiting`, never `Running`.
  - `checks.rs` `a_task_with_no_checks_reads_none`.
  - `checks.rs` `a_contract_check_that_could_not_run_still_ends_the_wait`: the only due check is
    `contract`, finished `not_run` → `Passed`, its row `not_run`.
  - `checks.rs` `checks_at_two_heads_name_no_single_head`: two finished rows with different
    `head_after` → `head: None`; each row keeps its own.
  - `progress_events.rs` `a_check_starting_journals_progress`: `start_check` journals one
    `TaskProgressChanged` for the attempt.
  - `planner.rs` `done_before_the_checks_ran_is_not_confirmed`: `mark_done` without reason on a
    committed attempt with no rows → `ChecksNotConfirmed { checks: ["T1 build"] }`, code
    `checks_not_confirmed`.
  - `planner.rs` `a_failure_wins_over_a_missing_result`: one row `failed` at HEAD `h`, one
    missing → `ChecksNotPassed { checks: ["T1 build", "T1 test"], head: "at h7" }` (h's first 7).
  - `planner.rs` `a_head_that_moved_during_a_check_is_named`: one row failed with
    `head_before != head_after` → its name ends `" (a → b)"` and `head` is `"at several HEADs"`.
  - `checks.rs` `a_report_row_without_a_start_reads_waiting`: the rows `task_report` writes,
    before any confirmation → `Waiting`.
  - `checks.rs` `finished_results_win_over_the_live_map`: every row finished, live map still
    `Running` → `Passed`.
  - `checks.rs` `the_wait_names_the_lock_holder_of_the_moment`: three committed attempts T1, T2,
    T3 of one project; T2 holds the check lock with a slow check (`git -c alias.pause=!sleep 3
    pause`, the pattern `checks.rs` already uses), T1 and T3 wait on it (T3 committed first, so
    it takes the lock next): T1 reads `{ Check, Some(2) }`; T2 releases, T3 takes the lock first: T1's next read is
    `{ Check, Some(3) }` with no event written for T1.
  - `checks.rs` `a_recheck_holding_the_lock_is_named`: a recheck batch holds the project's check
    lock; a committed attempt → `Waiting({ kind: Recheck, task: None })`.
  - `checks.rs` `an_early_error_clears_the_live_entry`: `confirm_attempt` fails on a missing
    folder → no entry left in the live map (reads `Waiting` with no one named).
  - `project_state_next.rs` `a_waiting_confirmation_names_whom_it_waits_for`: the `task_wait`
    step's text names `T2's executor`.
  - `runs_routes.rs` `attempt_checks_answer_their_confirmation`: `GET /api/attempts/{id}/checks`
    JSON has `confirmation.state` and `checks`.
- [ ] **Step 2:** `cargo test -p shadows-core --test runs_attempts` (the whole target: Cargo takes one test-name filter
  before `--`, so `checks:: planner::` cannot be given together) and
  `cargo test -p shadows-core --test project_state_next` fail on the missing types.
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
  `"A task's commit comes before Shadows checks it: do not judge an attempt from project_state or task_runs. Wait with task_wait: it answers reports, each with its kind: an attempt's end (a committed attempt's only after Shadows has checked it, so review the commit then), a conflict, an executor's reply to your question, a recheck; nothing_yet means call it again. To wait in the background, use the Stop hook Shadows' Settings gives this connection, or POST /api/external/task-wait with this connection's bearer (seconds up to 540)."`
- `TASK_START` replaces "wait for its end with task_wait" by "wait for its report with task_wait (see the instructions for a background wait)".
- `task_wait` description adds: "It answers reports: an attempt's end (a committed attempt's
  only after Shadows has run its checks, so review the commit then), a conflict, an executor's
  reply to your question, and a recheck. Each report says its kind."
- A Planner grant's instructions and tools do not change.

- [ ] **Step 1:** `external_instructions_say_how_to_wait` (initialize for an external grant contains
  `"POST /api/external/task-wait"` and `"do not judge an attempt from project_state"`),
  `task_wait_says_which_reports_it_answers` (its description and the external instructions
  both name conflict, reply and recheck)
  and `planner_instructions_carry_no_external_wait` in `mcp_server.rs`.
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
  (`#[serde(default, deny_unknown_fields)]`). `contract` alone is
  `Option<Option<TaskContract>>` (deserialized with `serde_with::rust::double_option`, or a
  private deserializer if `serde_with` is not already a dependency): absent keeps the contract,
  `null` removes it, a value replaces it. Every other field: absent keeps, a value replaces,
  `null` is refused by serde. Serializing keeps the difference (`skip_serializing_if =
  "Option::is_none"` on the outer `Option`; `Some(None)` writes `null`), because `plan_edit`'s
  command fingerprint is the JSON of its ops (`crates/core-plans/src/lib.rs`, `edit`): a patch
  without `contract` and one with `contract: null` are two different commands.
  `object()` is `Object::Task(number)`. Applying it
  on a task that does not exist is the problem `"T{n} does not exist"`; with every field `None`
  it is `"T{n}: task_patch sets nothing"`. `changed_tasks` and `summary` count it as an update.

- [ ] **Step 1:** In `workflow_rules.rs`: `task_patch_replaces_only_the_fields_it_sets` (reads
  changed, writes, goal and contract unchanged), `task_patch_to_an_empty_list_empties_it`,
  `task_patch_of_nothing_is_a_problem`, `task_patch_of_a_missing_task_is_a_problem`,
  `task_patch_without_contract_keeps_it_and_null_removes_it`,
  `task_patch_round_trips_absent_and_null_contract` (serialize then deserialize each: unchanged),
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
- Modify: `crates/core-runs/src/planner.rs` (`set_executor_for` takes tasks), `crates/core-runs/src/executor_choice.rs`, `crates/core-runs/src/store/executor_choice.rs` (one write for many tasks), `crates/core-runs/contract.yaml`
- Modify: `crates/shadows-mcp/src/run_tools.rs` (`SetExecutorArgs`), `crates/shadows-mcp/src/contract.yaml`
- Modify: `crates/project-state/src/next.rs`, `crates/project-state/contract.yaml`
- Modify: `api/openapi.json` (regenerated: `EditOutcome`)
- Test: `crates/core-plans/tests/workflow_rules.rs`, `crates/core-plans/tests/task_contract.rs`, `crates/shadows-core/tests/runs_attempts/executor_choice.rs`, `crates/shadows-core/tests/project_state_next.rs`, `crates/shadows/tests/planner_mcp.rs`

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
  one command `run.executor_set` whose params carry `tasks` sorted and without repeats (the
  fingerprint), so a retry with the same `command_id` replays every choice. Order, as
  `save_executor` already does it (`crates/core-runs/src/executor_choice.rs`): first the early
  replay read (`replay_executor_save`), so a call whose write committed and whose answer was lost
  answers the saved choices even when the catalog is down now; then the harness and the catalog,
  once; then one write
  (`RunsStore::record_executor_saves(command, workflow, tasks, input, grant)`, which replaces
  `record_executor_save`; the single-task Settings route calls it with one task): replay first;
  `Grants::check_live_in` once; `target_in` for every task, and any task not in the newest
  version, or whose target moved since the check, is `NotFound` with nothing written; then each
  choice is written in task order. A version replaced or a grant revoked between the read and
  the write writes nothing.
- `SetExecutorArgs { command_id: String, workflow_id, task_numbers: Vec<u32> (non-empty), harness, model, effort }`:
  `task_numbers` replaces `task_number` with no alias (Mohammed: no back-compat; an MCP client
  reads the tool's schema each session), and `command_id` is the caller's, as every other MCP
  write takes it; `set_executor_for` takes it instead of generating `planner-executor-<id>`.
  The same `command_id` with the same tasks and choice replays; with another choice or other
  tasks it is `CommandConflict`.
- `project_state.next` names the new arguments in the same commit: its `task_executor_set` step's
  `needs` is `{ "workflow_id", "task_numbers": [n] }` (`crates/project-state/src/next.rs`,
  `task_steps`), and the tool's description tells the agent to pass every task that takes the
  same executor in one call.

- [ ] **Step 1:** `a_path_that_leaves_the_project_is_a_problem` (four forms: `/etc/x`, `C:/x`,
  `a\\b`, `../x`), `a_missing_exact_read_warns_and_a_pattern_does_not`,
  `a_read_another_task_writes_does_not_warn`, `a_function_without_a_return_names_the_spelling`,
  `one_call_sets_the_executor_of_many_tasks`, `an_unknown_task_saves_no_choice`,
  `a_revoked_grant_between_check_and_write_saves_no_choice` (the store's `save_gate` holds the
  write; revoke; release: nothing written), `a_retry_of_a_batch_replays_it`,
  `a_retry_replays_even_when_the_catalog_is_down` (save, then make the catalog unavailable, then
  the same call: the saved choices, no catalog error), and in
  `planner_mcp.rs` `task_executor_set_replays_by_command_id` (the same call twice over MCP: one
  saved set) and `task_executor_set_with_another_choice_conflicts`; in `project_state_next.rs`
  `the_executor_step_names_task_numbers`.
- [ ] **Step 2:** The four test commands of **Files** fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** They pass, with `cargo test -p shadows --test openapi` after regenerating.
- [ ] **Step 5:** Commit `feat(backend): B-288 path problems, read warnings, returns spelling, executor for many tasks`.

## B-289 · What an attempt spent, read from the CLI's transcript

**Files:**
- Create: `crates/shadows-agent/src/transcript.rs` (one job: reading a CLI's session file into usage)
- Modify: `crates/shadows-agent/src/lib.rs` (module and re-exports)
- Modify: `crates/shadows-agent/src/codex/mapping.rs` (its "count only when the running total grew"
  rule moves into `CodexTally`, which the live mapping and the transcript reader both feed),
  `crates/shadows-agent/src/codex/prompt.rs` (a turn's tally starts from the session's `last_total`)
- Modify: `crates/shadows-agent/Cargo.toml` (`time = { workspace = true }`: infrastructure, to
  compare RFC 3339 times; already in the workspace)
- Modify: `crates/core-harness/src/lib.rs` (`transcript`, `live_session_id`), `crates/core-harness/contract.yaml`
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
  - `Transcript::codex(home: &Path, session: &str) -> Option<Transcript>`: the one file under
    `<home>/sessions/<yyyy>/<mm>/<dd>/` whose name ends `-<session>.jsonl` (std `read_dir`, three
    levels, newest year first; no glob crate). The session is Codex's thread id, which names the
    rollout file (`rollout-2026-11-29T22-07-54-01a228b4-….jsonl` in `codex-home`).
  - `Transcript::spent(&self, from: i128, to: Option<i128>) -> Spent`, times as nanoseconds
    since the Unix epoch, over lines whose `timestamp` parses as RFC 3339
    (`time::format_description::well_known::Rfc3339`, then `unix_timestamp_nanos`) and is
    `>= from` and `< to`; a line with no or a bad `timestamp` is skipped. Runs turns its stored
    times into nanoseconds with `Storage::instant` (`crates/core-db/src/lib.rs`), which already
    does this for stored rows whatever their fraction width; it never parses times itself. The file is read line by line
    (`BufRead::lines`), never whole into memory: a Codex session reached 1.1M tokens in 29
    requests in `testing9`. A missing or unreadable file gives
    `Spent { tokens: None, tool_calls: None }`; a read file with no usage line in the window gives
    `tokens: None`; `tool_calls` of a read file is its count, 0 included.
  - `pub struct Spent { pub tokens: Option<Tokens>, pub tool_calls: Option<u32> }`;
    `pub struct Tokens { pub input: u64, pub output: u64, pub cache_read: u64, pub cache_write: u64 }` (serde, ToSchema)
  - Claude lines: `type == "assistant"`; usage is `message.usage`, kept once per `message.id`
    (the last line of that id wins): `input_tokens`, `output_tokens`,
    `cache_read_input_tokens`, `cache_creation_input_tokens`. Tool calls: distinct `id`s of
    `message.content[]` items with `type == "tool_use"`.
  - Codex lines: `type == "event_msg"` with `payload.type == "token_count"` and a non-null
    `payload.info`. A line counts only when `info.total_token_usage.total_tokens` is greater than
    the last counted one: Codex can write the same counts again when only its rate limits change
    (openai/codex#14489), and our live mapping already guards this way
    (`crates/shadows-agent/src/codex/mapping.rs`, `update`). That rule becomes one private
    `CodexTally { last_total: Option<u64>, sum: Counts }` with
    `fn add(&mut self, total: u64, last: Counts)`, used by the live mapping (camelCase fields of
    `thread/tokenUsage/updated`) and by the reader (snake_case fields of the rollout): one rule,
    two field spellings. **The live path keeps `last_total` across turns of one session:** today
    each turn starts from `TurnTokens::default()` (`crates/shadows-agent/src/codex/prompt.rs`,
    where `state.active` is built), so a first update of turn 2 that repeats turn 1's running
    total would be counted live and not by the reader. The connection's `State` gains
    `last_total: Option<u64>`; a turn's tally starts from it and writes it back when the turn
    ends. A new process (a resumed session) starts at `None`, where the reader knows the file's
    earlier lines: there the live figure may count one repeated request more. Attempt usage is
    always the reader's; the live figure feeds only what Turns records today. A counted line adds `info.last_token_usage`:
    `input = input_tokens - cached_input_tokens`, `cache_read = cached_input_tokens`,
    `cache_write = cache_write_input_tokens` (0 when absent), `output = output_tokens`.
    The lines before the window still feed `last_total`, so a repeat at the window's edge is not
    counted. Tool calls: `type == "response_item"` whose `payload.type` ends in `_call`.
- `Harness::transcript(&self, harness: &str, cwd: &Path, session: &str) -> Option<Transcript>`:
  `claude-code` → `Transcript::claude` with the config folder the executor's process runs with:
  the `CLAUDE_CONFIG_DIR` of the `ProcessSpec` env Harness built for it (an isolation profile
  sets one; an executor today has none), else `<USERPROFILE>\.claude` on Windows and
  `<HOME>/.claude` elsewhere, read from the daemon's environment as `claude.rs`'s `INHERITED`
  passes it; `codex` → `Transcript::codex` with the `CodexProgram`'s home; else `None`. `cwd` is
  the project folder the executor ran in (the attempt's project, through `Projects`).
- In `core-runs` (serde, ToSchema):
  - `struct AttemptUsage { attempt_id: AttemptId, number: u32, spent: Spent, partial: bool, work_seconds: Option<u64>, check_wait_seconds: Option<u64>, check_seconds: Option<u64> }`
  - `struct TaskUsage { task: u32, attempts: Vec<AttemptUsage> }`; `struct PlanUsage { tasks: Vec<TaskUsage>, total: Spent, partial: bool, unknown: u32 }`
  - `Runs::plan_usage(&self, workflow: &WorkflowId, version: i64) -> Result<PlanUsage, RunsError>` and
    `Runs::plan_usage_for(&self, grant: &Grant, workflow: &WorkflowId) -> Result<PlanUsage, RunsError>` (scope as `checks_for`, then the same method).
  - **An attempt's window is its own turn,** never a span of the thread: the attempt's
    `operation_id` (each check return and each addition is a new attempt with its own
    operation), read through `Turns::operations(thread)`: `[started_at, finished_at)`, open while
    it runs. A question to the executor (`task_message`) is another operation on the same thread
    and is never in it. An attempt with no operation yet reads `Spent { None, None }`.
  - **Session:** the thread's `harness_session_id` (through `Threads`); while a new session's
    first turn runs, that field is still empty (it is recorded at the turn's end), so Runs asks
    `Harness::live_session_id(&self, thread: &ThreadId) -> Option<String>` (new: the open
    session's id from Harness's live sessions, `None` when none is open). Neither → unknown.
  - **Partial:** `partial` is true while the attempt's operation runs: its `spent` is what the
    transcript holds so far. `PlanUsage.total` adds every attempt whose tokens are known, partial
    ones included; `PlanUsage.partial` is true when any attempt is partial; `unknown` counts the
    attempts whose `spent.tokens` is `None`, so the screen can say "3 attempts unknown". `total`
    is `None` only when no attempt is known.
  - Times, from Shadows' own rows: `work_seconds = operation finished_at - started_at`;
    `check_wait_seconds = min(check started_at) - operation finished_at`;
    `check_seconds = max(check finished_at) - min(check started_at)`; each `None` when a time is
    missing.
- HTTP: `GET /api/workflows/{workflow}/versions/{version}/usage` → `PlanUsage` (404 as `progress`).
- MCP: `plan_usage { workflow_id }` for Planner and external grants: "What each attempt of this
  plan spent: tokens, tool calls and times, read from the executor's transcript; null is unknown."

- [ ] **Step 1: Write the failing tests**
  - `transcript.rs`: `claude_usage_counts_each_message_once` (two lines of one `message.id`, one
    of another; tokens are the last line of each id summed), `claude_counts_tool_uses`,
    `codex_usage_adds_last_token_usage_and_splits_cached`, `codex_counts_calls`,
    `codex_counts_a_repeated_total_once` (three `token_count` lines, the second repeating the
    first's `total_token_usage` with only `rate_limits` changed: counted twice, not three times),
    `codex_a_repeat_at_the_window_edge_is_not_counted` (the repeat is the window's first line),
    `the_live_mapping_and_the_reader_agree` (the same three counts fed to the live mapping as
    `thread/tokenUsage/updated` params and to the reader as rollout lines give equal sums),
    `two_turns_with_a_repeat_at_their_edge_agree` (one session, turn 1 ends at running total
    `t`, turn 2's first update repeats `t` and the next grows: the live path, turn by turn
    through one connection `State`, and the reader, window by window, give the same per-turn sums),
    `a_window_keeps_only_its_lines`, `a_missing_file_is_unknown`, `a_line_without_a_timestamp_is_skipped`,
    `a_broken_line_is_skipped`, `claude_path_encodes_the_folder`
    (`C:\work\rasid` → `C--work-rasid`). Fixture lines are written in the test with the shapes above.
  - `usage.rs`: `each_attempt_counts_only_its_own_turn` (two attempts and one question
    operation on one thread, a transcript under a temp `CLAUDE_CONFIG_DIR` with lines in all
    three; each attempt gets only its operation's lines, the question's lines count nowhere),
    `a_running_attempt_is_partial_and_counts_so_far`, `times_come_from_the_operation_and_its_checks`,
    `an_attempt_with_no_transcript_is_unknown_and_counted_in_unknown`.
  - `runs_routes.rs`: `plan_usage_is_served`.
  - `runs_routes/live.rs` `#[ignore = "live: Claude subscription"]`
    `live_a_claude_executors_usage_reads_from_its_transcript`: a real Claude Code executor
    attempt; while it runs `plan_usage` reads `partial: true` with tokens (its first turn, before
    the session is recorded); after it, `tokens.output > 0`, and `tool_calls` equals the number of
    `ToolCall` entries Shadows stored in the executor's thread for that operation (a second,
    independent count).
  - `runs_routes/live.rs` `#[ignore = "live: Codex signed in"]`
    `live_a_codex_executors_usage_reads_from_its_rollout`: the same on a Codex executor, and for
    an attempt that is its thread's only turn, `input + cache_read + output` equals the rollout's
    last `total_token_usage` (`input_tokens + output_tokens`): a double count fails it, where
    `output > 0` alone would pass.
- [ ] **Step 2:** `cargo test -p shadows-agent --test transcript` and `cargo test -p shadows-core --test runs_attempts usage::` fail.
- [ ] **Step 3:** Implement the reader, `Harness::transcript`, `Runs::plan_usage`, the route and the tool.
- [ ] **Step 4:** Step 2 passes, with `cargo test -p shadows --test runs_routes --test openapi --test codemap`;
  then the two live tests with `-- --ignored live_a_claude_executors_usage live_a_codex_executors_usage`.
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
   own transcript (summed by hand for one attempt), for one Claude Code and one Codex executor;
   while an attempt runs its line reads "so far".
6. Rasid's coupling, again: one task adds operations to an API contract, another adds the
   isolation cases for them, and a third task, which needs both, holds the repo-wide check that
   every operation has its case. The first two pass their own checks; the check that couples them
   runs only in the third and passes there. Its finding goes in the evidence: whether the
   Planner placed the check that way unasked, or needed telling.

**Done when:** `docs/evidence/<date>-improvements-live.md` records the six runs and their findings.
