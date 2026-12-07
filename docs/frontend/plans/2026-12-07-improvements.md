# Improvements from the Rasid run (web)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Status: **proposed**, waiting for Mohammed's approval. Tasks F-165 to F-167 enter
[`../stages.md`](../stages.md) only after it. Branch: `feature/improvements` (from `4345a65d`).

**Goal:** On the task page the person watches the executor work as in a conversation (its
commands, diffs and the call running now), sees whether Shadows' checks wait (and for which
task), run, passed or not, and sees what each attempt spent; the plan page shows the plan's total.

**Architecture:** The Run tab reuses the conversation's own reading of a thread
(`useConversation`) and its drawing (`Messages`), read-only; it no longer draws entries itself.
The checks panel reads `AttemptChecks` and draws its `confirmation`. Usage is one query of
`PlanUsage`, drawn per attempt in the Report tab and as a total in the plan header.

**Tech Stack:** React 19, TanStack Query 5, TanStack Router, openapi-typescript, Vitest, Tailwind.

**Spec:** [executors §4 "The task page" (Run: "streamed with the conversation view's existing entry
rendering"; "What an attempt spent") and §5.4 "The wait is visible"](../../backend/specs/2026-11-08-executors-design.md).
Backend: [`docs/backend/plans/2026-12-07-improvements.md`](../../backend/plans/2026-12-07-improvements.md)
B-285 (confirmation) and B-289 (usage). Shared request:
[`2026-12-07-improvements.md`](../../shared/requests/2026-12-07-improvements.md).

## Global Constraints

- The web derives nothing Core answers: the confirmation's state and whom it waits for, and
  every usage figure (null is drawn as "unknown"), come from Core as given.
- The Run tab sends nothing: no composer, no fork, no permission answer, no session open.
- Types only through `npm run gen:api` into `web/src/api/schema.d.ts`, after B-285 and B-289
  have regenerated `api/openapi.json`.
- Every task's checks run from `web/`: its tests, then `npm run typecheck`, `npm run lint`,
  `npm run build` and `npx vitest run src/codemap.test.ts src/architecture`.
- Each task updates `contract.yaml` of the modules it touches and `docs/frontend/codebase/README.md`.

## Review Focus

1. **An attempt still running.** The Run tab shows the live tool card of the call running now and
   the reply as it streams, and the usage row reads the transcript so far. Pinned in F-165 and F-167.
2. **A waiting confirmation with no one named** (after a restart): "Waiting for a quiet project",
   never a blank. Pinned in F-166.
3. **Unknown usage beside known, and a running attempt.** One attempt unknown, one running:
   the first reads "unknown", the second "so far"; the plan total shows Core's `total` with
   "so far" and "· 1 unknown". Pinned in F-167.
4. **A Codex executor.** The Run tab uses the attempt's `harness` for its policy labels, not
   `claude-code`. Pinned in F-165.

---

## F-165 · The Run tab draws the executor as the conversation does

**Files:**
- Modify: `web/src/app/tasks/run-tab.tsx`
- Modify: `web/src/app/conversation/index.ts` (export `Messages` and `useConversation`; the comment names them as read by the task page)
- Modify: `web/src/app/tasks/contract.yaml`, `web/src/app/conversation/contract.yaml`, `docs/frontend/codebase/README.md` (row for the new test)
- Test: `web/src/app/tasks/run-tab.test.tsx` (new)

**Interfaces:**
- `RunTab({ attempt, projectId }: { attempt: Attempt | null; projectId: string })`: keeps its CLI,
  Model and Effort row; below it `RunThread`, keyed by `attempt.thread_id`, calls
  `useConversation(attempt.thread_id, undefined, projectId)` and draws
  `<Messages entries={c.entries.data} loading={!c.stream.caughtUp} reply={c.reply}
  running={c.running !== null} thinking={c.thinking} label={c.label} operations={c.operations}
  models={[]} harness={attempt.harness} forkFrom={null} projectId={projectId}
  onPointAt={() => {}} subagents={[]} tools={c.stream.tools} todos={c.stream.todos}
  onOpenSubagent={() => {}} onOpenContext={() => {}} />`.
- `holdThreadRefresh` is no longer called here (`useConversation` follows the thread's stream).
- The caller (`task-page.tsx`) passes `projectId`.

- [ ] **Step 1:** `run-tab.test.tsx` on the fake daemon: `draws_a_tool_call_as_its_card` (an entry
  `ToolCall` with a `ToolCallCard` of a Bash command: the command text shows, not `ToolCall: Bash`),
  `draws_a_live_tool_call_while_the_turn_runs` (a stream tool frame before any entry: its card
  shows), `offers_no_composer_or_fork` (no textbox, no "Fork" button),
  `uses_the_attempts_harness` (an attempt with `harness: "codex"`).
- [ ] **Step 2:** `npx vitest run src/app/tasks/run-tab.test.tsx` fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** It passes, with the global checks; a screenshot of a running attempt's Run tab
  on `shadows serve` shows tool cards as the conversation does.
- [ ] **Step 5:** Commit `feat(frontend): F-165 the Run tab draws the executor like the conversation`.

## F-166 · The checks panel says what the confirmation waits for

**Files:**
- Modify: `web/src/api/schema.d.ts` (generated), `web/src/api/runs.ts` (`attemptChecksQuery` returns `AttemptChecks`; export `Confirmation`)
- Modify: `web/src/app/tasks/checks-panel.tsx`, `web/src/test/contract-fixtures.ts`, `web/src/test/fake-daemon.ts`
- Modify: `web/src/stream/refresh.ts` (the `waiting-checks` target), `web/src/stream/refresh.test.tsx`, `web/src/stream/contract.yaml`, `web/src/api/runs.test.ts` (the new key argument)
- Modify: `web/src/app/tasks/contract.yaml`, `web/src/api/contract.yaml`, `docs/frontend/codebase/README.md` (row for the new test)
- Test: `web/src/app/tasks/checks-panel.test.tsx` (new)

**Interfaces:**
- The panel's first line, from `confirmation`:
  - `waiting` + `{ kind: "executor", task: n }` → "Waiting for T{n}'s executor to finish"
  - `waiting` + `{ kind: "check", task: n }` → "Waiting for T{n}'s check to finish"
  - `waiting` + `{ kind: "recheck" }` → "Waiting for the project recheck to finish"
  - `waiting` + `null` → "Waiting for a quiet project"
  - `running` → "Shadows is running the checks"
  - `passed` → "Passed at {head:7}"; `not_passed` → "Did not pass at {head:7}"; with `head` null
    either reads "Passed" or "Did not pass" alone, and each row shows its own HEAD: `head_after:7`,
    or `head_before:7 → head_after:7` when the two differ (the HEAD moved during that check)
  - `none` → "No checks"
- The rows draw as today from `checks`; a `contract` row `not_run` reads as today.
- The panel rereads on `TaskProgressChanged` for its own attempt (already wired, `attempt-reads`
  in `web/src/stream/refresh.ts`); B-285 journals a check's start, so `waiting → running → passed`
  moves without a reload.
- Whom a wait names changes on **another** attempt's event (T2's turn ends, now T3 holds the
  lock), which today refreshes only T2's reads. `refresh.ts` adds one target: on every
  `TaskProgressChanged`, `RecheckStarted` and `RecheckFinished` with a `project_id`,
  `{ kind: 'waiting-checks', projectId }`. The checks key gains the project **after** the
  attempt, `runKeys.checks(attemptId, projectId)` → `['runs', 'checks', attemptId, projectId]`,
  so the existing `attempt-reads` target, which invalidates the prefix
  `['runs', 'checks', attemptId]`, still finds it unchanged; `attemptChecksQuery(attemptId,
  projectId)` (the panel passes `attempt.project_id`; `runs.test.ts` and `refresh.test.tsx`
  callers gain the argument). The new target invalidates `['runs', 'checks']` with a
  `predicate`: `queryKey[3] === projectId` and cached data with `confirmation.state ===
  'waiting'`. Another project's queries, and queries in another state, are not touched. Core names whom the wait is for at the
  time of each read (B-285), so the reread shows the holder of that moment.

- [ ] **Step 1:** `checks-panel.test.tsx`: one test per line above (`waiting_names_the_executors_task`,
  `waiting_names_the_checks_task`, `waiting_without_a_task_says_quiet_project`,
  `running_says_running`, `passed_names_its_head`, `not_passed_names_its_head`, `none_says_no_checks`,
  `a_recheck_wait_names_the_recheck`, `two_heads_show_on_their_rows`; in `refresh.test.tsx`
  `progress_of_one_attempt_refreshes_every_waiting_checks_read` (a waiting and a passed checks
  query cached, and a waiting one of another project; one `TaskProgressChanged` of another
  attempt of the first project invalidates only that project's waiting one);
  `a_head_that_moved_shows_before_and_after`,
  `the_named_task_follows_another_attempts_event` (the panel open on T1 reads "T2's executor";
  the fake project stream sends `TaskProgressChanged` for **T2's** attempt and the next read
  names T3's check: the line changes with no event for T1), and
  `an_open_panel_follows_waiting_running_passed`: the panel
  open, the fake project stream sends `TaskProgressChanged` three times while the fake daemon's
  checks answer `waiting`, then `running`, then `passed`; the line follows with no remount).
- [ ] **Step 2:** `npx vitest run src/app/tasks/checks-panel.test.tsx` fails.
- [ ] **Step 3:** `npm run gen:api`; implement.
- [ ] **Step 4:** It passes, with `npx vitest run src/app/tasks src/stream/refresh.test.tsx` and the global checks.
- [ ] **Step 5:** Commit `feat(frontend): F-166 the checks panel shows the confirmation`.

## F-167 · What each attempt spent, and the plan's total

**Files:**
- Modify: `web/src/api/runs.ts` (`planUsageQuery(workflowId, version)`, key under `runKeys`; `TaskProgressChanged` refreshes it as it refreshes progress)
- Create: `web/src/app/tasks/spent-line.tsx` (one job: one `Spent` and its times as one line)
- Modify: `web/src/app/tasks/report-tab.tsx` (each attempt's line), `web/src/app/workflows/plan-page.tsx` (`PlanProgress` adds the total)
- Modify: `web/src/stream/refresh.ts` (if `TaskProgressChanged`'s targets need the usage key), `web/src/test/fake-daemon.ts`, `web/src/test/contract-fixtures.ts`
- Modify: `web/src/app/tasks/contract.yaml`, `web/src/app/workflows/contract.yaml`, `web/src/api/contract.yaml`, `docs/frontend/codebase/README.md`
- Test: `web/src/app/tasks/spent-line.test.tsx` (new), `web/src/app/workflows/plan-page.test.tsx`

**Interfaces:**
- `SpentLine({ spent, work, checkWait, check }: { spent: Spent; work?: number | null; checkWait?: number | null; check?: number | null })`
  draws `"{output} out · {input} in · {cache_read} cache read · {cache_write} cache write · {tool_calls} tool calls · {work} work · checks waited {checkWait}, ran {check}"`,
  numbers as `107.5k`, times as `4m 52s`; an unknown `tokens` or `tool_calls` reads "unknown";
  a null time is left out; a `partial` attempt ends with "so far".
- The Report tab draws it under each attempt's state line, from `planUsageQuery`'s
  `tasks[task].attempts` by `attempt_id`. The plan header draws `total` beside the progress,
  with "so far" when `partial` and "· {unknown} unknown" when `unknown > 0`.

- [ ] **Step 1:** `spent-line.test.tsx`: `formats_tokens_and_times` (`107_500` → `107.5k`,
  `292` s → `4m 52s`), `unknown_tokens_read_unknown`, `a_null_time_is_left_out`,
  `a_partial_attempt_says_so_far`; `plan-page.test.tsx`: `the_header_shows_the_plans_total`,
  `the_header_counts_unknown_attempts`.
- [ ] **Step 2:** They fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** They pass, with the global checks; a screenshot of the Report tab and the plan
  header on `shadows serve` after one real attempt.
- [ ] **Step 5:** Commit `feat(frontend): F-167 show what each attempt spent and the plan total`.
