# UI/UX design sessions and mockups in the web client Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans inline, or superpowers:subagent-driven-development if Mohammed chooses delegation. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a person set up the UI/UX agent, open its linked conversation, review mockup versions in the existing Side Panel, and inspect the approved reference on a React task.

**Architecture:** Reuse project creation/settings, the conversation route and stream, the sidebar project tree, the resizable conversation dock and the Screen and Task detail views. The client renders Core's metadata and commands through the existing API and query boundaries. Mockup HTML stays inside a sandboxed preview frame.

**Tech Stack:** React, TypeScript, TanStack Router and Query, Base UI, Vitest, the existing project SSE stream.

**Spec:** [Draft shared request](../../shared/requests/2026-12-10-ui-ux-mockups.md).

**Status:** Proposed for review. [Core companion plan](../../backend/plans/2026-12-10-ui-ux-mockups.md).

## Global Constraints

- Generated response types come from Core OpenAPI. All requests and preview URL construction live under `web/src/api`.
- Reuse the conversation dock's desktop sizing, narrow-screen presentation, Escape and focus behavior. Keep Plans and Executors tabs reachable.
- The same project-scoped queries drive the dock, Mockups page and Screen references. Use project events for invalidation.
- The selected revision remains selected when a newer draft arrives. The person approves the revision currently on screen with an explicit action.
- Preserve existing web ownership. Update contracts and code maps per commit. Start a web task once the accepted backend endpoint is available.

## Review Focus

1. Registration succeeds but the user skips or installation fails. The project stays open and the setup action stays reachable in Project settings. Task 1.
2. The Planner offers a design session, the Start reply is lost, or its conversation is revisited. Open the same child and expand it under its parent. Task 2.
3. A new mockup revision arrives while the person reviews an older one. The iframe, approval action and URL keep the selected revision. Task 3.
4. The preview cannot load, the dock narrows, or the person closes it from the keyboard. The command feedback and chat remain usable, and focus returns to the toggle. Task 3.
5. A newer design was approved after the task was frozen. The task link still opens the earlier version and its named sections. Task 4.

## File ownership

| Existing surface | Reuse |
|---|---|
| `app/new-project/new-project-dialog.tsx` and `app/project-settings/project-settings.tsx` | Project navigation and the setup surface for existing projects. |
| `app/conversation/entry.tsx` and `app/sidebar/thread-list.tsx` | Persisted action-card rendering, the normal thread route, accessible sidebar nesting and removal menu. |
| `app/conversation/conversation-dock.tsx`, `dock-divider.tsx`, `conversation.tsx` | Add a Mockups tab to the existing dock. Reuse selection, responsive behavior, and split pane. |
| `app/project-state/state-page.tsx`, `screens-view.tsx`, `element-panel.tsx` | Add the project-wide Mockups section and exact revision links for a Screen. |
| `app/tasks/details-tab.tsx`, `brief-panel.tsx` | Surface the reference plus the existing task implementation details. |

## Task 1 · Show the installation offer

**Needs:** Core Task 1.

**Files:** Create `web/src/app/project-settings/agent-setup.tsx` and `agent-setup.test.tsx`. Modify `web/src/api/projects.ts`, `app/project-settings/project-settings.tsx`, `app/new-project/new-project-dialog.tsx` and `web/src/router.tsx` for the settings route focus parameter `setup=ui-ux`. Update API/settings/new-project contracts and code map.

**Interfaces:** `agentSetupQuery(projectId: string)`, `setAgentSetup(projectId, commandId, action): Promise<AgentSetup>`; `AgentSetup({ projectId }: { projectId: string }): JSX.Element`. Route the new project flow to its settings offer, with **Install agent** and **Skip**. Use the same component for later installation.

- [ ] **Write the interaction test.** `declining_setup_keeps_the_project_open_and_allows_later_install` checks Skip, settings recovery, and that install posts only after the person clicks. `an_agent_file_conflict_explains_the_existing_file` checks the Core conflict status and relative path.
- [ ] **Run Red.** From `web/`, run `npx vitest run src/app/project-settings/agent-setup.test.tsx`. The setup tests fail.
- [ ] **Implement the offer and command state.** Reuse the existing command attempt helper for a lost response. Show pending, skipped, installed, conflict and retry within the settings section. Close the existing New project dialog after registration and put focus on the new project's setup surface.
- [ ] **Run Green.** Generate API types, rerun the test and run typecheck. Both new-project and settings flows reach the expected state.
- [ ] **Commit** `feat(web): offer ui ux agent setup after project creation`.

## Task 2 · Open the child from the Planner card

**Needs:** Core Task 2.

**Files:** Create `web/src/app/conversation/design-session-card.tsx` and `design-session.test.tsx`. Modify `web/src/api/threads.ts`, `app/conversation/entry.tsx`, `conversation.tsx`, `app/sidebar/thread-list.tsx`, and the API, conversation and sidebar contracts and code map.

**Interfaces:** `startDesignSession(projectId, parentThreadId, commandId, offerId): Promise<PlanningThread>`; `DesignSessionCard({ projectId, parentThreadId, offer }): JSX.Element`, with `offer` derived from the persisted card shape. The existing thread route uses the response's `id`.

