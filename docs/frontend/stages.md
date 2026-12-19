# Frontend stages

Where frontend work is now. Masada keeps this file; builders read their task
here and set its status. Task shape: [`AGENTS.md`](./AGENTS.md#a-task-in-stagesmd).

## Now

### Project roles and independent design

[Approved plan](plans/2026-12-12-project-agent-roles.md) · follow its file scopes and focused tests.

PR #83 (`ec9a1dbe`) is on `main`: native extensions (F1 to F9), the project roles (F1 to F5 and F3a), the resizable conversation dock (F-168 to F-171) and the designers' settings (F-172). PR #82 (`2bdb2c81`) is on `main`: the Rasid run's Run tab, checks panel and spent line (F-165 to F-167). Their tasks are in the Shipped table; F-173 to F-175 stay open.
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

### F-183 through F-192 · Performance and versions, the web packets

[Performance plan](plans/2026-12-16-performance.md) and
[versions plan](../backend/plans/2026-12-16-versions-and-releases.md) (both approved by Mohammed,
2026-12-18) · each task is one packet there: files, interfaces, RED/GREEN commands and commit
subject. A packet that consumes a backend wire change starts after that backend task and its
shared request are done.

- F-183 · P3a Request deadlines, cancellation and retry classification (after B-299) (done)
- F-184 · P3b Visible slow requests and safe recovery (done)
- F-185 · P6 One multiplexed connection per tab (done 2026-12-18; the decision point held: 4 windows pass, 6 windows and 10 tabs still starve, so F-192 follows)
- F-186 · P8a Page transport and a race-safe transcript cache (after B-303) (done)
- F-187 · P8b Connect refresh, streamed reply and editable cards (after F-185); it also releases a thread's flights on final unmount, which F-186 left with no caller yet (done)
- F-188 · P9a Measure logical blocks and preserve row state (done)
- F-189 · P9b Return to current output with NYLRA (done)
- F-190 · P10 Compare the baseline and prove recovery (after F-192) (done)
- F-191 · R4 The web reads the versions (after B-307) (done)
- F-192 · P11b Every tab shares one event connection through a worker (after B-309; packet P11b of the [approved plan](plans/2026-12-18-one-stream-per-browser.md), Mohammed, 2026-12-18) (done)

### F-177 through F-182 · NYLRA activity motion

[Approved plan](plans/2026-12-16-nylra-activity-motion.md) · run in order, each with the plan's
files, RED/GREEN commands and web gates. References: `assets/nylra/`.

- F-177 · T1 Static NYLRA artwork in the workspace menu (done)
- F-178 · T2 Seven deterministic poses and animation (amends the LOOK motion line) (done)
- F-179 · T3 One activity projection for the open conversation (done)
- F-180 · T4 Show the same state in Chat Mode, Agent Mode and the header (done)
- F-181 · T5 Mirror activity beside the selected sidebar conversation (done)
- F-182 · T6 Development motion preview from Companion Studio (web on 5173, studio on 5174) (done)

### F-176 · Tool calls as separate rows that open to their command and result


Mohammed (2026-12-16), with a screenshot of Claude's desktop app: the "Ran N tools" box is one
header with a chevron, then one row per tool call, rows divided by a thin line inside one
framed list, no numbering and no inner "Used 10 tools, searched 2 times" box. Each row opens on
its own and fetches the call's detail from B-296's routes only when opened (thread or attempt,
by the row's call id): its input (a command in a code block) and below it its output, with a
note when either was cut. While it loads the row shows a skeleton; `available: false` says
"Details are no longer available" (the CLI's transcript was removed). A live row has no detail
until it ends. Diffs keep their current view inside the row. Depends on B-296.

- Where a row finds its detail: `ToolStep` gains `callId` (the card's `id`, or the live
  frame's `id`) in `activity-rows.ts`. `Messages` gains an optional `toolSource:
  {kind: 'thread' | 'attempt', id: string}` and passes it to `ToolGroup`: the open conversation
  (`conversation.tsx`) passes its thread, the executor's Run tab (`executor-run.tsx`) passes the
  attempt (add `id` to its `ExecutorThread` pick), and the deleted conversation passes none, so
  its rows do not open. Thread query in `web/src/api/threads.ts`, attempt query in
  `web/src/api/runs.ts`.
- Files: `web/src/app/conversation/turn-box.tsx`, `tool-group.tsx` and their tests,
  `activity-rows.ts` and its test, `messages.tsx`, `conversation.tsx`, `executor-run.tsx`,
  a query for the detail in `web/src/api/` beside the threads and runs queries,
  `web/src/api/schema.d.ts` regenerated (`npm run gen:api`), the conversation `contract.yaml`
  and the frontend code map if a file is added.
- Keep: live rows (no input/output yet) and their spinner, status icons, durations, hash links
  opening the box, and the Agent board's counts.
- Tests: a row opens and closes alone and fetches once; a command shows in a code block above
  its output; a cut output says so; `available: false` shows its line; no fetch for a row
  never opened or still live.

Status: done in `02e8c607`, `520b49d6` (one header, one-line rows) and `44166940` (detail tests). Checked in the browser 2026-12-16 on a Rasid executor thread: rows open alone to the command and its real output.

### F-173 through F-175 · Linked conversations, previews and task references

- [Tasks 2–4](plans/2026-12-10-ui-ux-mockups.md) implemented in `a77873d4`, `ec2b5338`, `fe5b0aac`.
- Pending browser acceptance of the full design journey with both crossed provider pairs.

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
| #82 | The Rasid run's Run tab draws the executor as the conversation does, the checks panel says what the confirmation waits for, and each attempt's spend and the plan total (plan `docs/frontend/plans/2026-12-07-improvements.md` at `2bdb2c81`) | F-165 to F-167 | `2bdb2c81` |
| #83 | Native extensions: project settings by agent, the Extensions page and both markets, native changes, access per role, the Claude catalog in publisher sections and plugins (F1 to F9; plan `docs/frontend/plans/2026-12-13-native-extensions.md` at `ec9a1dbe`); the project role picker and designer icons (F1 to F5 and F3a; plan `docs/frontend/plans/2026-12-12-project-agent-roles.md`, joint acceptance open); the resizable conversation dock (F-168 to F-171; plan `docs/frontend/plans/2026-12-10-resizable-conversation-side-panel.md`, browser acceptance open); the designers' settings (F-172) | F1 to F9 (native), F1 to F5 and F3a, F-168 to F-172 | `ec9a1dbe` |

Dropped without being built: F-99 and F-101 (covered by F-102's brief panel and F-116's server list; the rest is in [future](../core/future.md)), F-100 (with B-102), F-104 and F-105 (with the repair plan; slice 6 replanned them as F-121 to F-124). Their entries and plan are at `d997393a`.

PRs #59 and #66 have no `F-` task. Two composer fixes in PR #61 have none either: `1b85b6e6`
(the textarea grows to 192px) and `e6e6e9cf` (`dir="auto"`, so Arabic runs right to left).

### Known and left

- The light palette and F-114's composer tiles are recorded in `docs/evidence/2026-11-18-visual-acceptance.md`.
  Left to Mohammed: the tiles inside a sent message and the desktop login item (start with Windows).
- After PR #79 (`6680cfd8`), web `architecture.test.ts` runs near its 60 s limit; no task yet.
- Native extensions (PR #83, `ec9a1dbe`): F7's live CLI acceptance and F9's live visual acceptance are with Mohammed. The fixture and layout evidence is in `docs/evidence/2026-12-14-extensions-web.md`.
- Project roles: the preview API lacks the saved task evidence before delivery; Core exposes it on the destination card. The joint real-provider journey stays open (`docs/frontend/plans/2026-12-12-project-agent-roles.md#joint-acceptance`).
- Resizable dock: the browser acceptance in `docs/frontend/plans/2026-12-10-resizable-conversation-side-panel.md#browser-acceptance` is not yet run.
- Rasid run: F-165's tool cards and F-167's Report line are checked live during B-290 (`docs/backend/stages.md`).

### Before a new task

Its shared request must be accepted and its backend response must exist. Expand the API hooks,
routing, event refresh, contracts and code-map paths first. The old mockup's `Built` label is not
evidence of completion.
