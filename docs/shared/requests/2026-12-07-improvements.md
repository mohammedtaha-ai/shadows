# Improvements from the Rasid run: checks, usage, the Run tab

- Status: asked
- Asked by: Mohammed (controller), 2026-12-07
- Screen: [`docs/frontend/plans/2026-12-07-improvements.md`](../../frontend/plans/2026-12-07-improvements.md)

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
| `GET /api/workflows/{workflow}/versions/{version}/usage` | — | `PlanUsage { tasks: TaskUsage[], total: Spent }` |

- `Confirmation { state: "none" \| "waiting" \| "running" \| "passed" \| "not_passed", waiting_for: ConfirmationWait \| null, head: string \| null }`
- `ConfirmationWait { kind: "executor" \| "check", task: number \| null }` (`task` null after a restart)
- `TaskUsage { task: number, attempts: AttemptUsage[] }`
- `AttemptUsage { attempt_id: string, number: number, spent: Spent, work_seconds: number \| null, check_wait_seconds: number \| null, check_seconds: number \| null }`
- `Spent { tokens: Tokens \| null, tool_calls: number \| null }`; null means unknown (no transcript)
- `Tokens { input: number, output: number, cache_read: number, cache_write: number }`

`TaskProgressChanged` already refreshes the task run and its checks; a check row starting
journals nothing new, so the web rereads the checks while `state` is `waiting` or `running`
on the attempt's thread stream end and on `TaskProgressChanged`.

## Errors

| When | The screen shows |
|---|---|
| `POST …/done` 409 `checks_not_confirmed` | "Shadows has not checked this attempt yet", with the refusal text |
| `POST …/done` 409 `checks_not_passed` | as today |
| usage read 404 | the plan or attempt is gone: as other reads |

## Backend answer

<Hamoud: as asked / with a change. Runs (`crates/core-runs/contract.yaml`), Harness, shadows-agent.>

## Frontend reply

<Masada: accepted, or what must stay and why.>

## Ruling