- [ ] **Write the browser-flow fixture.** `opens_one_design_child_from_the_card_and_keeps_it_under_the_parent` asserts one linked child after retry, parent expansion when a child route is selected, and no unrelated conversation entries copied into the child. Cover a removed parent by displaying its live child at the project root.
- [ ] **Run Red.** `npx vitest run src/app/conversation/design-session.test.tsx` fails at the missing card or nesting.
- [ ] **Implement the card and sidebar.** Render selected screen names/IDs and route to the returned thread after Start. Reuse normal composer, turn state, stream and Stop in the child. Group summaries by `design_parent_thread_id` and toggle the nested list with an accessible expand button. Show a link back to the parent when it is live. Invalidate the project thread query when Start succeeds.
- [ ] **Run Green.** Generate API types and run `npx vitest run src/app/conversation/design-session.test.tsx src/app/conversation/conversation.test.tsx` and typecheck.
- [ ] **Commit** `feat(web): show linked ui ux design conversations`.

## Task 3 · Review and approve mockups in the dock

**Needs:** Core Task 3.

**Files:** Create `web/src/api/mockups.ts`, `web/src/app/shared/mockup-preview.tsx`, `web/src/app/conversation/dock-mockups.tsx`, `web/src/app/project-state/mockups-view.tsx` and `mockups-view.test.tsx`. Modify `web/src/app/conversation/{conversation,conversation-dock,conversation-dock.test}.tsx`, `web/src/app/project-state/{state-page,screens-view,element-panel}.tsx`, `web/src/router.tsx`, `web/src/stream/refresh.ts`, and affected contracts and code map.

**Interfaces:** `mockupsQuery(projectId, filters)`, `mockupRevisionQuery(projectId, mockupId, revision)`, `mockupPreviewUrl(projectId, mockupId, revision, file)`, `approveMockup(projectId, mockupId, revision, commandId, expectedScreenRevision)`. Reusable `MockupPreview({ href, title }): JSX.Element` renders an iframe with an empty `sandbox` attribute, accessible title and `referrerPolicy="no-referrer"`. Use the query error for missing metadata. Show the daemon's failure message inside the frame when a stored preview fails, with a Reload preview button outside the frame.

- [ ] **Write revision and isolation tests.** `mockups_tab_pins_a_revision_through_background_refresh` opens v1, adds v2 to the fake daemon, and asserts the iframe URL and approval still name v1. `screen_and_project_links_open_the_exact_mockup` checks the section route, filters and exact deep link. Cover empty data, failed preview, tab close/reopen, and narrow dock focus.
- [ ] **Run Red.** `npx vitest run src/app/conversation/conversation-dock.test.tsx src/app/project-state/mockups-view.test.tsx` fails at the missing Mockups tab or links.
- [ ] **Implement the project query and preview flow.** Reuse dock navigation and add Mockups to the launcher and plus menu. In the child, default to the current design session's results. In the project section, show mockups across the project with an optional Screen filter, readable revision and approval labels and exact selections. Select each HTML page from the saved manifest. A save card in the active child can open that revision in the dock. Keep older selections pinned on SSE refresh. Send approval only for the current explicit revision and refresh its metadata.
- [ ] **Run Green.** Generate API types and run the dock, project-state and stream refresh tests. Inspect iframe attributes and confirm that a missing item is shown alongside the still-usable conversation.
- [ ] **Commit** `feat(web): review and approve mockups beside the conversation`.

## Task 4 · Show the design reference on the React task

**Needs:** Core Task 4 and Web Task 3.

**Files:** Modify `web/src/app/tasks/{details-tab,brief-panel}.tsx` and the tasks contract. Create `web/src/app/tasks/mockup-references.tsx` and `mockup-references.test.tsx`. Update generated API types and code map.

**Interfaces:** `MockupReferences({ projectId, pins }): JSX.Element`. Use the generated task pin type. Links target the project Mockups section with `mockup_id` and `revision`; display any named regions beside each link.

- [ ] **Write the reference tests.** `a_frozen_task_and_its_attempt_link_to_their_original_mockup` asserts that a v2 pin still opens v2 when the query also contains v3, and that `router-status` remains visible in task details and the brief. Check an older task without pins.
- [ ] **Run Red.** `npx vitest run src/app/tasks/mockup-references.test.tsx` fails at the missing exact links.
- [ ] **Implement the reference section.** Render the pins next to the task's existing file list, implementation steps and acceptance criteria. Show the same recorded pins in the attempt's Brief. Return to the exact mockup through the canonical route.
- [ ] **Run Green.** Regenerate types. Run the reference tests and `npm run typecheck`, `npm run lint`, `npm run build` and `npx vitest run src/codemap.test.ts src/architecture`.
- [ ] **Commit** `feat(web): show pinned designs on tasks and attempts`.

## End-to-end acceptance

Run this after both sides are implemented. Use a fixture project for the automated journey. Repeat with an explicitly selected project and the configured real Claude adapter for acceptance.

1. Register the project and approve installation. Record that the single agent file appeared with the expected content. Create a Planner conversation and choose a Screen, such as Rasid's `E15 · Routers`.
2. Ask the Planner to offer a design session for that screen. Start it from its card with the Planner on Codex and confirm Claude opens as its sidebar child. Send a design message, save two revisions and compare both in the Side Panel. Approve v2 explicitly.
3. Return to the Planner. In a draft, pin v2 and write the React instructions. For `/routers`, name `frontend/src/routes/Routers.tsx` as a scoped file, the table and badge components to use, the exact project tokens for each status, the placement and permission of the add action, loading/empty/error behavior, responsive and RTL behavior and the acceptance checks. Pin `router-status` when the task only covers that region.
4. Approve the plan via its ordinary flow. Save a newer design revision. Open the approved task and its executor attempt. Verify the exact v2 link and that the executor retrieves v2 files separately and applies the written instructions. Check the rendered React route against v2 in the browser and attach the verification evidence to the branch.
