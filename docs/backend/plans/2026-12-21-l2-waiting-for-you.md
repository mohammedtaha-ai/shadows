# L2 · Everything waiting on the person, in one place: Plan

Status: **proposed**, waiting for Mohammed's approval. When approved, its tasks enter
`docs/backend/stages.md` (B-316 to B-319) and `docs/frontend/stages.md` (F-195 to F-199).

**Decision behind it:** L2 in [the live-run fixes plan](2026-12-21-live-run-fixes.md) §3, decided
by Mohammed on 2026-12-21: "Waiting for you" lists everything that waits on the person, the
Planner's pending cards and decisions included. It also takes what B-312 left (a Planner tool to
withdraw its own card, and F5) and the small web defects the run found.

**Source:** [the Nabd live run findings](../../evidence/2026-12-21-nabd-live-run.md). Each task
cites the findings it answers as `(F18)`.

**Goal:**
- The person finds every card and decision that waits on them on one page, whoever proposed it.
- A Planner can take back a card it no longer stands behind.
- A first map stays approvable when the vision change approved after it touches no goal it serves.
- The designer's screens and conversation read cleanly.

## Global constraints

- Start at `crates/shadows-core/src/app.rs`. Every owner below is named in its table: `Design`
  (`core-design`), `Projects` (`core-projects`), the web's `design/` and `conversation/` folders.
  There is no new service and no second way in. A task that finds no owner stops and reports.
- A new operation is one method on one service, with its line in that service's `contract.yaml`
  in the same commit. HTTP and MCP call the same method.
- The owner spec for "Waiting for you" is
  [`2026-11-28-guided-mcp-tools-design.md`](../specs/2026-11-28-guided-mcp-tools-design.md)
  ("what nobody answered waits"). B-316 and B-318 amend it in place.
- Served type changes regenerate `api/openapi.json` (`UPDATE_OPENAPI=1 cargo test -p shadows
  --test openapi`) and `web/src/api/schema.d.ts` (`npm run gen:api`).
