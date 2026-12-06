# Waiting for you

Status: **approved** by Mohammed, 2026-12-05. Its tasks are F-158 to F-164 in
[`../stages.md`](../stages.md). Branch:
`feature/external-approvals-queue` (from `ec50f66f`).

**Goal.** Every external proposal nobody has answered (vision, map, roadmap, decision) waits
in one place in the web: a "Waiting for you" page per project, with a count in the sidebar.
The Planner's own proposals stay as cards in its conversation.

**Rulings (Mohammed, 2026-12-05).** An external Claude Code asks the person with its own
question tool, then approves through MCP; Shadows records that as made through the
connection. The queue is the web's place for every external proposal nobody answered.
The person can Decline a proposal for good. Design from the approved mockup.

**Backend.** [`docs/backend/plans/2026-12-05-external-approvals.md`](../../backend/plans/2026-12-05-external-approvals.md)
(Hamoud): B-276 gives `DecisionRecord` its `thread_id`, `grant_id`, `connection_id`; B-282
gives Core's "what waits" read; B-283 the `Declined` state and its events; B-284 the four
`decline` routes. Shared request:
[`docs/shared/requests/2026-12-05-external-approvals.md`](../../shared/requests/2026-12-05-external-approvals.md).

## What the web needs from Core

One read, one rule in Core: which proposals wait for the person (external, pending, not
outdated; a decision's latest revision while `proposed`). The web never derives it.

`GET /api/projects/{id}/waiting` → `Waiting { items: WaitingItem[], answered: AnsweredItem[] }`:

- `WaitingItem` is tagged by `kind`: `vision` (a `VisionProposal`), `map` (`MapProposal`),
  `roadmap` (`RoadmapProposal`), `decision` (`DecisionRecord`), with the record's own fields
  beside `kind`.
- `items` is ordered oldest first by `created_at`, then by id (an explicit order, never
  insertion order).

Hamoud took this into B-282 (the shared request is `accepted`, 2026-12-05): no counts, the
items give both. The badge is `items.length`.

The same read, in the same snapshot, also gives what no longer waits (Codex review 2, P1;
taken into B-282 by Hamoud, 2026-12-05, no bound on `answered`):

- `answered: AnsweredItem[]`, each `{ outcome, item }`: `item` a `WaitingItem` (same tagged
  shape), `outcome` decided by Core: `approved`, `declined`, `superseded` or `outdated`.
- Every external proposal and decision revision not in `items`. A decision v1 left
  `proposed` after v2 was proposed reads `superseded`; an `accepted` v1 stays `approved`
  until v2 is accepted. Core decides it, not the web.
- Newest first by `created_at`, then by id.

The web never works out an outcome or a membership; it draws both lists as given.

Decline, as the shared request gives it: `POST …/vision-proposals/{proposal_id}/decline`,
`…/map-proposals/{proposal_id}/decline`, `…/roadmap-proposals/{proposal_id}/decline` with
`{ command_id }`, and `…/decisions/{decision}/decline` with `{ command_id, version }`. A
proposal's `status` may be `Declined`, a decision's `state` `declined`.

## Design

### Sidebar (`web/src/app/sidebar/project-list.tsx`)

- Inside an open project, the first link is **Waiting for you**, above conversations and
  plans, with a count badge. It goes to `/projects/$projectId/waiting`.
- The project row carries the warning dot `group-list.tsx` uses for `needs_you`
  (`size-2 rounded-full bg-warning`, `role="img"`, `aria-label="Waiting for you"`), shown
  whether the project is folded or open.
- At zero the badge and the dot are gone; the link stays, so the page is always reachable.
- Each listed project reads `waitingQuery(projectId)`. The open project's stream (held by
  the shell) refreshes it on design events; a folded project's count refreshes when the
  window regains focus (TanStack Query's default). The person answers an external agent in
  another window, so coming back to the web is the moment it matters. No polling.

### Page (`/projects/$projectId/waiting`)

- Shows one card at a time, headed **1 of N** (N = `items.length`).
- The card: its kind (**Decision D3**, **Vision item**, **Map change**, **Roadmap change**),
  **From <connection name>** (`connectionsQuery` by `connection_id`; "an external agent" when
  not found), then the kind's own content: for a decision its title, decision and rationale;
  for the others the existing card body.
- **Accept** approves through the existing call (vision, map and roadmap approve;
  `acceptDecision` with the item's `version`). On success the design cache is refreshed, the
  item leaves Core's list, and the page shows the item now at the same position.
- **Decline** declines it for good through the kind's decline call (a decision with its
  `version`), with the same command-id retry as Accept; the item leaves Core's list and the
  page shows the next. No confirm step: the person reads the card before pressing.
- **Skip** leaves it pending and shows the next item; after the last, the first.
- A **Next: …** line names the kinds of the other waiting items, with counts
  ("Next: 2 decisions, 1 map change"). Hidden when nothing else waits.
- When the item was answered a moment before (the agent approved it, or a newer version
  arrived), an Accept or Decline refusal shows as today (`DECISION_STALE`: "This decision changed";
  other refusals through `ErrorLine`) and the reread list moves on.
- Empty: "Nothing is waiting for you." with a link to the project's workspace.
- The page holds the project stream (`useProjectEvents`), so a proposal that arrives, or is
  approved or declined elsewhere (the agent, another tab), appears or leaves at once.
- A refused Accept or Decline (stale, no longer pending, declined) rereads the whole design
  cache (`designKeys.all`), so the waiting list and the kind's list both catch up; today
  `use-proposal-approval.ts` rereads only the kind's list.
- A first map carrying a waiver still needs the person's button (Core's rule): its card
  keeps "Accept map and waivers"; every other card's button reads "Accept".

