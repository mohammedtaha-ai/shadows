# Project executions for the conversation dock

- Status: asked
- Asked by: Masada, 2026-12-10
- Screen: [Resizable conversation side panel](../../frontend/plans/2026-12-10-resizable-conversation-side-panel.md#task-4--open-live-executor-activity-in-the-dock)

## Need

The Executors tab lists attempts from the current project across plan versions. The person chooses an attempt and reads its existing executor thread. The screen needs a single project read with enough recorded fields to label the row and open that thread. The current attempt endpoints are scoped to one version and task.

## Fields

| Call | Sends | Gets back |
|---|---|---|
| `GET /api/projects/{id}/executions` | `id: ProjectId` | `ProjectExecution[]` |

`ProjectExecution` serves the following fields:

- `id: AttemptId`, `thread_id: ThreadId`, `workflow_id: WorkflowId`, `version: integer`, `task: integer`, `number: integer`.
- `state: AttemptState`, `harness: string`, `model: string`, `effort: string | null`, `started_at: string`, `ended_at: string | null`.
- `plan_title: string | null` and `task_title: string | null`, from the attempt's exact workflow version. Null allows the UI to show the recorded version and task number when the original title is unavailable.

Return every running attempt followed by at most 20 ended attempts. Order within each group by start time descending and attempt ID descending. An existing project with no attempts returns `[]`. Planned work, attempts in other projects and transcript bodies are excluded. Existing `TaskProgressChanged` events refresh the project list. Selected attempt content uses the current read-only thread route and stream.

## Errors

| When | The screen shows |
|---|---|
| Project missing or removed, HTTP 404 | The existing resource-read error. |
| Storage unavailable, HTTP 5xx | The error and a read retry. |
| An older attempt drops off the list | The currently selected thread stays open with its last received summary until the person goes back. |

## Backend answer

Awaiting acceptance. Proposed owner is [Core Runs](../../../crates/core-runs/contract.yaml). See the [companion implementation task](../../backend/plans/2026-12-10-project-executions.md).

## Frontend reply

Awaiting the backend answer before implementation.
