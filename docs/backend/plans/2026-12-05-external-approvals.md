# External approvals Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

Status: **approved** by Mohammed on 2026-12-05. Its tasks B-276 to B-284 are in
`docs/backend/stages.md`. Branch: `feature/external-approvals-queue` (from `ec50f66f`).

**Goal:** An external Claude Code asks the person about its own proposal with its question
tool, and on the person's Accept approves it through Shadows, recorded as approved through
that connection; a decision tells where it came from; Core lists what still waits for the
person, who may decline what they do not want; the HTTP route table splits by domain.

**Architecture:** `core-grants` gains a third approver, `External`, beside `Person` and
`Planner`. `Design` (vision, map, decisions) and `Plans` (roadmap) take it through one method
that builds the approver and its command for any agent grant. The existing `vision_approve`,
`map_approve` and `roadmap_approve` MCP tools serve both agents; a new `decision_accept` serves
external grants only. The tool descriptions an external connection sees, and its `initialize`
instructions, carry the rule "ask the person first". `design_decisions` gains the provenance
columns the three proposal tables already have.

**Tech Stack:** Rust 1.94, SQLx 0.9 (SQLite), axum 0.8, utoipa-axum, rmcp 3.4.1.

**Spec:** [guided MCP tools, "Elicitation is not this"](../specs/2026-11-28-guided-mcp-tools-design.md#elicitation-is-not-this)
(the ruling of 2026-12-05, which amends the one of 2026-11-28);
[§24.1, §24.2 approval authority](../../core/specs/2026-10-08-approval-authority-design.md);
[external connections](../specs/2026-11-18-external-agent-connections-design.md#an-external-agent-works-like-the-planner-mohammed-2026-11-28).
Evidence for dropping elicitation: the desktop app's Claude Code 2.1.335 answered
`{"action":"decline"}` 67 ms after `elicitation/create`, with no person asked (probe, 2026-12-04).

## Global Constraints

- Start at `crates/shadows-core/src/app.rs`: `Design` owns vision, map and decisions,
  `Plans` owns roadmap approval, `Grants` owns approvers. No new service, no second way in.
- An approval's agent is `external:<grant id>` and its principal `user:local` (§24.1); its
  `request` is `null`. Never `human`: only the web client's button records `human`.
- An external agent approves only a proposal its own grant made. It never approves a
  Planner's proposal, and the Planner never approves an external one (unchanged).
- Still the person's button only: create structure, a first map carrying a waiver, and
  `plan_approve` (not in the ruling).
- An external approval takes the caller's `command_id`, like an external proposal; another
  fingerprint is `CommandConflict`. A replay answers as the person's path answers today: a
  vision, map or roadmap approval its recorded `DesignChange`; a decision the revision as it is
  now (so a replayed v1 accept after v2 was accepted reads `superseded`). No new stored outcome.
- Every external approval rechecks its grant inside the write, before the replay check
  (`Grants::check_writer`, as a proposal does): a connection revoked or unlinked from the
  project after its grant was loaded writes nothing.
- An external proposal or decision keeps its `connection_id` on its own row, written when it
  is proposed: unlinking a project deletes `external_connection_project`, through which the
  id is read today, and an old approval would lose its connection.
- No hook or other check that the person answered: Shadows trusts the agent's word, and the
  distinct record is the safeguard (Mohammed, 2026-12-05).
- A change to a served type or route waits for `docs/shared/requests/2026-12-05-external-approvals.md`
  to be `accepted`, then regenerates `api/openapi.json` (`UPDATE_OPENAPI=1 cargo test -p shadows --test openapi`).
- Each task updates the contracts of the crates it touches and `docs/codebase/README.md` rows
  for files it adds or moves, in its own commit.

## Review Focus

1. **A connection revoked mid-call.** The grant is loaded, then the connection is revoked or
   the project unlinked, then the approval runs: refused with `GrantInvalid` (the grant is revoked), nothing written.
   Pinned in B-277 and B-278.
2. **Another connection's proposal.** Connection B calling `decision_accept` or `vision_approve`
   on connection A's proposal in the same project is refused with `GrantScope` and writes nothing.
   Pinned in B-277 and B-278.
3. **A stale decision.** `decision_accept` on a version that is no longer the id's latest is
   `DecisionStale`, as for the person. Pinned in B-278.
4. **Old rows.** A decision written before migration `0088` reads back with its thread or grant
   filled from `proposed_by`. Pinned in B-276.
5. **The Planner sees no external copy.** A Planner's `tools/list` and `initialize` carry none
   of the external text, and its `project_state.next` still sends proposals to the person's
   page. Pinned in B-279.
6. **An unlinked project.** A proposal approved through a connection whose project was later
   unlinked still names that connection. Pinned in B-276.

---

## B-276 · A decision says who proposed it; every proposal keeps its connection

**Files:**
- Create: `crates/core-db/migrations/0088_decision_provenance.sql`
- Modify: `crates/core-design/src/model.rs` (`DecisionRecord`)
- Modify: `crates/core-design/src/store/decisions.rs`
- Modify: `crates/core-design/src/store/proposals.rs`, `store/map_proposals.rs`,
  `store/roadmap_proposals.rs` (stamp `connection_id`), `store/proposal_read.rs`,
  `store/map_proposal_read.rs`, `store/roadmap_proposal_read.rs` (read it from the row)
- Modify: `crates/core-design/contract.yaml` (`decisions` and proposal sections)
- Modify: `api/openapi.json` (regenerated)
- Test: `crates/shadows-core/tests/design_decisions.rs`, `crates/shadows/tests/design_routes.rs`

**Interfaces:**
- Produces: `DecisionRecord { …, thread_id: Option<ThreadId>, grant_id: Option<GrantId>, connection_id: Option<String> }`,
  the same three fields and serde shape as `VisionProposal`. `grant_id` is crate-visible to B-278.
- Migration: rebuild `design_decisions` as `0084` rebuilt the proposal tables: add
  `thread_id TEXT NULL REFERENCES planning_thread(id) ON DELETE RESTRICT` and
  `grant_id TEXT NULL REFERENCES mcp_grant(id)`, with `CHECK ((thread_id IS NULL) <> (grant_id IS NULL))`;
  keep `proposed_by`. Backfill: `thread_id = proposed_by` where a `planning_thread` has that id,
  else `grant_id = proposed_by` where an `mcp_grant` has it.
- Migration, same file: `connection_id TEXT NULL` on `design_decisions` and (`ALTER TABLE …
  ADD COLUMN`) on `design_vision_proposal`, `design_map_proposal`, `design_roadmap_proposal`;
  backfilled from `external_connection_project` by `grant_id` where the row still exists (a
  row already unlinked stays `NULL`; the web shows "an external agent").
- `connection_id` is written by each propose from `ProposalOrigin::connection_id(conn)` and
  read from the row; `Grants::connections_of_in` is no longer called by these reads.

- [ ] **Step 1: Write the failing tests**
  - `a_planners_decision_names_its_thread`: Planner proposes; the record and `decisions()` have
    `thread_id == Some(thread)`, `grant_id == None`, `connection_id == None`.
  - `an_external_decision_names_its_connection`: external grant proposes; `thread_id == None`,
    `grant_id == Some(grant.id)`, `connection_id == Some(issued.connection.id)` in the answer
    and in `decisions()`.
  - `a_decision_from_before_0088_reads_its_author`: a store at migration `0087` with one row per
    author kind, migrated; `decisions()` gives each its thread or grant.
  - In `decisions_are_listed_and_accepted_over_http`: the JSON row has keys `thread_id`,
    `grant_id` and `connection_id`.
  - `an_unlinked_project_keeps_its_connection_name`: an external vision proposal and decision;
    the connection's project list drops the project (`update_grant_projects`); both still read
    `connection_id == Some(issued.connection.id)`.
- [ ] **Step 2:** `cargo test -p shadows-core --test design_decisions` fails on the missing fields.
- [ ] **Step 3:** Write the migration; write `thread_id`, `grant_id` and `connection_id` in
  `propose_decision_in`, and `connection_id` in the three proposal writes, from
  `ProposalOrigin`; read all from the rows.
- [ ] **Step 4:** The two test commands pass, with `cargo test -p shadows-core --test design_vision --test design_parts`;
  regenerate `api/openapi.json` (no change expected beyond `DecisionRecord`).
- [ ] **Step 5:** Commit.

## B-277 · An external agent approves its own vision, map and roadmap proposals

**Files:**
- Modify: `crates/core-grants/src/approver.rs`, `crates/core-grants/src/approval.rs`, `crates/core-grants/contract.yaml`
- Modify: `crates/core-design/src/proposal_context.rs`, `proposals.rs`, `map_proposals.rs`,
  `store/proposal_origin.rs`, `store/proposal_approval.rs`, `store/map_approval.rs`,
  `store/roadmap_approval.rs`, `crates/core-design/contract.yaml`
- Modify: `crates/core-plans/src/roadmap_approval.rs`, `crates/core-plans/contract.yaml`
- Modify: `crates/shadows-mcp/src/workspace_tools.rs` (callers of the renamed methods only)
- Modify: `crates/core-grants/src/lib.rs` (re-export `ExternalApprover`)
- Modify: `crates/shadows-core/tests/design_parts/roadmap.rs`, `crates/shadows/tests/workspace_mcp.rs`
  (one call each, renamed to `*_as_agent` with `None`)
- Modify: `docs/core/specs/2026-10-08-approval-authority-design.md` (§24.2)
- Create: `crates/shadows-core/tests/external_approvals.rs`

**Interfaces:**
- Produces in `core-grants`:
  - `Approver::External(ExternalApprover)`; `pub struct ExternalApprover { pub writer: Writer }`
    (`Writer::External { grant }`).
  - `ExternalApprover::command(&self, kind: &str, params: serde_json::Value, command_id: String) -> CommandContext`:
    `agent: Some("external:<grant>")`, principal from `writer.principal()`.
  - `Approver::agent()` → `"external:<grant>"`; `Approver::actor()` → `writer.actor()`.
  - `Grants::authorise_in` for `External`: `Self::check_writer(conn, writer, project)` first
    (a revoked or unlinked connection is `GrantInvalid`, since unlinking revokes its grant; a grant of another project is `GrantScope`), then `Ok(None)` (no request entry).
    Every approval write already calls `authorise_in` before its replay check; B-278 adds the
    call to the decision's.
- Produces in `core-design`:
  - `pub async fn agent_approval(&self, grant: &Grant, command_id: Option<String>, kind: &str, params: serde_json::Value) -> Result<(Approver, CommandContext), DesignError>`
    in `proposal_context.rs`: a thread grant gives today's Planner approver and derived command
    (its `command_id` ignored); a project grant gives `External` with `external_command_id(command_id)?`;
    an executor grant is `GrantScope`.
  - Renamed, with `command_id` added: `approve_vision_proposal_as_agent(&self, grant: &Grant, command_id: Option<String>, proposal: &str)`,
    `approve_map_proposal_as_agent(…)` (same shape); both `-> Result<DesignChange, DesignError>`.
  - `ProposalOrigin::check_approver(grant: Option<&GrantId>, approver: &Approver)`: also refuses
    an `External` approver unless `grant == Some(its writer's grant)`; message
    "an external agent approves only its own proposals".
  - `store/map_approval.rs`: a first map with a waiver refuses `External` as it refuses `Planner`.
- Produces in `core-plans`: `approve_roadmap_proposal_as_agent(&self, grant: &Grant, command_id: Option<String>, proposal: &str) -> Result<DesignChange, PlansError>`.
- §24.2: add the row "The person answers an external agent's question, and it approves with a
  tool | principal = person, agent = `external:<grant>`, no linked message | 'Approved through
  <connection name>'", and replace the "never approves" paragraph with a link to the ruling.

- [ ] **Step 1: Write the failing tests** in `external_approvals.rs`:
  - `an_external_agent_approves_its_own_vision_proposal`: approved; `approved_by` is
    `{principal: "user:local", agent: "external:<grant>", request: null}`.
  - `an_external_agent_approves_its_own_map_and_roadmap`: a first map without waivers, then the
    first roadmap; both `Approved` with the same `approved_by` shape.
  - `an_external_first_map_with_a_waiver_needs_the_button`: refused; still `Pending`.
  - `another_connection_cannot_approve_it`: connection B on A's vision proposal is `GrantScope`;
    still `Pending`.
  - `an_external_agent_cannot_approve_a_planners_proposal`: refused; still `Pending`.
  - `an_external_approval_needs_a_command_id_and_replays`: `None` is `InvalidCommand`; the same
    id twice answers the recorded `DesignChange`, as the person's replay does.
  - `a_revoked_connection_cannot_approve`: the grant is loaded, the connection revoked
    (`revoke_grant`), then `approve_vision_proposal_as_agent` with it is `GrantInvalid`; the
    proposal is still `Pending` and no `design_command_result` row was written.
- [ ] **Step 2:** `cargo test -p shadows-core --test external_approvals` fails to compile.
- [ ] **Step 3:** Implement the interfaces above.
- [ ] **Step 4:** Passes, with `cargo test -p shadows-core --test design_vision --test design_parts`
  and `cargo test -p shadows --test workspace_mcp` (the Planner's path unchanged).
- [ ] **Step 5:** Commit.

## B-278 · An external agent accepts its own decision

**Files:**
- Modify: `crates/core-design/src/decisions.rs`, `crates/core-design/src/store/decisions.rs`, `crates/core-design/contract.yaml`
- Test: `crates/shadows-core/tests/design_decisions.rs`

**Interfaces:**
- Consumes: `Design::agent_approval` (B-277), `DecisionRecord.grant_id` (B-276).
- Produces: `pub async fn accept_decision_as_external(&self, grant: &Grant, command_id: Option<String>, id: &str, version: i64) -> Result<DecisionRecord, DesignError>`;
  a thread grant is `GrantScope` ("the person accepts a Planner's decision on its card").
  `accept_decision_in(&self, ctx, project, id, version, approver: &Approver)`: calls
  `Grants::authorise_in(conn, approver, project)` before `CommandContext::classify`; records
  `approver.agent()` and `approver.actor()`; an `External` approver whose grant is not the
  revision's `grant_id` is `GrantScope`. `accept_decision` passes `Approver::Person`. A replay
  answers `recorded()` as today: the revision as it is now.

- [ ] **Step 1: Write the failing tests**
  - `an_external_agent_accepts_its_own_decision`: accepted; `approved_by.agent == "external:<grant>"`;
    the earlier accepted revision of the id is `Superseded`; one `DecisionAccepted` event.
  - `another_connection_cannot_accept_it`: `GrantScope`; still `Proposed`.
  - `an_external_accept_of_an_old_version_is_stale`: v1 after v2 was proposed is `DecisionStale`.
  - `a_planner_grant_cannot_accept_through_the_external_path`: `GrantScope`.
  - `a_revoked_connection_cannot_accept`: grant loaded, project unlinked from the connection,
    then accept is `GrantInvalid`; still `Proposed`.
  - `an_external_accept_replays_as_it_is_now`: accept v1 with `c1`; propose and accept v2 (the
    person); replay `c1` answers v1 with `state: superseded`.
- [ ] **Step 2:** `cargo test -p shadows-core --test design_decisions` fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Passes.
- [ ] **Step 5:** Commit.

## B-279 · The external tools: ask the person, then approve

**Files:**
- Modify: `crates/core-grants/src/tools.rs` (`PROJECT_TOOLS` 43 → 47 and its doc comment), `crates/core-grants/contract.yaml`
- Modify: `crates/shadows-mcp/src/decision_tools.rs` (`decision_accept`), `workspace_tools.rs`
  (`ProposalApproveArgs.command_id`), `external_tools.rs` (external descriptions), `server.rs`
  (`initialize` instructions), `crates/shadows-mcp/src/contract.yaml`
- Modify: `crates/project-state/src/next.rs` (`proposal_steps`), `crates/project-state/contract.yaml`
- Modify: `docs/backend/specs/2026-11-18-external-agent-connections-design.md` (the "Approve" row links the ruling)
- Test: `crates/shadows/tests/mcp_tools.rs`, `crates/shadows/tests/mcp_server.rs`, `crates/shadows-core/tests/project_state_next.rs`

**Interfaces:**
- Consumes: B-277's `*_as_agent` methods, B-278's `accept_decision_as_external`.
- `PROJECT_TOOLS` adds `vision_approve`, `map_approve`, `roadmap_approve`, `decision_accept`.
  `THREAD_TOOLS` unchanged (no `decision_accept`).
- `ProposalApproveArgs { proposal_id: String, command_id: Option<String> }` (the Planner sends
  none); `external_schema` adds `command_id` to `required` for `vision_approve`, `map_approve`
  and `roadmap_approve`. `DecisionAcceptArgs { decision_id: String, version: i64, command_id: String }`.
- `external_schema` gives an external connection its own descriptions (exact copy). `ASK` is
  this paragraph, with `<tool>` = `vision_approve`, `map_approve`, `roadmap_approve`,
  `decision_accept`: "After proposing, ask the person with your question tool
  (AskUserQuestion): show the proposal's content and offer Accept and Decline. Approve only
  when the person chose Accept, with `<tool>`. On Decline, ask what to change and propose a
  replacement; if they want none, tell them they can decline it on Shadows' Waiting page. If
  no person can answer (a headless or scheduled run), do not approve: the proposal waits for
  the person in Shadows."
  - `vision_propose`: "Propose one change to the vision: add an item to a field (give field and
    text), or edit or remove an item by its id (give item_id, and text for an edit; never
    field). One call is one proposal. Nothing changes until it is approved. " + `ASK` +
    " Then read `project_state`: its `next` says the step after this one."
  - `map_propose`, `roadmap_propose`: the Planner's text (it says nothing of who approves),
    with `ASK` before its last sentence. `map_propose` adds, after `ASK`: "A first map that
    carries a waiver is approved only by the person's button in Shadows: do not call
    `map_approve` for it; tell the person it waits on Shadows' Waiting page."
  - `decision_propose`: "Propose a project decision (a library, a data shape, a layout rule) or
    a new revision of one. " + `ASK` + " Pin accepted revisions in a task contract's
    `decisions`." (The Planner's "you never accept it" stays in the Planner's text only.)
  - the three approve tools and `decision_accept`: "Approve your own proposal after the person
    chose Accept in your question to them in this conversation. Recorded as the person's
    approval through this connection. A first map with a waiver needs the person's button in
    Shadows." (`decision_accept` drops the last sentence.)
- `server.rs`: implement `ServerHandler::initialize` so an external connection's answer carries
  `instructions`: "Shadows records the person's approvals. When you propose a vision, map,
  roadmap or decision, ask the person with your question tool before approving it, and approve
  only on their Accept. Never approve without asking." A thread or executor grant gets none.
- `project-state/src/next.rs`: `proposal_steps(&self, grant: &Grant, project: &ProjectId)`.
  For a project grant and a pending, not outdated proposal whose `grant_id` is that grant:
  `NextStep::tool("<kind>_approve", "ask the person, then approve on their Accept", {"proposal_id": id})`,
  and for its own pending decision (the id's latest `proposed` revision)
  `NextStep::tool("decision_accept", same what, {"decision_id": id, "version": v})`.
  A first map carrying a waiver (`action == First` and `waivers` not empty) is excluded from
  the agent step: it keeps the person step, whose `what` reads "approve the first map with its
  waivers (the person's button, on the Waiting page)". Every other proposal, and every
  proposal for a thread grant, keeps today's person step.

- [ ] **Step 1: Write the failing tests**
  - `mcp_tools.rs` `an_external_connection_lists_the_approve_tools`: its `tools/list` holds the
    four names; `decision_propose`'s description contains "AskUserQuestion"; a Planner grant's
    list has no `decision_accept` and its `vision_propose` description has no "AskUserQuestion".
  - `mcp_tools.rs` `an_external_decision_accept_over_mcp`: propose then `decision_accept` with a
    `command_id`; answer has `state: "accepted"` and `approved_by.agent` starting `external:`.
  - `mcp_tools.rs` `an_external_approve_needs_a_command_id`: the external `vision_approve`
    schema lists `command_id` in `required`; `decision_propose`'s external description does not
    contain "you never accept it".
  - `mcp_server.rs` `only_an_external_connection_is_told_to_ask`: `initialize` with an external
    token has `instructions` containing "ask the person"; with a thread grant, none.
  - `project_state_next.rs` `an_external_agent_is_told_to_ask_then_approve_its_own_proposal`:
    its own pending vision proposal gives `tool: "vision_approve"`, `by: agent`; another
    connection's gives the person step; a Planner grant gets the person step for both.
  - `project_state_next.rs` `a_first_map_with_a_waiver_is_left_to_the_person`: the external
    grant's own first map with one waiver gives the person step, never `tool: "map_approve"`;
    `map_propose`'s external description contains "do not call `map_approve`".
- [ ] **Step 2:** `cargo test -p shadows --test mcp_tools --test mcp_server` and
  `cargo test -p shadows-core --test project_state_next` fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Passes, with `cargo test -p shadows-core --test person_questions` (project
  grants still have no `person_ask`).
- [ ] **Step 5:** Commit.

## B-280 · Route registration split by domain

**Files:**
- Create: `crates/shadows-http/src/routes/mod.rs`, `routes/core.rs`, `routes/aylul.rs`
- Modify: `crates/shadows-http/src/lib.rs` (`routes()` and its nine group builders leave;
  `router` and `route_table_stack` call `routes::build()`; the module doc names `routes/`)
- Modify: `crates/shadows-http/src/contract.yaml`, `docs/codebase/README.md` (three rows)
- Test: `route_table_stack` in `lib.rs`; `crates/shadows/tests/openapi.rs`

**Interfaces:**
- `routes/mod.rs`: `pub(super) fn build() -> OpenApiRouter<AppState>`, the one ordered list of
  groups, **in today's order**: attachments first, because its `DefaultBodyLimit` layer covers
  only the routes added before it.
- `routes/aylul.rs`: `pub(super)` `#[inline(never)]` `configuration(table)` (today's
  `aylul_routes`) and `agents(table)` (today's `aylul_agent_routes`).
- `routes/core.rs`: `pub(super)` `#[inline(never)]` `attachments`, `design`, `workspace`,
  `conversation`, `session`, `plans`, `runs`, `code`, each with today's routes unchanged.
- Code-map rows: `routes/mod.rs` "the order route groups mount in"; `routes/core.rs` "Core's
  route groups"; `routes/aylul.rs` "AYLUL's route groups".

- [ ] **Step 1:** `cargo test -p shadows-http route_table_stack` passes before the move.
- [ ] **Step 2:** Move the groups; no route, handler or layer changes.
- [ ] **Step 3:** `cargo test -p shadows-http route_table_stack`,
  `cargo test -p shadows --test openapi --test codemap --test architecture` pass, and
  `git diff --exit-code api/` prints nothing.
- [ ] **Step 4:** Commit.

## B-282 · What waits for the person, listed by Core

The web's "Waiting for you" page and its sidebar badge (Mohammed, 2026-12-05) read the same
items per project. Core lists them, so "pending, external, not outdated, the decision's latest
revision" is one rule and the web filters nothing (shared request, Frontend reply and Backend
answer, 2026-12-05).

**Files:**
- Create: `crates/core-design/src/waiting.rs`
- Modify: `crates/core-design/src/lib.rs` (module), `crates/core-design/src/model.rs` (`Waiting`, `WaitingItem`, `AnsweredItem`, `AnsweredOutcome`), `crates/core-design/contract.yaml`
- Modify: `crates/core-design/src/store/mod.rs` (`DesignStore::waiting`), `store/proposal_read.rs`,
  `store/map_proposal_read.rs`, `store/roadmap_proposal_read.rs`, `store/decisions.rs` (`_in` list forms)
- Modify: `crates/shadows-http/src/design.rs` (handler), `crates/shadows-http/src/routes/core.rs` (`design` group), `crates/shadows-http/src/contract.yaml`
- Modify: `docs/codebase/README.md` (row for `waiting.rs`: "what waits for the person's answer"), `api/openapi.json` (regenerated)
- Test: `crates/shadows-core/tests/waiting.rs`, `crates/shadows/tests/design_routes.rs`

**Interfaces:**
- Consumes: B-276's `DecisionRecord.grant_id`; B-280's `routes/core.rs`.
- Produces: `pub async fn waiting(&self, project: &ProjectId) -> Result<Waiting, DesignError>`
  on `Design`, through `DesignStore::waiting`, which opens **one** reader transaction and runs
  the four list reads in it, so they see one snapshot and `outdated` stays their rule. Each
  list read gets an `_in(conn: &mut SqliteConnection, project)` form that its public read also
  calls (`store/proposal_read.rs`, `map_proposal_read.rs`, `roadmap_proposal_read.rs`,
  `decisions.rs`).
  `#[derive(Serialize, ToSchema)] pub struct Waiting { pub items: Vec<WaitingItem>, pub answered: Vec<AnsweredItem> }`;
  `#[derive(Serialize, ToSchema)] #[serde(tag = "kind", rename_all = "snake_case")] pub enum WaitingItem { Vision(VisionProposal), Map(MapProposal), Roadmap(RoadmapProposal), Decision(DecisionRecord) }`,
  so each item is the whole record with `kind` beside its fields;
  `#[derive(Serialize, ToSchema)] pub struct AnsweredItem { pub outcome: AnsweredOutcome, pub item: WaitingItem }`;
  `#[derive(Serialize, ToSchema)] #[serde(rename_all = "snake_case")] pub enum AnsweredOutcome { Approved, Declined, Superseded, Outdated }`.
  Only external ones (`grant_id` set); the Planner's stay in its conversation.
  `items`: `Pending` and not `outdated`; a decision when it is the id's highest version and
  `Proposed`. Ordered by `created_at`, then the proposal's id.
  `answered`: every other external proposal and decision revision, its `outcome` decided in
  this order: a `proposed` decision revision below its id's highest version → `superseded` (an
  accepted v1 stays the decision while v2 is only proposed or declined); `Declined`/`declined` → `declined`; `Approved`/`accepted` → `approved`;
  `Superseded`/`superseded` → `superseded`; `Pending` and `outdated` → `outdated`. Newest
  first by `created_at`, then id. No bound: one project's proposals are few, and a bound is
  added when a person meets its cost (Codex accepts deferring it).
- Route: `GET /api/projects/{id}/waiting` → `Waiting`; `operationId` `waiting`, tag `design`.
  If utoipa cannot describe the internally tagged enum, stop and report: the shape is agreed.

- [ ] **Step 1: Write the failing tests**
  - `waiting_holds_only_unanswered_external_proposals`: one external vision proposal pending,
    one external decision v1 then v2 proposed, one Planner vision proposal pending, one external
    map proposal approved through B-277 → two items: the vision proposal, then decision v2
    (`created_at` order), with `kind` `vision` and `decision`.
  - `an_outdated_proposal_does_not_wait`: an external edit proposal whose item changed since
    → no item; it is in `answered` with `outcome: outdated`.
  - `answered_holds_what_no_longer_waits`: in the first test's project, `answered` holds the
    approved map (`approved`) and decision v1 (`superseded`, though its stored state is
    `proposed`), newest first; the Planner's proposal is in neither list.
  - `a_declined_one_reads_declined`: after B-283's decline, the item moves to `answered` with
    `outcome: declined` (this test lands with B-283).
  - `design_routes.rs` `waiting_is_served_per_project`: the JSON is `{"items":[…],"answered":[…]}`;
    the first item has `"kind":"vision"` beside the proposal's `id`, `connection_id` and
    `status`; an answered one is `{"outcome":"approved","item":{"kind":"map",…}}`.
- [ ] **Step 2:** `cargo test -p shadows-core --test waiting` fails.
- [ ] **Step 3:** Implement; regenerate `api/openapi.json`.
- [ ] **Step 4:** Passes, with `cargo test -p shadows --test design_routes --test codemap`.
- [ ] **Step 5:** Commit.

## B-283 · The person declines a pending proposal

Mohammed, 2026-12-05: the waiting page has Decline beside Skip. Decline is the person's only
(no MCP tool): an agent whose proposal the person declined in its question proposes a
replacement instead, which supersedes it as today.

**Files:**
- Create: `crates/core-db/migrations/0089_declined_proposals.sql`
- Create: `crates/core-design/src/decline.rs`, `crates/core-design/src/store/proposal_decline.rs`
- Modify: `crates/core-design/src/lib.rs`, `crates/core-design/src/store/mod.rs` (modules),
  `crates/core-design/src/proposals.rs` (`ProposalStatus`), `crates/core-design/src/model.rs` (`DecisionState`),
  `store/proposal_approval.rs`, `store/map_approval.rs`, `store/roadmap_approval.rs`, `store/decisions.rs`
  (a declined one refuses approval), `crates/core-design/contract.yaml`
- Modify: `crates/core-design/src/waiting.rs` (the `declined` outcome), `crates/shadows-core/tests/waiting.rs`
- Modify: `crates/core-events/src/store.rs` (`read_project_events_after`: the four `*Declined`
  kinds join the project stream's list), `crates/core-events/contract.yaml`
- Modify: `docs/codebase/README.md` (rows for the two new files)
- Test: `crates/shadows-core/tests/declined_proposals.rs`

**Interfaces:**
- Migration: rebuild `design_vision_proposal`, `design_map_proposal` and
  `design_roadmap_proposal` (as `0084` did) with `status IN ('Pending','Approved','Superseded','Declined')`
  and `declined_at TEXT NULL`; rebuild `design_decisions` with
  `state IN ('proposed','accepted','superseded','declined')` and `declined_at TEXT NULL`.
  Every row and index carries over unchanged.
- `ProposalStatus::Declined`, `DecisionState::Declined` (serde `"Declined"`, `"declined"`).
- `pub enum DeclineTarget { Vision(String), Map(String), Roadmap(String), Decision { id: String, version: i64 } }`
  (`Deserialize`, not served).
- `pub async fn decline_proposal(&self, command_id: String, project: &ProjectId, target: DeclineTarget) -> Result<DeclineOutcome, DesignError>`
  on `Design`, with `CommandContext::user` (agent `human`); kinds `VisionProposalDecline`,
  `MapProposalDecline`, `RoadmapProposalDecline`, `DecisionDecline`.
  `#[derive(Serialize, ToSchema)] pub struct DeclineOutcome { pub kind: String, pub id: String, pub version: Option<i64> }`.
- Rules: only a `Pending` proposal, or a decision's latest `proposed` revision, is declined;
  else `DecisionStale` for a decision and `InvalidCommand` ("this proposal is no longer
  pending") for the others. One write: the status, `declined_at`, one journal event
  (`VisionProposalDeclined`, `MapProposalDeclined`, `RoadmapProposalDeclined`,
  `DecisionDeclined`) with actor `user:local`, and the command record. Any origin (Planner or
  external) may be declined. An approval of a declined proposal is refused with
  "this proposal was declined".

- [ ] **Step 1: Write the failing tests**
  - `the_person_declines_each_kind`: one pending external proposal of each kind declined; each
    reads `Declined` (`declined` for the decision); four events; `waiting` (B-282) has no items.
  - `a_declined_proposal_cannot_be_approved`: the person's approve and an external
    `vision_approve` (B-277) both refuse; still `Declined`.
  - `only_a_pending_one_is_declined`: an approved vision proposal and a decision's v1 after v2
    both refuse; nothing written.
  - `a_decline_replays`: the same `command_id` twice answers the same outcome with one event.
  - B-282's `a_declined_one_reads_declined` (B-283 maps `Declined`/`declined` to
    `AnsweredOutcome::Declined` in `waiting.rs`).
  - `an_accepted_decision_stays_approved_when_its_next_version_is_declined`: external v1
    accepted, v2 proposed then declined → `answered` holds v1 `approved` and v2 `declined`;
    `items` is empty.
  - `a_decline_reaches_the_project_stream`: after each decline, `read_project_events_after`
    from the cursor before it returns the `*Declined` event.
  - `rows_survive_0089`: a store at `0088` with one row per table and status, migrated, reads
    back the same.
- [ ] **Step 2:** `cargo test -p shadows-core --test declined_proposals` fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Passes, with `cargo test -p shadows-core --test design_decisions --test design_vision --test design_parts`.
- [ ] **Step 5:** Commit.

## B-284 · Decline over HTTP

**Files:**
- Modify: `crates/shadows-http/src/design.rs` (three handlers), `crates/shadows-http/src/roadmap.rs` (one),
  `crates/shadows-http/src/routes/core.rs` (`design` group), `crates/shadows-http/src/contract.yaml`
- Modify: `api/openapi.json` (regenerated)
- Test: `crates/shadows/tests/design_routes.rs`

**Interfaces:**
- Consumes: `Design::decline_proposal`, `DeclineTarget`, `DeclineOutcome` (B-283).
- Routes, each calling `decline_proposal` once, body `{ command_id: string }` (the decision's
  adds `version: number`), answer `DeclineOutcome`:
  `POST /api/projects/{id}/vision-proposals/{proposal_id}/decline`,
  `POST /api/projects/{id}/map-proposals/{proposal_id}/decline`,
  `POST /api/projects/{id}/roadmap-proposals/{proposal_id}/decline`,
  `POST /api/projects/{id}/decisions/{decision}/decline`. Refusals map as the approve routes'.

- [ ] **Step 1: Write the failing test** `proposals_are_declined_over_http`: one of each kind
  declined over HTTP answers 200 with `DeclineOutcome`; a second decline with another
  `command_id` is 409 for the decision and the approve routes' status for the others.
- [ ] **Step 2:** `cargo test -p shadows --test design_routes` fails.
- [ ] **Step 3:** Implement; regenerate `api/openapi.json`.
- [ ] **Step 4:** Passes, with `cargo test -p shadows --test openapi`.
- [ ] **Step 5:** Commit.

## B-281 · Acceptance: an external Claude Code asks, then approves

- Owner: the controller with Mohammed; no code. Needs B-276 to B-280, B-282 to B-284 and the
  web's tasks.
- On a fresh `testing` project through `shadows serve`, the browser, and Claude Code in the
  desktop app connected from Settings:
  1. Claude proposes the vision; its question box appears; Accept → approved, the web shows
     "Approved through <connection name>".
  2. A decision: Decline → Claude asks what to change and proposes v2; Accept → v2 accepted.
  3. `claude -p` (headless) proposes a decision and does not accept it; it stays proposed and
     shows on the waiting page with the sidebar badge.
  4. On the waiting page: Accept one card, Skip one, Decline one; the badge counts down and
     the declined one reads declined in Design.
- Done when `docs/evidence/<date>-external-approvals-live.md` records the three runs.

## Not in this plan

- `plan_approve` for an external agent: not in the ruling; plans stay the person's button.
- The Codex desktop app: Claude Code first (Mohammed, 2026-12-05).
- `task_wait` carrying "your proposal was accepted": the agent asked the person itself.
- The web's "Waiting for you" page and sidebar (Mohammed, 2026-12-05) are Masada's; the
  backend gives B-276, B-282, B-283 and B-284 (shared request `2026-12-05-external-approvals.md`,
  accepted 2026-12-05; web plan `docs/frontend/plans/2026-12-05-waiting-for-you.md`, F-158 to F-163).
- Narrowing rows before `outdated` is derived in `waiting` (Codex review, 2026-12-05): no one
  has met its cost; B-282 reuses the four list reads whole.
- An agent declining its own proposal on the person's Decline: it proposes a replacement
  instead; Decline stays the person's button (B-283).
