# Frontend stages

Where frontend work is now. Masada keeps this file; builders read their task
here and set its status. Task shape: [`AGENTS.md`](./AGENTS.md#a-task-in-stagesmd).

## Now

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

### Waiting for you (branch `feature/external-approvals-queue`)

Plan [`plans/2026-12-05-waiting-for-you.md`](./plans/2026-12-05-waiting-for-you.md), approved by Mohammed 2026-12-05;
shared request `docs/shared/requests/2026-12-05-external-approvals.md` (accepted). Every task is `blocked` until
Hamoud's B-276, B-282 (with `answered`), B-283 and B-284 are built and `api/openapi.json` carries them. Order: F-158,
then F-159 and F-163, then F-160, then F-164, then F-161, then F-162; one builder message runs them one after another.

### F-158 · The web reads what waits for the person
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#what-the-web-needs-from-core
- Read: `web/src/api/contract.yaml`; `web/src/stream/contract.yaml`; the plan's "What the web needs from Core" and "Refresh"; code-map rows for `web/src/api/design.ts`, `web/src/stream/refresh.ts`
- Touch: `web/src/api/schema.d.ts` (by `npm run gen:api` only), `web/src/api/design.ts` (`Waiting`, `WaitingItem`, `AnsweredItem` types; `getWaiting`; `designKeys.waiting` under `designKeys.all`; `waitingQuery(projectId)`; `declineVisionProposal`, `declineMapProposal`, `declineRoadmapProposal`, `declineDecision`), `web/src/api/design.test.ts` (new), `web/src/api/contract.yaml`, `web/src/test/fake-daemon.ts` (`GET /api/projects/p1/waiting` → `{ items: [], answered: [] }`), `web/src/test/contract-fixtures.ts` (one `WaitingItem` per kind, one `AnsweredItem` per outcome, typed against the schema), `web/src/stream/refresh.ts` (`VisionProposalDeclined`, `MapProposalDeclined`, `RoadmapProposalDeclined`, `DecisionDeclined` in `DESIGN_EVENTS`), `web/src/stream/refresh.test.tsx`, `web/src/stream/contract.yaml`, `docs/frontend/codebase/README.md` (row for the new test)
- Needs: B-276, B-282 (with `answered`), B-283, B-284 built; run `npm run gen:api` first
- Done when: `npx vitest run src/api/design.test.ts src/stream/refresh.test.tsx` passes: `waitingQuery` calls `/api/projects/{id}/waiting` with the project id and its key starts with `designKeys.all(projectId)`; each decline call posts its path with `command_id` (a decision also `version`); `a_declined_proposal_refreshes_design` (each of the four events gives the `design` target)

### F-159 · An approval made through a connection names it
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#attribution
- Read: `web/src/app/design/contract.yaml`; `web/src/app/conversation/contract.yaml`; code-map rows for `approved-by.tsx`, `use-proposal-approval.ts`, `decision-proposal-card.tsx`
- Touch: `web/src/app/design/approved-by.tsx` (prop `connectionId?: string | null`; reads `connectionsQuery`; an agent starting `external:` → "Approved through <name>", else "an external agent"), `web/src/app/design/use-proposal-approval.ts` (returns the live proposal's `connection_id`), `web/src/app/design/proposal-approval.tsx` (passes it), `web/src/app/conversation/decision-proposal-card.tsx` (passes `live.connection_id`), `web/src/app/design/approved-by.test.tsx`, `web/src/app/design/contract.yaml`, `web/src/app/conversation/contract.yaml`
- Needs: B-276 (`DecisionRecord.connection_id`), F-158
- Done when: `npx vitest run src/app/design/approved-by.test.tsx` passes with: `external:<grant>` and a known connection reads "Approved through <name>"; an unknown connection reads "Approved through an external agent"; `human` still "Approved by you"; `planner:…` unchanged

### F-163 · Declined shows where proposals are drawn
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#declined-elsewhere
- Read: `web/src/app/design/contract.yaml`; `web/src/app/conversation/contract.yaml`
- Touch: `web/src/app/design/use-proposal-approval.ts` (`Declined` status line, no approve button), `web/src/app/conversation/decision-proposal-card.tsx` (`declined` → "Declined", no Accept), `web/src/app/design/vision-proposal-card.test.tsx`, `web/src/app/conversation/decision-proposal-card.test.tsx`, `web/src/app/design/contract.yaml`, `web/src/app/conversation/contract.yaml`
- Needs: B-283, F-158
- Done when: `npx vitest run src/app/design/vision-proposal-card.test.tsx src/app/conversation/decision-proposal-card.test.tsx` passes with `a_declined_proposal_says_so` and `a_declined_decision_says_so` (no Accept or Approve button)

### F-160 · The Waiting for you page
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#page-projectsprojectidwaiting
- Read: `web/src/app/design/contract.yaml`; the plan's "Page"; code-map rows for `web/src/router.tsx`, the three proposal cards, `proposal-approval.tsx`, `use-proposal-approval.ts`; the `design` row of the Architecture modules table
- Touch: `web/src/app/design/waiting-page.tsx` (new, lazy route module; holds `useProjectEvents`), `web/src/app/design/waiting-card.tsx` (new: kind label, "From <connection name>", the kind's body, Accept, Decline, Skip), `web/src/app/design/decision-card.tsx` (new: a `DecisionRecord`'s title, decision, rationale, source, Accept through `acceptDecision`, the stale line), `web/src/app/design/vision-proposal-card.tsx`, `web/src/app/design/map-proposal-card.tsx`, `web/src/app/design/roadmap-proposal-card.tsx`, `web/src/app/design/proposal-approval.tsx` (optional `buttonLabel` override and an `actions` slot beside the approve button), `web/src/app/design/use-proposal-approval.ts` (a refusal rereads `designKeys.all(projectId)`), `web/src/app/design/index.ts` (comment naming the new lazy module), `web/src/router.tsx` (route `/projects/$projectId/waiting`), `web/src/app/design/waiting-page.test.tsx` (new), `web/src/app/design/contract.yaml`, `docs/frontend/codebase/README.md` (rows for the three new files and the test; the `design` Entry column adds `app/design/waiting-page.tsx`)
- Needs: F-158, F-159
- Done when: `npx vitest run src/app/design/waiting-page.test.tsx src/app/design/vision-proposal-card.test.tsx src/app/design/map-proposal-card.test.tsx src/app/design/roadmap-proposal-card.test.tsx` passes, the new file with `shows_one_item_at_a_time_with_its_position` ("1 of 3", kind, "From <name>"), `skip_moves_to_the_next_and_wraps`, `accept_calls_the_kinds_approve_and_shows_the_next` (one vision, one decision with its version), `decline_calls_the_kinds_decline_and_shows_the_next` (one map, one decision with its version), `next_line_counts_the_other_kinds`, `a_stale_decision_shows_the_changed_line`, `a_refused_accept_rereads_the_waiting_list`, `empty_says_nothing_waits`; and a screenshot of the page on a running `shadows serve` matches the approved mockup

### F-164 · No longer waiting: answered proposals with their approver
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#no-longer-waiting-where-an-answered-proposal-is-seen
- Read: `web/src/app/design/contract.yaml`; the plan's "No longer waiting"
- Touch: `web/src/app/design/answered-list.tsx` (new: the folded section "No longer waiting · N", drawing `waitingQuery`'s `answered` as given, no filter or ordering of its own), `web/src/app/design/waiting-page.tsx` (draws it under the card), `web/src/app/design/answered-list.test.tsx` (new), `web/src/app/design/waiting-page.test.tsx`, `web/src/app/design/contract.yaml`, `docs/frontend/codebase/README.md` (rows for the file and its test)
- Needs: F-158, F-159, F-160
- Done when: `npx vitest run src/app/design/answered-list.test.tsx src/app/design/waiting-page.test.tsx` passes with `a_web_accept_reads_approved_by_you` (Accept on the page; the next read moves the decision to `answered`, outcome `approved`, `approved_by.agent` `human`; the row reads "Approved by you"), `an_mcp_approval_names_its_connection` (an `answered` item with `approved_by.agent` `external:g1`; "Approved through <name>"), `draws_each_outcome_as_core_gives_it` (one `declined`, one `superseded` decision v1, one `outdated`, in Core's order), `an_unknown_connection_reads_an_external_agent`

### F-161 · The sidebar says what waits
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#sidebar-websrcappsidebarproject-listtsx
- Read: `web/src/app/sidebar/contract.yaml`; the plan's "Sidebar"; `web/src/app/sidebar/group-list.tsx` (the `needs_you` dot)
- Touch: `web/src/app/sidebar/project-list.tsx` (first link "Waiting for you" with its count badge; the row's warning dot, folded or open; both gone at zero), `web/src/app/sidebar/project-list.test.tsx`, `web/src/app/sidebar/contract.yaml`
- Needs: F-158, F-160
- Done when: `npx vitest run src/app/sidebar/project-list.test.tsx` passes with `waiting_link_comes_first_with_its_count`, `a_folded_project_shows_the_dot`, `no_badge_or_dot_at_zero`, `a_decline_elsewhere_removes_the_card_and_counts_down` (page open; the fake project stream sends `VisionProposalDeclined` and the next waiting read lacks it: the card goes, the badge drops by one); and a screenshot of the sidebar, open and folded, matches the mockup

### F-162 · The design pages link to the queue
- Status: blocked
- Plan: docs/frontend/plans/2026-12-05-waiting-for-you.md#the-design-pages-from-external-agents-sections
- Read: `web/src/app/design/contract.yaml` (the `list` rule of `external-proposals.tsx`); the plan's section on the design pages (Mohammed's ruling: replace)
- Touch: `web/src/app/design/waiting-link.tsx` (new: "N waiting for you →" for one kind, from `waitingQuery`, to `/projects/$projectId/waiting`; nothing at zero), `web/src/app/design/waiting-link.test.tsx` (new), `web/src/app/design/external-proposals.tsx` and `web/src/app/design/external-proposals.test.tsx` (deleted), `web/src/app/design/vision-editor.tsx`, `web/src/app/design/parts-view.tsx`, `web/src/app/design/roadmap-view.tsx` (the link where the section was), `web/src/app/design/contract.yaml`, `docs/frontend/codebase/README.md` (the `external-proposals.tsx` row out; rows for the link and its test)
- Needs: F-158, F-160, F-164
- Done when: `npx vitest run src/app/design/waiting-link.test.tsx src/app/design/vision-editor.test.tsx src/app/design/parts-view.test.tsx src/app/design/roadmap-view.test.tsx` passes with `counts_the_kinds_waiting_items_and_links_to_the_queue` (two waiting map items, one vision item: the map page reads "2 waiting for you", linking to `/projects/p1/waiting`), `shows_nothing_when_the_kind_has_none`, `no_design_page_offers_approve_for_an_external_proposal`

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
