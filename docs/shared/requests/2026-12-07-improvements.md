# Improvements from the Rasid run: checks, usage, the Run tab

- Status: accepted (Mohammed, 2026-12-07, with the plans; reviewed three times by Codex)
- Asked by: Mohammed (controller), 2026-12-07
- Screen: `docs/frontend/plans/2026-12-07-improvements.md` at `2bdb2c81`

## Need

On the task page the person sees, for each attempt, whether Shadows' checks are waiting (and
for which task), running, passed or not, and at which HEAD; and what the attempt spent: tokens,
tool calls, executor time, and how long its checks waited and ran. The plan page shows the
plan's total. The Run tab draws the executor's thread as the conversation does; it needs no new
call.

## Fields

| Call | Sends | Gets back |
|---|---|---|
| `GET /api/attempts/{id}/checks` | — | `AttemptChecks { confirmation: Confirmation, checks: CheckResult[] }` (was `CheckResult[]`) |
| `GET /api/workflows/{workflow}/versions/{version}/tasks/{task}` | — | `TaskRun` gains `confirmation: Confirmation \| null` (its latest committed attempt's) |
| `GET /api/workflows/{workflow}/versions/{version}/usage` | — | `PlanUsage { tasks: TaskUsage[], total: Spent, partial: boolean, unknown: number }` |

B-288 (`docs/backend/stages.md` at `2bdb2c81`) adds optional `warnings: string[]` to the shared `EditOutcome` schema. MCP `plan_edit`
populates it for missing exact reads uncovered by the plan's writes. The HTTP bindings edit
uses the same schema and omits the field because it only changes agreement bindings.

- `Confirmation` (served as `AttemptConfirmation`, since code-record already serves a `Confirmation`) `{ state: "none" \| "waiting" \| "running" \| "passed" \| "not_passed", waiting_for: ConfirmationWait \| null, head: string \| null }`
- `ConfirmationWait { kind: "executor" \| "check" \| "recheck", task: number \| null }` (`task` null for a recheck and after a restart)
- `TaskUsage { task: number, attempts: AttemptUsage[] }`
- `AttemptUsage { attempt_id: string, number: number, spent: Spent, partial: boolean, work_seconds: number \| null, check_wait_seconds: number \| null, check_seconds: number \| null }`; `partial` while its turn runs (spent so far)
- `Spent { tokens: Tokens \| null, tool_calls: number \| null }`; null means unknown (no transcript)
- `Tokens { input: number, output: number, cache_read: number, cache_write: number }`

`TaskProgressChanged` refreshes the task run and its checks; a check row's start now journals it
too (B-285, `docs/backend/stages.md` at `2bdb2c81`), as its finish does, so an open panel moves `waiting → running → passed`.
`Confirmation.head` is set only when every finished check ran at one HEAD; otherwise each
`CheckResult` shows its own `head_after`, or `head_before → head_after` when the HEAD moved
during it. Whom a wait names changes on another attempt's event, so the web rereads every
checks read in `waiting` on any `TaskProgressChanged`, `RecheckStarted` or `RecheckFinished` of
the project. A `contract` check that could not run ends
the wait (`passed`, its row `not_run`).

## Errors

| When | The screen shows |
|---|---|
| `POST …/done` 409 `checks_not_confirmed` | "Shadows has not checked this attempt yet", with the refusal text |
| `POST …/done` 409 `checks_not_passed` | as today |
| usage read 404 | the plan or attempt is gone: as other reads |

## Backend answer

As asked, written by the controller with the backend plan: Runs (`crates/core-runs/contract.yaml`) owns the confirmation and usage, Harness finds the transcript, shadows-agent reads it. B-285 and B-289 (`docs/backend/stages.md` at `2bdb2c81`).

## Frontend reply

Accepted with the web plan (F-165 to F-167, `docs/frontend/stages.md` at `2bdb2c81`).

## Ruling