### No longer waiting (where an answered proposal is seen)

The queue holds only what waits, so an external proposal once answered would show nowhere
with its approver (Codex review, P1). The page has a second section, **No longer waiting**,
under the card, drawn from Core's `answered` as given:

- One row each: the kind label, the title or text, **From <connection name>**, then the
  outcome: `approved` → the item's `approved_by` through `ApprovedBy` ("Approved by you" for a
  web click, "Approved through <connection name>" for an approval made through MCP);
  `declined` → "Declined"; `superseded` → "Superseded"; `outdated` → "Outdated — ask its
  agent to propose again".
- Folded by default with its count ("No longer waiting · 7"), so the queue stays the page's
  subject.
- The connection name comes from the record's own `connection_id`; when the connection no
  longer lists it, "an external agent".
- `items` and `answered` come from one read, so a new proposal can never show as answered
  while the lists catch up.

### Attribution

`ApprovedBy` gains the third line the shared request asks for: an `approved_by.agent`
starting `external:` reads **Approved through <connection name>** (the proposal's
`connection_id` through `connectionsQuery`), never "Approved by you". The prefix only picks
the line; the agent string stays opaque.

### The design pages' "From external agents" sections

**Ruling (Mohammed, 2026-12-05): replace them.** External proposals are approved in one
place, the queue. On the vision, map and roadmap pages each section gives way to one line,
**N waiting for you →**, linking to `/projects/$projectId/waiting`, where N counts that
kind's items in Core's waiting read. The line shows only when that kind has items waiting.
Answered external proposals keep their approver in "No longer waiting" (F-164), so nothing is
lost. `external-proposals.tsx` and its web-side filter (`thread_id === null`, `Pending`, not
`outdated`) are removed; nothing else uses them.

### Refresh

Core's project stream carries B-283's four events (`VisionProposalDeclined`,
`MapProposalDeclined`, `RoadmapProposalDeclined`, `DecisionDeclined`). `refresh.ts` adds them
to `DESIGN_EVENTS`. `waitingQuery`'s key sits under `designKeys.all`, so every design event
already rereads it with the lists; no second refresh path.

### Declined elsewhere

