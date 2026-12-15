# Resizable Conversation Side Panel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans for inline execution or superpowers:subagent-driven-development if Mohammed explicitly chooses delegation. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a Planner conversation open project plans and executor activity beside the chat, change the panel's width, and point at a task using the existing composer behavior.

**Architecture:** The conversation owns the dock, its tabs, and the task it points at. Plans reuse the existing versioned graph, and Executors reuse the task page's read-only Run view. Core Runs supplies a project-scoped execution list through the existing HTTP and project event boundaries.

**Tech Stack:** React, TypeScript, TanStack Query/Router, React Flow, Base UI, Vitest, Rust/Axum/SQLx.

**Spec:** [Approved interaction](#interaction-spec), [conversation contract](../../../web/src/app/conversation/contract.yaml), [plan graph contract](../../../web/src/app/workflows/contract.yaml), and [executor Run view](../../backend/specs/2026-11-08-executors-design.md#4-what-the-person-sees).

**Status:** Approved for inline implementation on 2026-12-10. Tasks F-168 to F-171 were in `docs/frontend/stages.md` at `ec9a1dbe`.

## Global Constraints

- One dock per existing Planner conversation. The initial dock state is closed. The first open reveals a centered launcher for `Plans` and `Executors`. A collapsed dock restores its open tabs and active content.
- Preserve the Shadows layout and theme. Use one compact conversation header with a persistent `Side panel` action. Temporarily hide the Planner's `Chat Mode / Agent Mode` switch and show the regular conversation view. Preserve `AgentBoard` and the existing view-switch behavior for re-enabling. Keep the existing turn status, Stop, stage, anchor, context resend, and background-task access reachable.
- Read APIs through `web/src/api/`. Use the shared query keys and the existing project event connection. Generate `web/src/api/schema.d.ts` from `api/openapi.json`. Use existing dependencies.
- Each task updates the affected web contracts and adds code-map rows for new files in the same commit. Reuse the current tests where they already cover the behavior.
- Run each task's checks from `web/`, then `npm run typecheck`, `npm run lint`, `npm run build`, and `npx vitest run src/codemap.test.ts src/architecture`.

## Review Focus

1. A replay, a frame for another browser tab, or a switch to another Planner thread leaves the new conversation's dock and composer alone. Task 3.
2. The same task number in two plan versions carries the exact selected task ID and revision. Sending twice retains the same focus until the person removes or replaces it. Task 3.
3. Resize past either edge, cancel a pointer drag, or shrink the conversation below the split threshold. The composer stays usable and the dock can be reopened at its previous desktop size. Task 2.
4. An execution changes state, a retry starts, or two projects have executions at once. The list refreshes in its own project and the selected attempt's thread stays pinned to its ID. Task 4 and Core read `docs/backend/plans/2026-12-10-project-executions.md` at `ec9a1dbe`.
5. A legacy auxiliary view opens over the dock or an executor asks for a permission. Closing the auxiliary view restores the dock, and the executor stream exposes read-only activity. Tasks 1 and 4.

---

## Interaction Spec

| Surface | Required behavior |
|---|---|
| Conversation header | Show the conversation title on one line and expose `Side panel` at the right. Put secondary project details and the existing anchor/context controls under `Conversation details`. Keep active turn controls visible. The prototype's compact header is the layout reference. |
| Dock launcher | With no open tabs, put the `Plans` and `Executors` entry points in the center of the right-hand panel. An open dock has a tab strip and a `+` menu with both entry points. Keep at most one tab of each kind. Closing the last tab returns to the launcher. Opening an already-open tool focuses its tab. |
| Plans | Show the project's existing active plans, in the order Core returns, with each plan's title, version, and state. Selecting a row opens the existing `PlanSidePanel` for that workflow version in the same tab. Keep `PlanHeading`, `Open plan` (the existing full-page route), the dependency graph, legend, zoom controls and minimap. `Back to plans` returns to the list. Exposed graph labels and actions stay native Shadows controls. |
| Task focus | Clicking a task node attaches the existing task reference to the composer. It remains through accepted sends, queued sends, retry, and dock navigation. `Remove focus` clears it. Clicking another node replaces it. The payload retains the selected version's workflow ID, revision and task ID, even if a newer version is published. |
| Executors | Show all running attempts first and up to 20 recent ended attempts from the project. Each row names the plan, task, attempt number, harness and recorded state. Clicking a row opens its actual Run view, including streamed tool cards, messages and output, inside the tab. `Back to executions` returns to the list. A new attempt appearing must leave the currently selected attempt open. |
| Resize on desktop | Drag the vertical divider on the dock's left edge. The initial width is 46% of the conversation layout area. Keep at least 320px for the dock and 360px for the conversation. The dock tops out at 760px and also respects the actual container. Left/Right moves the divider by 24px, Home/End reach the minimum/maximum dock widths. Sized width survives tab changes and collapse in the same conversation. |
| Narrow conversation area | Below 736px of conversation container width, replace the split with a full-width panel inside the conversation area. Preserve the tab and the desktop width preference. Provide a visible `Close side panel` action, Escape and focus return. Selecting a task in the narrow graph exposes the composer with the reference already set. |
| Existing auxiliary views | The existing context, subagent and background-task views may temporarily occupy the side area. Opening and closing one restores the user's dock and tab selection. A live Planner `plan-show` targeting this browser tab opens its plan in the dock. A `page` frame still opens the existing full plan page. |

The width values, keyboard behavior and narrow layout are proposed defaults for review. The scope is the existing Planner conversation and its read-only view of project executions.

## File Ownership

| Files | Responsibility |
|---|---|
| `web/src/app/conversation/conversation.tsx`, `conversation-header.tsx` | Own route-bound conversation state and feature composition. Render the compact header using the conversation's existing actions. |
| `web/src/app/conversation/conversation-dock.tsx`, `dock-divider.tsx` | Own tab navigation, launcher, dock layout, size, and narrow presentation. |
| `web/src/app/conversation/dock-plans.tsx`, `plan-side-panel.tsx` | List project plans and reuse the exact plan version graph in the dock. The existing composer continues to own the focus presentation and sending. |
| `web/src/app/conversation/dock-executors.tsx`, `web/src/app/tasks/run-tab.tsx` | Select a recorded attempt and share the existing read-only Run view. |
| `web/src/api/runs.ts`, `web/src/stream/refresh.ts` | Type the execution-list read and invalidate its project-scoped query through current events. |
| Core Runs companion plan `docs/backend/plans/2026-12-10-project-executions.md` at `ec9a1dbe` | Serve a single bounded project execution read. |

## Task 1 · Compact header and dock shell

**Files**

- Create `web/src/app/conversation/conversation-header.tsx`, `web/src/app/conversation/conversation-dock.tsx`, and `web/src/app/conversation/conversation-dock.test.tsx`.
- Modify `web/src/app/conversation/conversation.tsx`, `agent-board.test.tsx`, `anchor-chip.test.tsx`, `conversation.test.tsx`, the conversation `contract.yaml`, and `docs/frontend/codebase/README.md`.

**Interfaces**

- `type ConversationDockTab = 'plans' | 'executors'`.
- `type ConversationDockState = { open: boolean; tabs: readonly ConversationDockTab[]; active: ConversationDockTab | null }`.
- `ConversationDock({ state, onStateChange, children }: { state: ConversationDockState; onStateChange: (next: ConversationDockState) => void; children: ReactNode }): JSX.Element`. It owns the launcher and tab strip. Conversation supplies the active content.
- `ConversationHeader({ title, details, status, controls, dockOpen, onToggleDock }: { title: string; details: ReactNode; status: ReactNode; controls: ReactNode; dockOpen: boolean; onToggleDock: () => void }): JSX.Element`. Reuse the existing controls as elements so validation and writes keep their current owner.
- `const SHOW_PLANNER_MODE_SWITCH = false` in `conversation.tsx`. This private flag gates rendering of the existing switch in the new header. Setting it to `true` later restores the existing Chat and Agent view handlers.

- [ ] **Update the existing switch integration test.** In `agent-board.test.tsx`, wait for the fixture's normal chat entry and assert the Mode group and Agent execution board are absent under the default setting. Keep the direct `AgentBoard` tests.

- [ ] **Write the shell regression.** In `conversation-dock.test.tsx`, use the real test app and existing conversation fixture.

  ```ts
  expect(app.button('Side panel')?.getAttribute('aria-expanded')).toBe('false')
  // Open the panel, select Plans, use + to open Executors, then close both tabs.
  expect(dock.querySelector('[aria-label="Available side panel tools"]')).not.toBeNull()
  expect(dock.querySelectorAll('[data-dock-tab]')).toHaveLength(0)
  // Reopen Plans, collapse the panel, reopen it and inspect Context then close it.
  expect(dock.querySelector('[data-dock-tab="plans"]')?.getAttribute('aria-selected')).toBe('true')
  ```

- [ ] **Run the red tests.** `npx vitest run src/app/conversation/conversation-dock.test.tsx src/app/conversation/agent-board.test.tsx` fails at the missing `Side panel` control and the currently visible Mode group.
- [ ] **Implement the two components.** Use the existing Popover for details and the add menu. Use accessible tab buttons with a separate close button. The conversation remains the owner of the view state. Give the dock state the planner thread identity, and retain it while the existing auxiliary panels are open. Keep the current auxiliary surfaces usable. The Plans and Executors tabs initially have loading placeholders until their own tasks wire them. Gate the existing Planner switch with `SHOW_PLANNER_MODE_SWITCH`, keeping its view state, handlers and AgentBoard rendering available for re-enabling.
- [ ] **Run the shell and mode tests and global web checks.** Pass both files from the red run and `src/app/conversation/conversation.test.tsx`. Update contracts/map, stage only listed changes, and commit `feat(web): add the conversation side panel shell`.

## Task 2 · Resize the dock without losing conversation space

**Files**

- Create `web/src/app/conversation/dock-divider.tsx`.
- Modify `web/src/app/conversation/conversation-dock.tsx`, `conversation.tsx`, `conversation-dock.test.tsx`, the conversation `contract.yaml`, and `docs/frontend/codebase/README.md`.

**Interfaces**

- Change `ConversationDock`'s `children` to `(layout: { narrow: boolean }) => ReactNode`. The conversation can restore the composer after a graph selection in narrow mode while keeping ownership of the selection.
- `DockDivider({ width, min, max, onWidthChange }: { width: number; min: number; max: number; onWidthChange: (width: number) => void }): JSX.Element`.
- `dockWidth(containerWidth: number, preferredWidth: number | null): number` in `dock-divider.tsx`. The caller tests `containerWidth >= 736` before using it. The maximum is `Math.min(760, containerWidth - 360 - 8)`. The default is `Math.round(containerWidth * 0.46)`, clamped between 320 and that maximum.

- [ ] **Extend the existing dock test with geometry controlled by `src/test/fake-resize-observer.ts`.**

  ```ts
  expect(dockWidth(1000, null)).toBe(460)
  expect(dockWidth(1000, 100)).toBe(320)
  expect(dockWidth(1000, 900)).toBe(632)
  expect(dockWidth(1700, 900)).toBe(760)
  expect(separator.getAttribute('aria-valuenow')).toBe('460')
  // Drag left by 80px on the handle and release. A following pointer move has no effect.
  expect(separator.getAttribute('aria-valuenow')).toBe('540')
  // Start then cancel another drag. Use End, then collapse and reopen.
  expect(separator.getAttribute('aria-valuenow')).toBe('632')
  // Resize to 735px, then back to 1000px.
  expect(narrowSeparator).toBeNull()
  expect(restoredSeparator.getAttribute('aria-valuenow')).toBe('632')
  ```

- [ ] **Run the red test.** `npx vitest run src/app/conversation/conversation-dock.test.tsx` fails at missing resize behavior.
- [ ] **Implement container-aware resizing.** Observe the layout container with `ResizeObserver` and disconnect on unmount. Set the right pane width as a layout value. Capture the primary pointer on the separator, compute width as starting width plus starting X minus current X, and end on up, cancel or lost capture. Use an 8px vertical separator with `role="separator"`, `aria-orientation="vertical"`, the current range and a keyboard handler. Keep the preferred desktop width separate from the clamped display width. In narrow mode keep the conversation body mounted but hidden while the dock is visible. Wire Escape to the same close action as `Close side panel` and return focus to the header toggle. Let the existing graph's canvas observer handle layout changes.
- [ ] **Run the dock test and global web checks.** Stage only listed changes and commit `feat(web): resize the conversation side panel`.

## Task 3 · Project plans and the existing graph

**Files**

- Create `web/src/app/conversation/dock-plans.tsx`.
- Modify `web/src/app/conversation/conversation.tsx`, `composer.tsx`, `plan-side-panel.tsx`, `plan-in-conversation.test.tsx`, the conversation `contract.yaml`, and `docs/frontend/codebase/README.md`.

**Interfaces**

- `DockPlans({ projectId, onOpenPlan }: { projectId: string; onOpenPlan: (shown: SideShown) => void }): JSX.Element`.
- Existing `SideShown = { readonly workflowId: string; readonly taskNumber: number | null }`, `plansQuery(projectId)`, and `PlanSidePanel({ shown, projectId, onClose, onPointAt })`.
- The existing `onPointAt(plan: Plan, task: PlanTask): void` writes `{ workflowId: plan.id, revision: plan.revision, task }`. The existing sending and selection code takes it from there.

- [ ] **Extend the plan-in-conversation test using its existing graph and send fixtures.**

  ```ts
  // Open Side panel, choose Plans, then select the v2 row from the project read.
  expect(app.container.querySelector('[data-plan-canvas]')).not.toBeNull()
  expect(app.text()).toContain('Plan v2 · revision 4')
  // Nodes with the same task number in v1 and v2 have different IDs.
  expect((await send(app, 'Review T7')).focus).toEqual({ workflow_id: 'w2', revision: 4, task_id: 'task-v2-7' })
  expect((await send(app, 'What is left?')).focus).toEqual({ workflow_id: 'w2', revision: 4, task_id: 'task-v2-7' })
  // Close the graph and remove the reference in the composer.
  expect((await send(app, 'Review the project')).focus ?? null).toBeNull()
  ```

  Keep the existing tests for targeted, wrong-tab, full-page and replayed plan frames. Add an empty-list check and assert that opening the Plans list reads no plan graph until a person chooses a row. Check that moving to a different project/thread clears the old selection; its plan IDs never leak into the new conversation.
- [ ] **Run the red test.** `npx vitest run src/app/conversation/plan-in-conversation.test.tsx` fails at manual plan-list navigation while the pre-existing send and replay tests still describe the current behavior.
- [ ] **Implement the Plans flow.** Use `PlanListing.id` as the selected workflow version and `plansQuery(projectId)` for the index. Show the index's loading, empty and error states. Mount `PlanSidePanel` as full-width dock tab content, keyed by `workflowId`. Reuse `PlanHeading`, `PlanGraph` and the full-page link. Route the existing live, local `plan-show` event into the same tab. Use the existing `onPointAt` and finish in the composer when `layout.narrow` is true. Reuse `FocusChip`, `useSend` and the current focus payload verbatim. Correct the existing `useSend` comment in the contract to match the persistent reference tested on both sends.
- [ ] **Run the plan and dock tests and global web checks.** Stage only listed changes and commit `feat(web): open project plan graphs beside the conversation`.

## Task 4 · Open live executor activity in the dock

**Depends on:** Core project executions read `docs/backend/plans/2026-12-10-project-executions.md` at `ec9a1dbe` and its generated OpenAPI. The first three tasks can proceed while that read is being reviewed.

**Files**

- Create `web/src/app/conversation/dock-executors.tsx` and `web/src/app/conversation/executor-run.tsx`.
- Modify `web/src/app/conversation/conversation.tsx`, `index.ts`, `conversation-dock.test.tsx`, `web/src/app/tasks/run-tab.tsx`, `web/src/api/runs.ts`, `web/src/api/schema.d.ts` (generated), `web/src/stream/refresh.ts`, and `refresh.test.tsx`.
- Update the conversation, tasks, API and stream `contract.yaml` files and `docs/frontend/codebase/README.md`.

**Interfaces**

- `projectExecutionsQuery(projectId: string)` in `web/src/api/runs.ts` returns query options for `ProjectExecution[]`, keyed by `['runs', 'project-executions', projectId]`. `invalidateProjectExecutions(client: QueryClient, projectId: string): void` invalidates that exact key.
- `DockExecutors({ projectId, selected, onSelectAttempt }: { projectId: string; selected: ProjectExecution | null; onSelectAttempt: (next: ProjectExecution | null) => void }): JSX.Element`. The conversation holds the selected summary between tab visits and clears it when its tab closes.
- `RunTab({ attempt, projectId }: { attempt: Pick<Attempt, 'thread_id' | 'harness' | 'model' | 'effort'> | null; projectId: string }): JSX.Element`. The full current task-page attempt remains assignable.

- [ ] **Generate types.** From `web/`, run `npm run gen:api` against the accepted Core contract.
- [ ] **Extend dock and refresh tests.** Use two running attempts in different plans and a recent ended attempt. Confirm there is one execution list read and an executor thread stream only after opening a row.

  ```ts
  expect(app.calls.filter((call) => call === 'GET /api/projects/p1/executions')).toHaveLength(1)
  expect(app.calls.some((call) => /\/tasks\/\d+\/attempts$/.test(call))).toBe(false)
  // Select a1, stream its tool card, then let a2 become the newest attempt.
  expect(executorPanel.textContent).toContain('git diff --stat')
  expect(executorPanel.querySelector('textarea, [contenteditable="true"]')).toBeNull()
  expect(app.button('Allow once')).toBeUndefined()
  expect(app.sources.filter((source) => source.param('thread_id') === 'executor-thread-a2')).toHaveLength(0)
  // Emit TaskProgressChanged for p1, including replay followed by caught-up.
  expect(app.calls.filter((call) => call === 'GET /api/projects/p2/executions')).toHaveLength(0)
  ```

  The ordinary Run tab tests remain the oracle for rendering and read-only permissions. Cover empty executions, a failed read, and a selected ended row that ages out. Keep the last selected summary while that tab is open so the person can finish reading its thread.
- [ ] **Run the red tests.** `npx vitest run src/app/conversation/conversation-dock.test.tsx src/stream/refresh.test.tsx` fails at missing execution list and project-scoped refresh.
- [ ] **Implement the read and panel.** Mount the query only while the dock's Executors view is visible. Follow Core order and state labels. Update the displayed summary from a matching attempt ID when present and fall back to the stored selection when it ages out. Render the narrowed `RunTab` input keyed by its actual thread ID. Use the existing read-only messages and subscription, so closing the pane releases the executor's observer. Add the exact project key to `refresh.ts` on `TaskProgressChanged` and project caught-up, using the existing replay dedupe. Keep the Planner composer independent.
- [ ] **Run the green tests.** Run the dock, refresh and `src/app/tasks/run-tab.test.tsx` tests and global web checks. Stage only listed changes and commit `feat(web): watch project executors from the side panel`.

## Browser Acceptance

- [ ] On a Planner conversation, open and close the dock before sending any instruction. Verify the empty launcher is centered in the panel. Open Plans, pick a project plan, and verify the actual graph, zoom, fit and full-page link.
- [ ] Drag the divider narrower and wider with a graph open. At both ends the composer is usable. Repeat with the keyboard. Shrink the browser below 736px of available conversation width, select a node and verify the composer shows the selected task.
- [ ] Select T7, send twice and confirm both messages carry T7. Remove it, then send again and confirm that message has no task focus. Repeat by switching to a different task.
- [ ] Use `+` to open Executors while the plan stays in its tab. Start an existing disposable task through the normal workflow. Observe its live tool card in the chosen attempt, switch back to the plan, reopen the executor tab, and confirm the same attempt is selected. Confirm the attempt becomes terminal and another project's list has no cross-project rows.
- [ ] Run the repo's branch gate before opening the PR. Record the browser results with the build commit and include any unverified paths.
