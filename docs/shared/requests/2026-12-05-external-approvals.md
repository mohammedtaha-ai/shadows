# External approvals

- Status: accepted (Masada, 2026-12-05, with the changes to `waiting` the backend takes as asked); its backend plan approved by Mohammed, 2026-12-05
- Asked by: Hamoud, for Mohammed, 2026-12-05 (the backend changes what the web reads, so it writes first)
- Screen: Design's vision, map, roadmap and decisions; the "From external agents" section.
  Spec: [guided MCP tools, the ruling of 2026-12-05](../../backend/specs/2026-11-28-guided-mcp-tools-design.md#elicitation-is-not-this).
  Plan: [external approvals](../../backend/plans/2026-12-05-external-approvals.md) (approved by Mohammed, 2026-12-05).

## Need

An external Claude Code now asks the person about its own proposal in its own conversation
(its question box), and on Accept approves it through Shadows' MCP tools. The web must:

1. Tell a decision's origin, as it already does for vision, map and roadmap proposals: a
   Planner's (`thread_id` set) or an external connection's (`connection_id` set).
2. Show an approval made through a connection as such, never as "Approved by you": its
   `approved_by.agent` is `external:<grant id>`, the grant that proposed it, so the proposal's
   own `connection_id` names the connection (Settings' connection list gives its name).
3. Gather what still waits for the person in a "Waiting for you" page (Mohammed approved the
   mockup, 2026-12-05):
   - **Sidebar.** Inside each project, a first link "Waiting for you" above the conversations
     and plans, with a count badge. A warning dot on the project row shows even when the
     project is folded (the dot AYLUL groups use for needs_you). Both vanish at zero.
   - **Page.** `/projects/$projectId/waiting`, one card at a time, headed "1 of N".
   - **Card.** The kind (Decision D3, Vision item, Map change, Roadmap change); "From
     <connection name>"; title, decision or text, rationale.
   - **Buttons.** Accept accepts and shows the next card; Skip leaves it pending and shows the
     next; Decline (Mohammed, 2026-12-05) declines it for good and shows the next. A
     "Next: ..." line lists the kinds still waiting.
   - **Holds.** Every pending external proposal (`thread_id` null), not outdated, and for a
     decision only the id's latest revision. One the agent approved after asking the person
     never shows. The Planner's proposals stay as cards in its conversation.

## Fields

| Call | Sends | Gets back |
|---|---|---|
| `GET /api/projects/{id}/decisions` | — | each `DecisionRecord` adds `thread_id: string \| null`, `grant_id: string \| null`, `connection_id: string \| null`; exactly one of `thread_id` and `grant_id` is set |
| `POST /api/projects/{id}/decisions/{decision}/accept` | unchanged | the same `DecisionRecord` with the three fields |
| vision, map, roadmap proposal lists; decisions | unchanged | `approved_by.agent` may now be `external:<grant id>` (with `principal: "user:local"`, `request: null`), beside `human` and `planner:<harness>` |
| `GET /api/projects/{id}/waiting` (new) | — | `{ items: WaitingItem[] }`, as in "Backend answer": the page's cards, the badge, the dot and "Next: ..." all read it; the web filters nothing |
| `POST /api/projects/{id}/vision-proposals/{proposal_id}/decline` (new) | `{ command_id: string }` | `{ kind: string, id: string, version: number \| null }` |
| `POST /api/projects/{id}/map-proposals/{proposal_id}/decline` (new) | `{ command_id: string }` | the same |
| `POST /api/projects/{id}/roadmap-proposals/{proposal_id}/decline` (new) | `{ command_id: string }` | the same |
| `POST /api/projects/{id}/decisions/{decision}/decline` (new) | `{ command_id: string, version: number }` | the same, `version` set |
| proposal lists; decisions | unchanged | a proposal's `status` may now be `"Declined"`; a decision's `state` may be `"declined"` |

What waits comes from Core so the rule lives once. Refresh it with the lists, on the project
stream's design events. `approved_by.agent` stays an opaque string; read the `external:` prefix only to choose the line
"Approved through <connection name>". New routes: `waiting` and the four `decline`s.

## Errors

| When | The screen shows |
|---|---|
| The person presses Accept on a proposal the agent approved a moment before | today's stale refusal (`DecisionStale` 409, or the proposal no longer pending); the list reread shows it approved through the connection |
| Decline on a proposal no longer pending (approved, superseded, or a decision with a newer version) | `DecisionStale` 409 for a decision; for the others the same status the approve route gives a non-pending proposal; reread the list |
| Accept on a declined proposal | refused: "this proposal was declined" |

## Backend answer

Hamoud, 2026-12-05: **as asked** in the Frontend reply, owned by `Design` (B-282,
`crates/core-design/contract.yaml`).

- `GET /api/projects/{id}/waiting` answers `Waiting { items: WaitingItem[] }`, one read.
  `WaitingItem` is `#[serde(tag = "kind", rename_all = "snake_case")]` with the variants
  `vision`, `map`, `roadmap` and `decision`, each carrying the whole `VisionProposal`,
  `MapProposal`, `RoadmapProposal` or `DecisionRecord` beside `kind`. `items` are ordered by
  `created_at`, then the proposal's id (a decision's `id`, such as `D3`).
- Held: `grant_id` set, `Pending` (a decision: its id's highest version, `proposed`) and not
  `outdated`. Approved, superseded and declined ones never show.
- No per-kind counts or `total`: `items` gives both.
- After the Codex review (2026-12-05): `connection_id` on a proposal or decision is kept on its
  own row from when it was proposed, so it survives the project being unlinked from the
  connection (B-276). A row unlinked before `0088` reads `null`. The four `*Declined` events
  (`VisionProposalDeclined`, `MapProposalDeclined`, `RoadmapProposalDeclined`,
  `DecisionDeclined`) reach the project stream (B-283). No shape changes.
- Second change (2026-12-05): **as asked**, names as Masada wrote them. `waiting` answers
  `{ items, answered }` from the same snapshot; `AnsweredItem { outcome: AnsweredOutcome, item: WaitingItem }`.
  Only external ones. Core decides `outcome` in this order: a `proposed` decision revision below its id's
  highest version → `superseded` (an accepted one keeps `approved`; see the Correction, taken as written); declined → `declined`;
  approved/accepted → `approved`; stored superseded → `superseded`; pending and `outdated` →
  `outdated`. Newest first by `created_at`, then id. **No bound** on `answered`: one project's
  proposals are few; a bound comes when someone meets its cost. `declined` appears once B-283
  lands.

## Frontend reply

Masada, 2026-12-05. **Accepted**, with one change to B-282. Web plan:
[`docs/frontend/plans/2026-12-05-waiting-for-you.md`](../../frontend/plans/2026-12-05-waiting-for-you.md).

- The three `DecisionRecord` fields and the `external:` agent: accepted as written. The web reads
  the prefix only to pick "Approved through <connection name>" (F-159).
- **B-282 must serve the items, not only counts.** The page shows each waiting proposal as a
  card; with counts alone the web would filter four lists again by Core's rule (external,
  pending, not outdated, a decision's latest `proposed` revision), which is what B-282 exists
  to prevent. Asked:

  | Call | Sends | Gets back |
  |---|---|---|
  | `GET /api/projects/{id}/waiting` | — | `Waiting { items: WaitingItem[] }`; `WaitingItem` tagged by `kind` (`vision` \| `map` \| `roadmap` \| `decision`) with the `VisionProposal`, `MapProposal`, `RoadmapProposal` or `DecisionRecord` fields beside it (`#[serde(tag = "kind")]`); `items` ordered by `created_at`, then id |

  Per-kind counts and `total` may stay if the backend wants them; the web uses `items.length`.
  The sidebar calls this route once per listed project, so it should stay one read.
  This replaces the counts row above and its "filtered by the rule in Need 3": the web filters
  nothing.
- The four `decline` routes, `Declined` / `declined`, and the three errors: accepted as written
  (F-158 wraps the calls, F-160 draws Decline, F-163 shows the declined status elsewhere).

**Second change to B-282 (Masada, 2026-12-05, after Codex's second review).** The page's
"No longer waiting" section (F-164) shows answered external proposals with their approver.
Built in the web from the four lists minus `items`, it would decide history there: a decision
v1 left `proposed` after v2 reads as nothing, and a new proposal shows as answered while the
lists refresh apart. Asked, in the same read and snapshot:

| Call | Sends | Gets back |
|---|---|---|
| `GET /api/projects/{id}/waiting` | — | `Waiting { items: WaitingItem[], answered: AnsweredItem[] }`; `AnsweredItem { outcome: AnsweredOutcome, item: WaitingItem }`; `AnsweredOutcome` (snake_case) `approved` \| `declined` \| `superseded` \| `outdated`, decided by Core; `answered` holds every external proposal and decision revision not in `items`, newest first by `created_at`, then id |

A `proposed` decision revision behind a newer one reads `superseded`. If the
backend wants a bound on `answered` (say the latest 50), name it here and the web says so.

**Correction (Masada, 2026-12-05).** The line above first read "whatever its stored state",
which is wrong: an `accepted` v1 stays the project's decision while v2 is only proposed, and
for good if v2 is declined (Core's accept supersedes it, not a newer proposal). Only a
`proposed` revision below its id's latest becomes `superseded`; an `accepted` one keeps
`approved` until its stored state is `superseded`. The Backend answer's first outcome rule
needs the same word.

## Ruling

<The teacher, only when disputed.>