Wherever a proposal card is drawn (a conversation's vision, map, roadmap and decision cards),
Core's `Declined` status or `declined` state reads **Declined**, with no Accept or Approve
button.

## Tasks

Checks for every task, from `web/`: the tests it names, then `npm run typecheck`,
`npm run lint`, `npm run build` and `npx vitest run src/codemap.test.ts src/architecture`.

### F-158 · The web reads what waits for the person

- Needs: B-276, B-282 (with `answered`), B-283 and B-284 built, `api/openapi.json` carrying
  `/api/projects/{id}/waiting` and the four `decline` paths.
- Touch: `web/src/api/schema.d.ts` (by `npm run gen:api` only), `web/src/api/design.ts`
  (`Waiting`, `WaitingItem` types; `getWaiting`; `designKeys.waiting` under
  `designKeys.all`; `waitingQuery(projectId)`; `declineVisionProposal`, `declineMapProposal`,
  `declineRoadmapProposal`, `declineDecision`), `web/src/api/design.test.ts` (new),
  `web/src/api/contract.yaml`, `web/src/test/fake-daemon.ts`
  (`GET /api/projects/p1/waiting` → `{ items: [], answered: [] }`), `web/src/test/contract-fixtures.ts`
  (one `WaitingItem` per kind and one `AnsweredItem` per outcome, typed against the schema), `web/src/stream/refresh.ts` (the four
  `*Declined` events in `DESIGN_EVENTS`), `web/src/stream/refresh.test.tsx`,
  `web/src/stream/contract.yaml`, `docs/frontend/codebase/README.md` (row for the new test).
- Done when: `npx vitest run src/api/design.test.ts` passes: `waitingQuery` calls the route
  with the project id; its key starts with `designKeys.all(projectId)`, so `invalidateDesign`
  refreshes it; each decline call posts its path with `command_id` (a decision also `version`).
  And `npx vitest run src/stream/refresh.test.tsx` passes with
  `a_declined_proposal_refreshes_design` (each of the four kinds gives the `design` target).
- About 30 minutes.

### F-159 · An approval made through a connection names it

- Needs: B-276 (`DecisionRecord.connection_id`).
- Touch: `web/src/app/design/approved-by.tsx` (prop `connectionId?: string | null`; reads
  `connectionsQuery`; `external:` → "Approved through <name>"),
  `web/src/app/design/use-proposal-approval.ts` (returns the live proposal's
  `connection_id`), `web/src/app/design/proposal-approval.tsx` (passes it),
  `web/src/app/conversation/decision-proposal-card.tsx` (passes `live.connection_id`),
  `web/src/app/design/approved-by.test.tsx`, `web/src/app/design/contract.yaml`,
  `web/src/app/conversation/contract.yaml`.
- Done when: `npx vitest run src/app/design/approved-by.test.tsx` passes with new cases:
  `external:<grant>` with a known connection reads "Approved through <name>"; unknown
  connection reads "Approved through an external agent"; `human` still "Approved by you";
  `planner:…` unchanged.
- About 30 minutes.

### F-160 · The Waiting for you page

- Needs: F-158, F-159.
- Touch: `web/src/app/design/waiting-page.tsx` (new, lazy route module),
  `web/src/app/design/waiting-card.tsx` (new: kind label, From line, the kind's body, Accept,
  Decline and Skip), `web/src/app/design/decision-card.tsx` (new: a `DecisionRecord`'s title,
  decision, rationale, source, with Accept through `acceptDecision` and the stale line),
  `web/src/app/design/vision-proposal-card.tsx`, `map-proposal-card.tsx`,
  `roadmap-proposal-card.tsx`, `proposal-approval.tsx` (optional `buttonLabel` override and an
  `actions` slot drawn beside the approve button), `use-proposal-approval.ts` (a refusal
  rereads `designKeys.all(projectId)`, not only the kind's list), `web/src/app/design/index.ts` (comment
  naming the new lazy module), `web/src/router.tsx` (route `/projects/$projectId/waiting`),
  `web/src/app/design/waiting-page.test.tsx` (new), `web/src/app/design/contract.yaml`,
  `docs/frontend/codebase/README.md` (rows for the three new files and the test; the
  `design` Entry column adds `app/design/waiting-page.tsx`).
- Done when: `npx vitest run src/app/design/waiting-page.test.tsx` passes:
  `shows_one_item_at_a_time_with_its_position` ("1 of 3", kind, "From <name>");
  `skip_moves_to_the_next_and_wraps`; `accept_calls_the_kinds_approve_and_shows_the_next`
  (one vision, one decision with its version); `decline_calls_the_kinds_decline_and_shows_the_next`
  (one map, one decision with its version); `next_line_counts_the_other_kinds`;
  `a_stale_decision_shows_the_changed_line`; `a_refused_accept_rereads_the_waiting_list`;
  `empty_says_nothing_waits`.
  Plus the existing card tests: `npx vitest run src/app/design/vision-proposal-card.test.tsx
  src/app/design/map-proposal-card.test.tsx src/app/design/roadmap-proposal-card.test.tsx`.
- Visual: a screenshot of the page against the approved mockup, in the browser on a running
  `shadows serve`.
- About 2 hours.

### F-161 · The sidebar says what waits

- Needs: F-158, F-160 (the route the link opens).
- Touch: `web/src/app/sidebar/project-list.tsx` (the first link with its badge; the row's
  dot), `web/src/app/sidebar/project-list.test.tsx`, `web/src/app/sidebar/contract.yaml`.
- Done when: `npx vitest run src/app/sidebar/project-list.test.tsx` passes:
  `waiting_link_comes_first_with_its_count`; `a_folded_project_shows_the_dot`;
  `no_badge_or_dot_at_zero`; `a_decline_elsewhere_removes_the_card_and_counts_down` (with the
  page open, the fake project stream sends `VisionProposalDeclined` and the next waiting read
  lacks it: the card goes, the badge drops by one).
- Visual: a screenshot of the sidebar (open and folded) against the mockup.
- About 1 hour.

### F-162 · The design pages link to the queue

- Needs: F-158, F-160, F-164.
- Touch: `web/src/app/design/waiting-link.tsx` (new: "N waiting for you →" for one kind, from
  `waitingQuery`; nothing at zero), `web/src/app/design/waiting-link.test.tsx` (new),
  `web/src/app/design/external-proposals.tsx` and `external-proposals.test.tsx` (deleted),
  `web/src/app/design/vision-editor.tsx`, `parts-view.tsx`, `roadmap-view.tsx` (draw the link
  where the section was), `web/src/app/design/contract.yaml` (the `list` rule replaced by the
  link's), `docs/frontend/codebase/README.md` (the `external-proposals.tsx` row out; rows for
  the link and its test).
- Done when: `npx vitest run src/app/design/waiting-link.test.tsx
  src/app/design/vision-editor.test.tsx src/app/design/parts-view.test.tsx
  src/app/design/roadmap-view.test.tsx` passes, with `counts_the_kinds_waiting_items_and_links_to_the_queue`
  (two waiting map items and one vision item: the map page reads "2 waiting for you", linking
  to `/projects/p1/waiting`), `shows_nothing_when_the_kind_has_none`, and
  `no_design_page_offers_approve_for_an_external_proposal`.
- About 45 minutes.

### F-163 · Declined shows where proposals are drawn

- Needs: F-158.
- Touch: `web/src/app/design/use-proposal-approval.ts` (`Declined` status line, no approve
  button), `web/src/app/conversation/decision-proposal-card.tsx` (`declined` line),
  `web/src/app/design/vision-proposal-card.test.tsx`,
  `web/src/app/conversation/decision-proposal-card.test.tsx`,
  `web/src/app/design/contract.yaml`, `web/src/app/conversation/contract.yaml`.
- Done when: `npx vitest run src/app/design/vision-proposal-card.test.tsx
  src/app/conversation/decision-proposal-card.test.tsx` passes with `a_declined_proposal_says_so`
  and `a_declined_decision_says_so` (no Accept or Approve button).
- About 30 minutes.

### F-164 · No longer waiting: answered proposals with their approver

- Needs: F-158 (with `answered`), F-159, F-160.
- Touch: `web/src/app/design/answered-list.tsx` (new: the folded section, drawing
  `waitingQuery`'s `answered` as given; no filter, no ordering of its own),
  `web/src/app/design/waiting-page.tsx` (draws it under the card),
  `web/src/app/design/answered-list.test.tsx` (new), `web/src/app/design/waiting-page.test.tsx`, `web/src/app/design/contract.yaml`,
  `docs/frontend/codebase/README.md` (rows for the file and its test).
- Done when: `npx vitest run src/app/design/answered-list.test.tsx src/app/design/waiting-page.test.tsx`
  passes with:
  - `a_web_accept_reads_approved_by_you`: Accept on the page; the next waiting read moves the
    decision to `answered` with outcome `approved` and `approved_by.agent` `human` (what the
    HTTP accept records); the row reads "Approved by you".
  - `an_mcp_approval_names_its_connection`: the read holds an item approved through MCP
    (`approved_by.agent` `external:g1`, never in `items`); the row reads "Approved through
    <name>".
  - `draws_each_outcome_as_core_gives_it`: one `declined`, one `superseded` decision v1, one
    `outdated`; each line as above, in Core's order.
  - `an_unknown_connection_reads_an_external_agent`.
- About 1 hour.

## Order

F-158, then F-159 and F-163, then F-160, then F-164, then F-161, then F-162. The builder runs them in
one message, one after another. All wait for B-276, B-282 (with `answered`), B-283 (the
decline events) and B-284 (the decline routes).

## Not in this plan

- The Planner's proposals: they stay as cards in its conversation.
- A live count for a folded project without focus: needs a stream across projects, which
  Core does not have.
- Answering from the AYLUL desktop: the web first.