- Rust lines stay within 100 characters (CI's line-length step). Comments say why, never
  history (the architecture ratchet refuses "no longer", "used to" and the like).
- Per-task checks: `cargo test -p <crate>` for each crate touched, and the contract tests
  (`cargo test -p shadows --test contract_tests`, `cargo test -p shadows-core --test contracts`).
  Web tasks run their tests, `npm run typecheck`, `npm run lint` and `npx vitest run
  src/codemap.test.ts src/architecture`. The full gate runs once before the PR.
- Run it before you document it: each behaviour task ends with a live check through
  `shadows serve` and the web, on a project where a Planner has proposed cards.

## Order

B-316 → F-195 (the page) · B-317 (F5) · B-318 → F-195's withdrawn line · B-319 · F-196 to F-199
in any order. B-316 and F-195 are the heart of L2, and the rest do not depend on them.

---

## Backend

### B-316 · `Design::waiting` lists the Planner's cards and decisions (F18, F52)

**Now:** `core-design/src/waiting.rs` keeps only rows with `grant_id` set, so the page said
"Nothing is waiting for you" while the Planner's D1, D2 and B8 waited.

**Change:**
- A row waits on the person when an agent proposed it: `grant_id` (an external agent) **or**
  `thread_id` (a Planner's conversation). That holds for vision, map and roadmap proposals and for
  decisions. A row with neither was made by the person and never waits on them.
- Each `WaitingItem` already carries `thread_id`, `grant_id` and `connection_id`, so the item
  says who proposed it and no new field is needed. If a decision record lacks `thread_id`, the
  task adds it from the row the store already reads, and stops and reports if it is not stored.
- Answered items follow the same rule, so the answered list shows the Planner's approved,
  declined, superseded and outdated cards too.
- The order stays `created_at`, then id, then version. Nothing is grouped in Core: the web
  groups.

**Tests (`core-design`):**
- A Planner's pending vision card, map proposal and proposed decision are listed, each with its
  `thread_id`.
- The person's own proposal (neither id set) is not listed.
- An external agent's proposal is listed as before. The existing waiting tests stay green.

**Docs:**
- `core-design/contract.yaml`: the `waiting` line and its rule.
- The owner spec: "A pending proposal from an external agent or from the Planner shows on…".

### B-317 · A first map stays valid when the approved vision change touches none of its goals (F1, "F5")

**Now:** `store/map_proposal_read.rs` marks a pending *first* map outdated when
`vision_revision` moved at all (`outdated |= v != row.vision_revision || m != 0`). Approving any
vision card after the map was proposed asked the Planner to propose the same map again: one
extra Opus turn in the run.

**Change:** a first map is outdated, like a map change, only when:
- a vision item it serves changed (its `expected_items_json`, which the propose step already
  records for every map);
- or a map was approved since (`m != 0`);
- or the standards moved (unchanged).

A goal added since the proposal is not "outdated". Approval runs the existing completeness
check (`MapProposalShapeRows::approvable_in`, `check`), which refuses with the unserved-goal
finding. That tells the Planner what to add, where "outdated" told it to repeat itself.

**Tests (`core-design`):**
- A pending first map stays approvable after an approved vision change to an item it does not
  serve.
- It reads outdated after a change to an item it serves.
- After a new goal is added, approval is refused with the unserved finding, not as outdated.

**Docs:** the `core-design` contract's map-proposal rule, and the vision-and-map owner spec's
outdated rule (the task finds it through the specs README and amends it in place).

### B-318 · The Planner withdraws its own pending card (B-312 left)

**Why it is still wanted although the person can decline:** in the run the Planner knew first
when a card was wrong (a later card replaced it, or a decision changed it), and the person had
to find and decline it by hand.

**Change:**
- `Design::withdraw_proposal(grant, target)`, where `target` is the existing `DeclineTarget`
  (vision, map, roadmap, or a decision revision). It acts only on a pending row that the caller
  proposed: the row's `thread_id` is the caller thread grant's thread, or its `grant_id` is the
  caller's grant. Any other row is refused `NotFound`, as other foreign rows are.
- The row becomes `Superseded`, or `superseded` for a decision, with a new `withdrawn_at`. This
  is one migration owned by `core-design`: a nullable `withdrawn_at` on the three proposal tables
  and on `design_decisions`.
- The journal event is `…Withdrawn`. The command record and idempotency are the same as decline.
- `AnsweredOutcome::Withdrawn`, read where `withdrawn_at` is set, so the answered list says
  "Withdrawn by the Planner" rather than "Superseded".
- MCP: one tool, `proposal_withdraw { kind, id, version? }`. It is in the Planner's tool list,
  and in an external agent's list for its own proposals. Its description says to use it when a
  later card replaces this one or the card is wrong.
- `core-harness/src/prompt.txt`: one line on when to withdraw.

**Tests:**
- `core-design`: withdrawing one's own pending card makes it answered `Withdrawn`.
- `core-design`: withdrawing another proposer's card is refused, and so is withdrawing a card
  that is no longer pending.
- `core-design`: a replay is answered from the command record.
- `crates/shadows/tests` (MCP): the Planner's `proposal_withdraw` removes the card from
  `waiting`.

**Docs:** the `core-design` and `shadows-mcp` contracts, and the owner spec (the withdraw
sentence beside decline).

### B-319 · Installing the designer leaves the project's `git status` clean (F35)

**Now:** `core-projects/src/agent_setup.rs` writes `.claude/agents/ui-ux.md` into the project.
The file is neither committed nor ignored, so `?? .claude/` shows in every executor's
`git status`.

**Change:**
- Shadows owns that file and rewrites it on upgrade (`EARLIER_AGENTS`), so it is a local file,
  not project content.
- When the project is a git repository, `agent_setup` adds the anchored line
  `/.claude/agents/ui-ux.md` to `.git/info/exclude`, once, the same way `Runs`' `Git::exclude`
  does. `.git/info/exclude` is the repository's own local list, not a project file.
- **Owner check first:** `core-projects` may not depend on `core-runs`. If it cannot reach
  `Git::exclude`, the task writes the one line itself in `agent_setup.rs` and names the shared
  rule in both contracts' `agreements`. If that looks like a second owner of one rule, it stops
  and reports instead.

**Tests (`core-projects`):**
- After install in a git repository, `git status --porcelain` does not list `.claude/`.
- Installing twice adds the line once.

---

## Web

### F-195 · "Waiting for you" shows who proposed each item and links to it (F18, F52)

With B-316, the Planner's items arrive on the page. They use the same Accept, Skip and Decline
routes as before.

- The "From …" line: "From the Planner" (`thread_id` set) links to that conversation at the
  card. An external agent shows its connection name as before.
- The sidebar count needs no change: it reads the same query, and the task confirms this.
- The answered list shows "Withdrawn" (B-318) beside Approved, Declined, Superseded and Outdated.
- The empty text stays "Nothing is waiting for you.", which is now true.

**Tests (`waiting-page.test.tsx`, `answered-list.test.tsx`):**
- A Planner vision card is listed with "From the Planner" and its link.
- Accepting it calls the vision approve route.
- A withdrawn item reads "Withdrawn".

### F-196 · An assistant line is drawn once (F3, F23, F29)

**Seen:** in the Planner's and the designer's conversations, one assistant line showed twice, for
example "T2's executor has already stopped…" ×2 and "Now I'll check whether the backend
defines…" ×2. No cause was found during the run.

**Task:**
- Reproduce first, from the live-run database in the evidence bundle or a fake-acp turn that
  streams a text block, then a tool call, then text again.
- Find whether the copy comes from the stream (a delta and the final block both kept), the
  transcript cache (F-187), or the virtualized list (F-188).
- Fix it at its source. **No de-duplication in the view:** two real equal lines must both stay.

**Test:** a failing test that reproduces the double line, then passes. The task names its cause
in the commit.

### F-197 · Mockup labels say one revision (F26)

**Seen:** the header says "Screen E6 · r2" (the screen's revision) while the button on the v1 tab
says "Approve revision 1" (the mockup's version).

**Change:**
- The button names the mockup version it approves: "Approve mockup v1".
- The header keeps "Screen E6 · r2", with a title saying it is the screen's revision.
- The tab label stays "v1".

**Test:** the mockup pane test asserts both labels.

### F-198 · The mockup preview's state bar never covers the mockup (F25)

**Seen:** at 1440×900 the in-mockup state bar covered the form's submit button.

**Change:** the state bar sits outside the preview frame (above it), not over it. The frame
gets the rest of the height.

**Test:** a layout test at 1440×900 that the submit button's box is not under the bar. A
Playwright check in the browser suite if the unit layer cannot measure it.

### F-199 · The designer has its own model choice (F24)

**Seen:** the designer ran on Opus Medium because it inherited the last model chosen. No picker
was offered for it.

**Change:**
- The design handoff and the designer conversation's composer offer the model and effort
  picker, as an executor's does.
- The default is the designers' configuration (F-172, B-292) when set, otherwise the catalog's
  default.
- **Owner check first:** the task confirms that `design-handoff.tsx` and `composer-bar.tsx`
  read the designers' configuration. If no setting exists for a designer's model, it stops and
  reports: that is a Core field, not a web guess.

**Test:** a designer handoff shows the picker and sends the chosen model.

---

## Not in this plan

- An "Accept all from this conversation" button. In the run the person approved 23 cards in a
  row. Planned with L1 if the page proves slow to work through.
- Waking the Planner on an approval (L1).
- Grouping the waiting page by conversation. F-195 links each item instead; grouping waits
  until a project shows two Planners' cards at once.
