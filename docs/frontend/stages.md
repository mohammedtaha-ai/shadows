# Frontend stages

Where frontend work is now. Masada keeps this file; builders read their task
here and set its status. Task shape: [`AGENTS.md`](./AGENTS.md#a-task-in-stagesmd).

## Now

### Native extensions

[Approved plan](plans/2026-12-13-native-extensions.md) · follow each packet's files and tests.

- [x] F1: Reorganize project settings by agent and preserve the current features · Visual approval and accepted packet. Uses current APIs independently of B1.
- [x] F2: Open Extensions above Settings and browse both markets · B1 and B2 schemas. F1 can ship separately.
- [x] F3: Inspect components and show who manages each extension · F2 and B3
- [x] F4: Confirm native changes and recover a lost result · F3, B4 and B5 routes
- [x] F5: Assign capabilities from an item or a role without changing installation · F1, F3, F4, B6. B7/B8 determine which rows can be enabled.
- [x] F6: Make Browse marketplace a round trip from the selected agent · F1–F5
- [x] F7: Validate the approved layout and release paths · F6, B9. Fixture and layout evidence in `docs/evidence/2026-12-14-extensions-web.md`; live CLI acceptance pending Mohammed.
- [x] F8: Show the Claude catalog in publisher sections · B10. Approved 2026-12-14 with the catalog-sections mockup
- [x] F9: Agent access lists plugins (automated checks passed, live visual acceptance with Mohammed) · B12. Plugins first, then plugin-less skills; a plugin page with a switch per skill. Approved 2026-12-15

### Project roles and independent design

[Approved plan](plans/2026-12-12-project-agent-roles.md) · follow its file scopes and focused tests.

- [x] F1: Replace project conversation bubbles with role icons
- [x] F2: Pick CLI and role before sending
- [x] F3: Select and revise standalone targets in the same session
- [x] F3a: Review suggestions from the designer
- [x] F4: Start design from a Screen or an existing task
- [x] F5: Choose reference-only or ask the Planner

F5 covers explicit confirmation, exact-revision delivery, and idempotent question recovery.
Core exposes saved task evidence on the destination card. The preview API lacks this evidence
before delivery. Joint real-provider acceptance remains open.


PR #81 (`4345a65d`) is on `main`: the "Waiting for you" queue (F-158 to F-164). The page lists each proposal and
decision that waits for the person, with Accept, Skip and Decline; the sidebar counts them; the design pages link to
the queue; an approval made through an external connection names it; declined and answered items show what became
of them. Its entries are in this file at `4345a65d`.
PR #80 (`ec50f66f`) is on `main`: external agents like the Planner in the web (F-153 to F-157): Settings gives each
connection its Stop hooks, external vision, map and roadmap proposals are approved on their own page, and the task page
says when an external agent chose the executor or waits for its result. Their entries are in this file at `ec50f66f`.
PR #78 (`261c1abe`) is on `main`: the delivery links on Roadmap, Map, State and the plan graph (F-150 to F-152), and
named external connections with an editable project scope (F-149). PR #77 (`3b17985f`) is on `main`: the Planner's
project switches (F-145 to F-148). PR #76 (`e7b9332`): the project recheck on the plan page (F-137, F-138) and the
screens that follow the stream instead of polling (F-139 to F-144). The project's state view, its ER diagram and screen
flow, and `code_where` in the web (F-130 to F-136) are on `main` in PR #75 (`4d69977d`).

Every task's checks run from `web/`: the tests it names, then `npm run typecheck`, `npm run lint`,
`npm run build` and `npx vitest run src/codemap.test.ts src/architecture`.

### F-168 · Open the conversation dock from the compact header
- Status: done
- Plan: [Task 1](plans/2026-12-10-resizable-conversation-side-panel.md#task-1--compact-header-and-dock-shell)
- Read: `web/src/app/conversation/contract.yaml`
- Touch: Task 1 **Files**
- Needs: none
- Verified: 20 conversation tests, typecheck, lint, build and 82 code map and architecture checks.

### F-169 · Resize the conversation dock
- Status: done
- Plan: [Task 2](plans/2026-12-10-resizable-conversation-side-panel.md#task-2--resize-the-dock-without-losing-conversation-space)
- Read: `web/src/app/conversation/contract.yaml`
- Touch: Task 2 **Files**
- Needs: F-168
- Verified: divider tests, lint, production build and 82 code map and architecture checks.

### F-170 · Open the existing plan graph inside the dock
- Status: done
- Plan: [Task 3](plans/2026-12-10-resizable-conversation-side-panel.md#task-3--project-plans-and-the-existing-graph)
- Read: `web/src/app/conversation/contract.yaml`, `web/src/app/workflows/contract.yaml`
- Touch: Task 3 **Files**
- Needs: F-169
- Verified: 16 conversation tests cover manual selection, the focused composer and Planner frames. Lint, build and 82 architecture checks passed.

### F-171 · Watch the selected execution inside the dock
- Status: done
- Plan: [Task 4](plans/2026-12-10-resizable-conversation-side-panel.md#task-4--open-live-executor-activity-in-the-dock)
- Read: `web/src/app/tasks/contract.yaml`, `web/src/stream/contract.yaml`, `web/src/api/contract.yaml`
- Touch: Task 4 **Files**
- Needs: F-168 and B-291 with generated OpenAPI
- Verified: dock, stream refresh and read-only Run tab tests pass. The execution test keeps the selected attempt pinned when new attempts refresh the project list. Lint and production build pass.

### F-172 · Configure project UI/UX designers

- Status: done
- Plan: [Task 1](plans/2026-12-10-ui-ux-mockups.md#task-1--configure-the-codex-designer-and-install-the-claude-project-agent)
- Read: `web/src/app/project-settings/contract.yaml`, `web/src/app/new-project/contract.yaml`, `web/src/api/contract.yaml`
- Touch: Task 1 **Files**, including the shared instructions editor and library query
- Needs: B-292
- Verified: 112 frontend tests including onboarding, settings, code map and architecture. Typecheck, lint and production build pass.

### F-173 through F-175 · Linked conversations, previews and task references

- [Tasks 2–4](plans/2026-12-10-ui-ux-mockups.md) implemented in `a77873d4`, `ec2b5338`, `fe5b0aac`.
- Pending browser acceptance of the full design journey with both crossed provider pairs.

### Improvements from the Rasid run (branch `feature/improvements`)

Plan [`plans/2026-12-07-improvements.md`](./plans/2026-12-07-improvements.md), approved by Mohammed 2026-12-07;
shared request `docs/shared/requests/2026-12-07-improvements.md` (accepted). B-285 and B-289 supply the API in
`api/openapi.json`. Live acceptance is B-290.

### F-165 · The Run tab draws the executor as the conversation does
- Status: done
- Plan: docs/frontend/plans/2026-12-07-improvements.md#f-165--the-run-tab-draws-the-executor-as-the-conversation-does
- Read: `web/src/app/conversation/contract.yaml`; `web/src/app/conversation/messages.tsx` (`Messages` props); `web/src/app/conversation/use-conversation.ts`
- Touch: the plan's F-165 **Files**
- Widened: `web/src/app/conversation/messages.tsx` and `web/src/app/conversation/entry.tsx` (`readOnly` and `emptyText`, so the Run tab mounts no answer card), `web/src/app/tasks/task-page.tsx` (passes `projectId`)
- Needs: none (no API change)
- Verified: Run tab tests cover recorded and live tool cards, the recorded harness and read-only permissions. Task-page, typecheck, lint, build, codemap and architecture passed.
- Live acceptance: Mohammed captures a running executor's tool cards during B-290.

### F-166 · The checks panel says what the confirmation waits for
- Status: done
- Plan: docs/frontend/plans/2026-12-07-improvements.md#f-166--the-checks-panel-says-what-the-confirmation-waits-for
- Read: `web/src/app/tasks/contract.yaml`; `web/src/stream/contract.yaml`; `web/src/stream/refresh.ts`
- Touch: the plan's F-166 **Files**
- Widened: `web/src/app/check-row.tsx` (each row's HEAD range), `web/src/app/tasks/report-tab.tsx` (passes the project), `web/src/app/tasks/task-page.test.tsx` (the new checks shape)
- Needs: B-285 built; run `npm run gen:api` first
- Verified: task, stream and API tests passed, with typecheck, lint, build, codemap and architecture.

### F-167 · What each attempt spent, and the plan's total
- Status: done
- Plan: docs/frontend/plans/2026-12-07-improvements.md#f-167--what-each-attempt-spent-and-the-plans-total
- Read: `web/src/app/tasks/contract.yaml`; `web/src/app/workflows/contract.yaml`; `web/src/api/contract.yaml`
- Touch: the plan's F-167 **Files**
- Widened: `web/src/app/spent-line.tsx` and `web/src/app/spent-line.test.tsx` in place of `web/src/app/tasks/` (the plan header draws it too, so it is shared); `web/src/app/tasks/task-page.tsx`, `web/src/app/tasks/task-page.test.tsx`, `web/src/stream/refresh.test.tsx`, `web/src/stream/contract.yaml`
- Needs: B-289 built, F-166 (both touch `web/src/api/runs.ts` and the fixtures); run `npm run gen:api` first
- Verified: usage formatting, Report and plan-page tests passed, with typecheck, lint, build, codemap and architecture.
- Live acceptance: Mohammed checks the Report line and plan total during B-290.

### Shipped

A shipped task's entry, and its plan once deleted, are in this file in Git at the commit named.

| PR | Work | Tasks | Entries at |
|---|---|---|---|
| #40 | The settings dialog | F-2 to F-12, F-14, F-15 | `1a2b601` |
| #41 | Architecture restructuring, web side | F-1, F-23 to F-25 | `c7e7bac4` |
| #43 | W-1 to W-8 | F-16, F-17, F-26, F-27, F-29 to F-32 | `ca618f89` |
| #44 | W-9, W-10, W-12, W-13 | F-20, F-21, F-33 to F-44 | `4d5c022d` |
| #45 | The context ring shows the summary only | F-22 | `29ddfd88` |
| #46 | Each settings form saves only what changed | F-28 | `e95b79c3` |
| #47 | W-11, with B-14 to B-18 | F-45 to F-49 | `4f23c717` |
| #48 | Web polish | F-50 to F-61 | `ce31036d` |
| #49 | AYLUL agents and panel, and the AI Studio UI migration | F-62 to F-76, F-77 (accepted 2026-11-03) | `b40e077b`, `a7b4009c` |
| #51 | The agent form starts empty; the background tasks panel | F-78, F-79 | `16da6b8c` |
| #52, #53 | Per-tool permissions in the agent form | F-80 | `9c7c7e5a` |
| #54 | Agent groups in the main window | F-81 to F-85 | `9e5b9ab2` |
| #57 | Planner context, the inspection view | F-86 to F-89 | `1b413fc4` |
| #60, #61 | Structure and depth, slices 2 to 5 (tried in the browser 2026-11-07) | F-90 to F-95 | `b64242a7`, `a4f89386` |
| #62 to #64 | Conversation order, Codex, the task page | F-96, F-97, F-98 | `3a443ea0`, `217d7540`, `c71b263d` |
| #65 | Task page review, the Diff tab, the Planner's notices | F-106 to F-113 | `617d806f` |
| #67 | Conversation images, the question card, Settings › Code | F-114 to F-116 | `db760593` |
| #68 | Attempt briefs and contract conflicts on the task page and in the Planner's notices | F-102, F-117 to F-120 (skeleton loading and task-page follow-ups) | `d73bb646` |
| #69 | Checks on the task's Report tab, the done reason under its title, and replies in the conversation | F-103 | `4031168f` |
| #70 | Interrupted and stopped attempt cards, the recheck card, decisions with Accept and in the attempt brief (shared request `docs/shared/requests/2026-11-16-slice-6-stop-control.md` at `e78e07dc`) | F-121 to F-124 | `449d4f95` |
| #71 | Executor choice on a task and in a new conversation | F-125 | `0e281585` |
| #72 | Settings › Code as one collapsible row, the plan page's real progress (its read is in `docs/backend/stages.md` at `753b26a4`), the visual acceptances recorded | F-126 to F-128 | `753b26a4` |
| #73 | The Report tab shows the `contract` check as Shadows' own (F-129; plan `docs/backend/plans/2026-11-19-code-record.md` at `7b7abec`) | F-129 | `7b7abec` |
| #75 | The project's state view, its ER diagram and screen flow, pinned elements in plan review and in the attempt brief, `code_where` and its contract inputs and return (the shared requests `docs/shared/requests/2026-11-19-project-state-and-diagrams.md` and `docs/shared/requests/2026-11-19-code-where.md`) | F-130 to F-136 | `4d69977d` |
| #76 | The project recheck on the plan page and its live terminal panel; the screens follow the project stream instead of polling (B-208 to B-210 in `docs/backend/stages.md` at `e7b9332`) | F-137 to F-144 | `e7b9332` |
| #77 | The Planner's project switches: the agent form's switch shared, the project's switch calls, the section "What the Planner may use", and a library change reaching the switches (plan `docs/frontend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`; shared request `docs/shared/requests/2026-11-25-planner-project-switches.md`) | F-145 to F-148 | `3b17985f` |
| #78 | External connections: names and editable project scope (F-149; plan `docs/backend/plans/2026-11-26-external-connection-management.md` at `261c1abe`); related tasks on Roadmap, Map and State, approval requirements and return links, and real dependency status on the plan graph (F-150 to F-152; plan `docs/frontend/plans/2026-11-26-delivery-traceability.md` at `261c1abe`) | F-149 to F-152 | `261c1abe` |
| #80 | External agents like the Planner: Settings → External agents gives each connection its Stop hooks to copy (F-153, F-157); external vision, map and roadmap proposals approved on their own page (F-154); the task page says an executor was chosen by an external agent (F-155) and when its result waits for its author (F-156); the shared request `docs/shared/requests/2026-11-28-external-agents-like-the-planner.md` | F-153 to F-157 | `ec50f66f` |
| #81 | The "Waiting for you" queue: the web reads what waits for the person (F-158); an approval through a connection names it (F-159); the page with Accept, Skip and Decline (F-160); the sidebar's count and dot (F-161); the design pages link to the queue in place of their external sections (F-162); declined proposals and decisions (F-163); answered items with their approver (F-164); plan `docs/frontend/plans/2026-12-05-waiting-for-you.md` at `4345a65d` | F-158 to F-164 | `4345a65d` |

Dropped without being built: F-99 and F-101 (covered by F-102's brief panel and F-116's server list; the rest is in [future](../core/future.md)), F-100 (with B-102), F-104 and F-105 (with the repair plan; slice 6 replanned them as F-121 to F-124). Their entries and plan are at `d997393a`.

PRs #59 and #66 have no `F-` task. Two composer fixes in PR #61 have none either: `1b85b6e6`
(the textarea grows to 192px) and `e6e6e9cf` (`dir="auto"`, so Arabic runs right to left).

### Known and left

- The light palette and F-114's composer tiles are recorded in `docs/evidence/2026-11-18-visual-acceptance.md`.
  Left to Mohammed: the tiles inside a sent message and the desktop login item (start with Windows).
- After PR #79 (`6680cfd8`), web `architecture.test.ts` runs near its 60 s limit; no task yet.

### Before a new task

Its shared request must be accepted and its backend response must exist. Expand the API hooks,
routing, event refresh, contracts and code-map paths first. The old mockup's `Built` label is not
evidence of completion.
