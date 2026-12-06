# Core backend stages

This file tracks the existing Shadows Core backend only. See
[the documentation map](../README.md) for AYLUL and independent service work.

## Now

Rules for every task: CLAUDE.md "Code structure"; its strict rule binds every task: start at
`AppCore`, work only in the owning service. Live keys: only `OPENROUTER` and `API_KEY_MINIMAX`,
read with a loop, never `. ./.env`, never printed or committed. Before dispatch the controller
expands each task's named scope into exact caller, test, contract and map paths and records the
affected test commands. A blocked task is not a builder assignment. Per-task checks are focused;
the full gate and whole-branch review run once before each delivery PR.

The local delivery program is complete: its slices 1, 1b, 3, 2, 4, 5 and 6 are on `main`, the last
at `449d4f95` (PR #70). Its plan is `docs/backend/plans/2026-11-09-local-delivery-program.md` at
`449d4f95`. The code record's slices 1 and 2 are on `main`: the contract check (PR #73, `7b7abec`), and
the project's state, its diagrams' data and `code_where` with the code record sent to the Planner
(PR #75, `4d69977d`). Codex commit recovery is on `main` in PR #75, and its live acceptance is closed
(`docs/backend/stages.md` at `4d69977d`, 2026-11-23). PR #76 (`e7b9332`) is on `main`: the project recheck on the plan page, the
streams that replace the polls, and the backend review fixes; its tasks are in the Shipped table.
The Claude Code catalog test passes signed in (Shipped, PR #76).
PR #77 (`3b17985f`) is on `main`: the Planner's project switches (§23.9 PR 3c), its tasks in the Shipped
table. PR #78 (`261c1abe`) is on `main`: delivery links between a plan, its tasks and their roadmap
outcome (§18.3), and named external connections with an editable project scope (B-236).
PR #79 (`6680cfd8`) is on `main`: the last five backend review fixes (B-244 to B-248); the suspended
name index and its `shadows-index` crate are gone; test temp files go under `target/tmp`. Its tasks are in the Shipped table.
PR #80 (`ec50f66f`) is on `main`: external agents work like the Planner (B-249 to B-261, B-263 to B-268), and the
guided MCP tools (B-269 to B-275). Only B-262, the external agents' live acceptance, is open; see the
"External agents like the Planner" section below. Its tasks are in the Shipped table.

The Windows `testing7` run is recorded in `docs/evidence/2026-11-22-testing7-go-notes-live.md`
at `627a0e94`.

### Shipped

A shipped task's entry, and its plan once deleted, are in this file in Git at the commit named.

| PR | Work | Tasks | Entries at |
|---|---|---|---|
| #41 | Architecture restructuring (plan at `c604d06c`) | A-0 to A-21, A-23, B-10, B-11; A-8c, A-8d, A-19b, A-19c in `d7a722cd` | `c7e7bac4` |
| — | A-6 settled with no code change (approval-authority spec §24.2, 2026-10-27) | A-6 | `4d5c022d` |
| #45 | The breakdown route goes; fixtures close their database first | A-7b, B-12 | `29ddfd88` |
| — | A-22 (product workspaces) deferred, trigger in [future](../core/future.md) "Housekeeping" | A-22 | `3dc2437f` |
| #46 | `PATCH /api/me` | B-13 | `e95b79c3` |
| #47 | The Hermes daemon goes; AYLUL project check and master key move into Core | A-8b1, A-8b2, B-14 to B-18 | `4f23c717` |
| #48 | Tool activity ([spec](specs/2026-10-31-tool-activity-design.md)) | B-19 to B-23 | `ce31036d` |
| #49 | AYLUL agents and panel, Core side | B-24 to B-34 | `b40e077b` |
| #51 | Agent identity and background tasks | B-35 to B-37 | `16da6b8c` |
| #52, #53 | Per-tool MCP permissions, and its review fixes | B-38, B-39, F-80 | `9c7c7e5a` |
| #54 | Agent groups, messaging slice 1 ([spec](specs/2026-11-03-agent-messaging-design.md)) | B-40 to B-46, F-81 to F-85, U-9, U-10 | `9e5b9ab2` |
| #55 to #57 | Planner context slices 1 to 3 ([spec](specs/2026-11-04-planner-context-design.md)) | B-47 to B-59, F-86 to F-89 | `fc78cb7`, `024432fc`, `1b413fc4` |
| #58 to #61 | Structure and depth, slices 1 to 5 | B-60 to B-82, F-90 to F-95 | `26bf739e`, `b64242a7`, `a4f89386` |
| #62 | ACP upgrade and conversation order | B-83, B-84, F-96 | `3a443ea0` |
| #63 | Codex app-server | B-85 to B-87, F-97 | `217d7540` |
| #64 | Executors, slices 0 and 1 | B-89 to B-93, F-98 | `c71b263d` |
| #65, #66 | Local delivery slices 1, 1b and 3, and its review fixes | B-95, B-96, B-99 to B-101, B-103, B-104, B-106, B-120 to B-136, F-106 to F-113 | `617d806f` |
| #67 | Codex images and language servers, slice 2 ([design](specs/2026-11-13-language-servers-design.md)) | B-137, B-138a, B-138 to B-146, F-114 to F-116 | `db760593` |
| #68 | Slice 4: attempt context, task questions, conflicts and compatible ready groups ([design](specs/2026-11-14-task-questions-design.md)) | B-107 to B-109, B-147, B-148, F-102; B-149 (acceptance: browser on `testing4`, 2026-11-14; closed 2026-11-18; its live tests ran in #72, B-164) | `d73bb646` |
| — | Codex in the real Planner and executors slice 1, accepted by Mohammed in the browser (2026-11-15); their plans deleted | B-88, B-94 | `7846c2d9` |
| #69 | Slice 5: checks, returns and messages to a task's agent ([design §5.3, §5.4](specs/2026-11-08-executors-design.md#54-checks-shadows-runs-mohammed-2026-11-15)) | B-111, B-113, B-114, B-150, B-151 (acceptance, evidence (`docs/evidence/2026-11-15-slice-5-checks.md` at `4031168f`)) | `4031168f` |
| #70 | Slice 6: stop control, interruption, project rechecks and decisions (plan `docs/backend/plans/2026-11-16-slice-6-stop-control.md` at `449d4f95`; accepted in the browser on `testing6`, 2026-11-16) | B-117, B-152, B-153, B-154, B-105, B-118; F-121 to F-124 | `449d4f95` |
| #71 | Executor choices per task, the Codex protocol check (plan `docs/backend/plans/2026-11-18-codex-protocol-check.md` at `0e281585`), global external connections (plan `docs/backend/plans/2026-11-18-external-agent-connections.md` at `0e281585`; [spec](specs/2026-11-18-external-agent-connections-design.md)); executor choices plan at `0e281585`, shared request `docs/shared/requests/2026-11-18-executor-choices.md` at `0e281585` | B-155 to B-158, B-160, B-161; F-125 | `0e281585` |
| #72 | Plan progress for a plan version (B-163, F-127), one delivery's start failure refused without stalling the others (B-162), slice 4's live tests and the planned-consumer fix (B-164, B-166; evidence `docs/evidence/2026-11-18-slice-4-live.md`), structure and depth on a real provider (B-165; evidence `docs/evidence/2026-11-18-structure-and-depth-live.md`), Settings › Code as one row (F-126), visual acceptances (F-128; evidence `docs/evidence/2026-11-18-visual-acceptance.md`) | B-162 to B-166; F-126 to F-128 | `753b26a4` |
| #73 | Task contracts checked against the code: file refusals (B-167, B-169), a big listing no longer stalls Shadows (B-168), the code record's first slice (plan `docs/backend/plans/2026-11-19-code-record.md` at `7b7abec`; the `contract` check and the record written with done, B-170 to B-173; acceptance on Sonnet with pyright, B-174; evidence `docs/evidence/2026-11-19-code-record-live.md`), the Report tab's contract row (F-129) | B-167 to B-174; F-129 | `7b7abec` |
| — | Executor choices accepted by Mohammed in the browser (2026-11-18); the signed-in live tests were not recorded. Its plan is deleted (`docs/backend/plans/2026-11-18-executor-choices.md` at `7029198`) | B-159 | `7029198` |
| #75 | Project state and the code record: Design's tables and screens pinned by tasks, element states, `project_state` (B-175 to B-181, B-187; evidence `docs/evidence/2026-11-21-code-record-2-live.md` at `4d69977d`); `code_where` and the Planner asking it, and the code record sent with the Planner's context (B-182 to B-186, B-188 to B-193); Codex commit recovery: the Git-write procedure and Start's readiness for an attempted task (plan `docs/backend/plans/2026-11-22-codex-commit-recovery.md` at `4d69977d`; B-194, B-195; B-196 closed 2026-11-23; evidence `docs/evidence/2026-11-22-codex-commit-recovery-live.md` at `4d69977d`); the web's state, diagrams and `code_where` (F-130 to F-136) | B-175 to B-195; F-130 to F-136 | `4d69977d` |
| #76 | The plan page's project recheck and its live panel (B-206, B-207); the project and thread streams replace the polls (B-208 to B-210); a hold reports only project files (B-197); the Codex 0.171.0 protocol (B-198); a Codex conversation in `ask` commits (B-201); an interrupted recheck runs again (B-202); a slow Codex start names its reason (B-203); Shadows' Codex model list reread (B-204); the Claude Code catalog test passes, no code change (B-205); the backend review fixes (B-211 to B-229; plan `docs/backend/plans/2026-11-25-backend-review-fixes.md` at `e7b9332`; its deferred tasks shipped in #79, `6680cfd8`) | B-197, B-198, B-200 to B-229; F-137 to F-144 | `e7b9332` |
| #77 | The Planner's project switches (§23.9 PR 3c; plan `docs/backend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`; accepted on Claude Code through `shadows serve` and the browser on 2026-11-25, `docs/evidence/2026-11-25-planner-switches-probe.md` at `3b17985f`) | B-230 to B-235; F-145 to F-148 | `3b17985f` |
| #78 | Named external connections with an editable project scope (plan `docs/backend/plans/2026-11-26-external-connection-management.md` at `261c1abe`); delivery links between a plan, its tasks and its roadmap outcome (§18.3; plan `docs/backend/plans/2026-11-26-delivery-traceability.md` at `261c1abe`; live run `docs/evidence/2026-11-26-delivery-traceability-live.md`) | B-236 to B-243; F-149 to F-152 | `261c1abe` |
| #79 | The last five backend review fixes: a call-hierarchy question bounded by one deadline and a root cap (B-244); the map's parents indexed once during validation (B-245); usage rows folded as SQLite returns them (B-246); one table for the crate dependency rules (B-247); the suspended name index and the `shadows-index` crate removed, migration `0082` drops `code_tag` (B-248). Also: test temp files under `target/tmp`; `fake-acp` and `fake-codex` built once per nextest run; `.claude/settings.json` enables the Rust and TypeScript language-server plugins | B-244 to B-248 | `6680cfd8` |
| #80 | External agents like the Planner: a project grant on the Planner's task calls (B-249); vision, map and roadmap proposals, decisions and design elements kept with their provenance (B-250, B-251); an executor chosen by an external agent (B-252); the external inventory grown to the Planner's (B-253); each attempt's report kept for its author, one wait over MCP and HTTP, and a task run that says its result waits (B-257 to B-261); the review findings and every notice to its author (B-263 to B-268); guided MCP tools: every shape finding reported, `project_state` answers the stage's next steps, `draft_start` takes `command_id` and links outcomes, `draft_prepare` removed (B-269 to B-274); the `testing10` acceptance with no guessed refusal (B-275; evidence `docs/evidence/2026-11-29-guided-mcp-tools-live.md`). Late CI fixes: the desktop job creates `target/tmp` before cargo, migration `0084`'s checksum is pinned, six stale tests are updated. B-262 stays open | B-249 to B-261, B-263 to B-275 (B-262 open); F-153 to F-157 | `ec50f66f` |

Replaced or dropped without being built: B-97, B-98, B-119 (by slice 2), B-102, B-110 (with the
critic), B-112 (by the Planner's judgment), B-115, B-116 (by B-125 and B-126). Their entries are in
this file at `db760593`.

### Known and left

- A delivery whose turn started but whose link keeps failing on storage retries without a bound and
  holds back every group's turn endings until it links (`crates/core-messages/src/deliveries.rs`);
  bounding it would drop a running turn's reply. Dispatch of other groups continues. A start that
  keeps failing is refused after three tries (`docs/backend/stages.md` at `753b26a4`).
- `Plans::owner_thread` (planner context spec §6, slice 4) waits for messaging slice 3.
- Structure and depth slices 1 to 5 ran on a real provider on 2026-11-18 (`docs/evidence/2026-11-18-structure-and-depth-live.md`); the FastAPI example and the two-layers-at-one-place refusal were not run live.
- Recorded acceptances: §10 of the AYLUL agents design (2026-11-03, desktop app); planner context slices
  1 and 2 (evidence `docs/evidence/2026-11-04-planner-context-probe.md` at `4031168f`); slice 2's language servers on
  `testing4` (2026-11-13); slice 4's browser acceptance on `testing4` (2026-11-14, B-149); slice 6's
  browser acceptance on `testing6` (2026-11-16, B-118); executor choices in the browser (2026-11-18, B-159).
- Slice 4's live tests ran on 2026-11-18 (`docs/evidence/2026-11-18-slice-4-live.md`): 7 pass; `live_executor_asks_about_a_planned_consumer` failed and passes since the fix in `docs/backend/stages.md` at `753b26a4`.
- Slice 6's live test (`stop_control_live`) and its evidence file were dropped (Mohammed, 2026-11-16).
- B-150 keeps its own per-thread message queue beside Turns' queue; reusing Turns' queue needs the executor session restored by thread.
- The web derives "stopped on the additions cap" itself; a Core field on `TaskRun` should own it.
- When the file check of B-167 (`docs/backend/stages.md` at `7b7abec`) is skipped (no project folder, first listing running), the Planner is not told; it saw a like edit refused before and could not tell why.
- TypeScript's language server is `tsc --lsp` (TypeScript 7); on a machine with TypeScript 6 a TypeScript task's `contract` check is `not_run` with the server's error line (`docs/evidence/2026-11-19-code-record-live.md`).
- The contract check's Go shapes (`(*X).m`) are tested on recorded gopls answers only; no live gopls run yet.
- A language server that exits is not started again until `shadows serve` restarts; until then `code_where` gives the record's half with `unchecked` and why (evidence, fifth run).
- A Planner's `Read` (Claude) and read-only sandbox (Codex) can read any file the account can, outside the project too; only its instructions keep it in the project. Accepted as is by Mohammed on 2026-11-18.
- A reviewer's denial of a Codex Git approval is not observed: `ask` routes every approval to Codex's `auto_review`, so a person cannot reject one (`docs/evidence/2026-11-23-codex-commit-recovery-live.md`; `docs/backend/stages.md` at `4d69977d`, B-196).
- The live check of a Codex conversation in `ask` (two Codex executors commit first time, `testing8`, 2026-11-24) is recorded in `docs/evidence/2026-11-23-testing8-go-python-live.md`; a full executor run on `testing8` is not yet repeated (`docs/backend/stages.md` at `e7b9332`, B-201).
- The executor menu in a browser offers `gpt-6.2-sol` (seen by Mohammed, 2026-11-28).
- Whether a model switch refused with a 403 (quota out) should skip that one model in the Claude Code catalog probe is open (`docs/backend/stages.md` at `e7b9332`, B-205).
- Project state keeps element-state facts beside stage and layout, and reads per plan; no measurement asked for the split or the batching (`docs/backend/stages.md` at `e7b9332`, B-223).
- Whether the provider form says a clipped catalog was clipped is Masada's decision; the field is on the wire (`docs/backend/stages.md` at `e7b9332`, B-227).
- The Planner's project switches (§23.9 PR 3c) left out, on purpose: a live session picking up a switch change without reopening; `CLAUDE.md` reaching a resumed or forked conversation; a skills folder left by a daemon that stopped with a session open, which stays until that thread opens again (plan `docs/backend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`, Mohammed, 2026-11-25).
- The automated `planner_switches_live.rs` of B-235 is not written: the container had no `API_KEY_MINIMAX`. The acceptance is the browser run on Claude Code (`docs/evidence/2026-11-25-planner-switches-probe.md` at `3b17985f`).
- A broad write scope such as `todo/**` does not reach a nested part: the task shows under its root part only, not under a nested part it could write (`docs/evidence/2026-11-26-delivery-traceability-live.md`, finding 3).
- State reads each linked outcome whole to show its title; a title-only Design read would be cheaper (B-241).
- Of the five findings of B-242 (`docs/evidence/2026-11-26-delivery-traceability-live.md`, "Findings"), two were fixed before #78 merged: the Approve bar no longer says "Nothing blocks approval" for a plan missing its links (`40ca34be`), and the last-link refusal names the plan by its title (`7a6e3af2`). Open: the broad scope above, and an outcome linked only to pass the gate (the Planner's prompt asks against it; nothing stops a person). The fifth, a `**` scope shown unmapped, is the design.
- Outcome acceptance is not recorded by Shadows: no owner decides an outcome's acceptance items ([§18.3 OPEN](../core/specs/2026-10-03-project-planning-workspace-design.md#183-roadmap-outcomes), 2026-11-26; [future](../core/future.md)).
- Python checks left inconclusive by `__pycache__` (live-run finding 5 of `docs/evidence/2026-11-29-guided-mcp-tools-live.md`): the checks' owner; no task yet.
- Decisions proposed by an external agent have no place in the web to be accepted: the Accept button is only on the decision card inside a conversation, and `DecisionRecord` carries no `thread_id` or `connection_id` to tell them apart. Its work is the "External approvals" section below (B-276 to B-284).
- The crate dependency table (`docs/backend/stages.md` at `6680cfd8`) holds production and build edges only: a dev-only edge between service crates is no longer checked, where the old `Cargo.lock` tests held it too. A test fake (`fake-acp`, `fake-codex`) is refused as a production edge.

## Open

B-244 to B-248 are done and shipped in PR #79 (`6680cfd8`), so the backend review fixes have no task
left; their entries are in `docs/backend/stages.md` at `6680cfd8`. B-199 is open, paused: the
`testing8` run is finished and its findings below remain. The tasks that PRs #75 to #80
delivered are in the Shipped table, and their open remainders are in Known and left. B-262
is the one external-agent task left open, in its section above.

### B-199 · Finish the testing8 live run, and the findings it left

- Status: the run is finished (2026-11-23): all 14 tasks judged done, both programs run end to
  end on one data file (Go 8 packages pass, pytest 39 passed). The findings below remain.
- Findings, not fixed ([evidence](../evidence/2026-11-23-testing8-go-python-live.md)):
  - Codex's sandbox cannot run the WindowsApps `python` alias, so executors report Python checks
    `not_run` (Shadows' own checks pass them). Accepted as is (Mohammed, 2026-11-28): it is the
    machine's setup, not Shadows. The alias is Python Install Manager's (or the Store's) app
    execution alias; the shims in `AppData\Local\Python\bin` come later in PATH. A project with its
    own venv is not affected: `.venv\Scripts\python.exe` is a plain program inside the project.
    Shadows does not look for a project's `.venv`; a check uses it only when its command names it.
    Not yet seen: whether the Planner writes a venv's path into a check when the project has one.
  - Every Codex executor's first `git add` is denied on `index.lock`, then approved: one extra
    round per task. Fixed in PR #76 (`e7b9332`).
  - A Codex start slower than `setup_wait` (20 s) because its model-list refresh timed out fails
    to open, and the reason is only in Codex's own log. Fixed in PR #76 (`e7b9332`).
  - Shadows' Codex model list did not offer `gpt-6.2-sol`. Fixed in PR #76 (`e7b9332`).
  - `live_the_claude_code_catalog_lists_each_models_efforts` failed; not examined. Passes signed in
    in PR #76 (`e7b9332`); the 403 question is in Known and left.
  - pyright is not installed on this machine (each Python contract is `unchecked`).
  - Codex's sandbox could not copy a fixture into its temporary folder (`PermissionError`), so an
    executor's subprocess test did not run there.
  - The sandbox findings are Codex's only: a Claude Code executor on the same project ran pytest,
    copied into a temp folder and committed with no denial (`6a662f5`).
  - The Planner counted 15 tasks; the plans hold 14.
- Done when: each finding is fixed, accepted or moved to future.

## External agents like the Planner (B-262)

Spec: [external connections, "An external agent works like the Planner"](specs/2026-11-18-external-agent-connections-design.md#an-external-agent-works-like-the-planner-mohammed-2026-11-28)
and [§24.2](../core/specs/2026-10-08-approval-authority-design.md) (an external agent never
approves). Every decision there is Mohammed's (2026-11-28). Shared request:
[`2026-11-28-external-agents-like-the-planner.md`](../shared/requests/2026-11-28-external-agents-like-the-planner.md);
accepted by Masada on 2026-11-28 (`c53ea0df`). Its tasks B-249 to B-268 and F-153 to F-157 are
on `main` in PR #80, and their entries are in `docs/backend/stages.md` at `ec50f66f`.

Rules for every task here:
- An external agent is a `GrantKind::Project` grant, the one its connection selects for the
  call's `project_id` (`Grants::external_project`). It proposes, writes plans and runs tasks;
  it never approves: `vision_approve`, `map_approve`, `roadmap_approve`, `plan_approve` and
  `Design::planner_approver` keep refusing it.
- Where a Planner call records `principal_kind: "Thread"` with its thread id, an external call
  records `principal_kind: "Grant"` with its grant id (as `Writer::External` already does).
- Scopes, checks and the executor's own approvals do not change for an external caller.
- No Planner takes over an externally written plan, and no notice goes to any thread for it.
- Shadows never wakes an external agent and keeps no address for it; the agent waits
  (`task_wait`, or its client's Stop hook on the HTTP route). The clients are Claude Code and
  the Codex desktop app (Mohammed, 2026-11-28).

Not owned, so left out:
- `project_change_note` records a `ProjectChange` entry in the Planner's thread
  (`Turns::note_change`). An external agent has no thread, and no service owns where its note
  would go. It stays out of the external inventory until the controller names an owner.
- Questions an executor asks a plan's author (`task_question`) for an external plan are not in
  the spec; they keep today's path.

### B-262 · Acceptance: an external agent takes a project from idea to done tasks

- Status: todo. Its needs (B-249 to B-261, and the web tasks F-153 to F-157) are on `main` in PR #80
  (`ec50f66f`); the three live runs need Mohammed and the Claude Code and Codex clients.
- Owner: the controller with Mohammed; no code.
- Run, on a fresh `testing` project through `shadows serve` and the browser:
  1. Claude Code connected from Settings with its `asyncRewake` Stop hook: it proposes vision,
     map and roadmap; Mohammed approves each with the button; it writes and starts a plan; the
     hook wakes it with each attempt's report and it judges it.
  2. The Codex desktop app with its Stop hook: busy while it waits, answered with the report;
     an attempt longer than the hook's timeout leaves its report for the next wait.
  3. An attempt that ends with no one waiting shows as waiting for its author; the next wait
     answers it at once.
- Done when: `docs/evidence/<date>-external-agents-like-the-planner-live.md` records the three
  runs and their findings.

## External approvals (B-276 to B-284)

Plan: [external approvals](plans/2026-12-05-external-approvals.md), approved by Mohammed on
2026-12-05. Spec: [guided MCP tools, the rulings of 2026-12-05](specs/2026-11-28-guided-mcp-tools-design.md#elicitation-is-not-this).
Shared request: [`2026-12-05-external-approvals.md`](../shared/requests/2026-12-05-external-approvals.md),
accepted by Masada on 2026-12-05. Web plan: `docs/frontend/plans/2026-12-05-waiting-for-you.md`.

Rules for every task here: the plan's "Global Constraints", and its task section is the task's
full text (files, interfaces, tests, commands). An external approval is the person's answer
relayed by the agent: agent `external:<grant>`, principal `user:local`, no request entry. The
order below is the build order; B-281 runs last.

### B-276 · A decision says who proposed it; every proposal keeps its connection
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-276--a-decision-says-who-proposed-it-every-proposal-keeps-its-connection
- Needs: none
- Read: `crates/core-design/contract.yaml` (`decisions`, proposals); `crates/core-db/migrations/0084_external_design_proposals.sql`; `crates/core-design/src/store/proposal_origin.rs`
- Touch: `crates/core-db/migrations/0088_decision_provenance.sql` (new), `crates/core-design/src/model.rs`, `crates/core-design/src/store/decisions.rs`, `crates/core-design/src/store/proposals.rs`, `crates/core-design/src/store/map_proposals.rs`, `crates/core-design/src/store/roadmap_proposals.rs`, `crates/core-design/src/store/proposal_read.rs`, `crates/core-design/src/store/map_proposal_read.rs`, `crates/core-design/src/store/roadmap_proposal_read.rs`, `crates/core-design/contract.yaml`, `api/openapi.json`, `crates/shadows-core/tests/design_decisions.rs`, `crates/shadows/tests/design_routes.rs`
- Done when: `cargo test -p shadows-core --test design_decisions --test design_vision --test design_parts` and `cargo test -p shadows --test design_routes --test openapi` pass, with the plan's four new tests

### B-277 · An external agent approves its own vision, map and roadmap proposals
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-277--an-external-agent-approves-its-own-vision-map-and-roadmap-proposals
- Needs: B-276
- Read: `crates/core-grants/contract.yaml`; `crates/core-design/contract.yaml`; `crates/core-plans/contract.yaml` (roadmap approval); [§24.2](../core/specs/2026-10-08-approval-authority-design.md)
- Touch: `crates/core-grants/src/lib.rs` (line 7: also re-export `ExternalApprover`), `crates/core-grants/src/approver.rs`, `crates/core-grants/src/approval.rs`, `crates/core-grants/contract.yaml`, `crates/core-design/src/proposal_context.rs`, `crates/core-design/src/proposals.rs`, `crates/core-design/src/map_proposals.rs`, `crates/core-design/src/store/proposal_origin.rs`, `crates/core-design/src/store/proposal_approval.rs`, `crates/core-design/src/store/map_approval.rs`, `crates/core-design/src/store/roadmap_approval.rs`, `crates/core-design/contract.yaml`, `crates/core-plans/src/roadmap_approval.rs`, `crates/core-plans/contract.yaml`, `crates/shadows-mcp/src/workspace_tools.rs`, `docs/core/specs/2026-10-08-approval-authority-design.md`, `crates/shadows-core/tests/external_approvals.rs` (new), `crates/shadows-core/tests/design_parts/roadmap.rs` (line 307: the call becomes `approve_roadmap_proposal_as_agent(&f.grant, None, &card.id)`), `crates/shadows/tests/workspace_mcp.rs` (line 141: the call becomes `approve_vision_proposal_as_agent(&grant, None, &proposal.id)`)
- Notes:
  - Write `external_approvals.rs` first and see each new test fail before the code (plan Step 2).
  - `ProposalOrigin::check_approver` refuses another connection with `GrantsError::GrantScopeMessage` (`crates/core-grants/src/error.rs:11`), not `StorageError::Constraint`, so the caller reads `GrantScope`.
  - `store/map_approval.rs`: a first map with a waiver refuses every approver that is not `Approver::Person`.
  - The three store approvals already call `Grants::authorise_in` before the replay check; the `External` branch adds only `check_writer`.
  - `external_approvals.rs` builds its own setup: a first map without waivers needs a frontend part; it does not import `design_parts.rs` helpers.
- Done when: `cargo test -p shadows-core --test external_approvals --test design_vision --test design_parts` and `cargo test -p shadows --test workspace_mcp` pass

### B-278 · An external agent accepts its own decision
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-278--an-external-agent-accepts-its-own-decision
- Needs: B-276, B-277
- Read: `crates/core-design/contract.yaml` (`decisions`)
- Touch: `crates/core-design/src/decisions.rs`, `crates/core-design/src/store/decisions.rs`, `crates/core-design/contract.yaml`, `crates/shadows-core/tests/design_decisions.rs`
- Done when: `cargo test -p shadows-core --test design_decisions` passes, with the plan's six new tests

### B-279 · The external tools: ask the person, then approve
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-279--the-external-tools-ask-the-person-then-approve
- Needs: B-277, B-278
- Read: `crates/shadows-mcp/src/contract.yaml`; `crates/core-grants/contract.yaml` (tool lists); `crates/project-state/contract.yaml` (`next`)
- Touch: `crates/core-grants/src/tools.rs`, `crates/core-grants/contract.yaml`, `crates/shadows-mcp/src/decision_tools.rs`, `crates/shadows-mcp/src/workspace_tools.rs`, `crates/shadows-mcp/src/external_tools.rs`, `crates/shadows-mcp/src/server.rs`, `crates/shadows-mcp/src/contract.yaml`, `crates/project-state/src/next.rs`, `crates/project-state/contract.yaml`, `docs/backend/specs/2026-11-18-external-agent-connections-design.md`, `crates/shadows/tests/mcp_tools.rs`, `crates/shadows/tests/mcp_server.rs`, `crates/shadows-core/tests/project_state_next.rs`
- Done when: `cargo test -p shadows --test mcp_tools --test mcp_server` and `cargo test -p shadows-core --test project_state_next --test person_questions` pass

### B-280 · Route registration split by domain
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-280--route-registration-split-by-domain
- Needs: none
- Read: `crates/shadows-http/src/contract.yaml`; `docs/codebase/README.md` (the `shadows-http` rows)
- Touch: `crates/shadows-http/src/routes/mod.rs` (new), `crates/shadows-http/src/routes/core.rs` (new), `crates/shadows-http/src/routes/aylul.rs` (new), `crates/shadows-http/src/lib.rs`, `crates/shadows-http/src/contract.yaml`, `docs/codebase/README.md`
- Done when: `cargo test -p shadows-http route_table_stack` and `cargo test -p shadows --test openapi --test codemap --test architecture` pass, and `git diff --exit-code api/` prints nothing

### B-282 · What waits for the person, listed by Core
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-282--what-waits-for-the-person-listed-by-core
- Needs: B-276, B-277, B-280
- Read: `crates/core-design/contract.yaml` (proposals, `decisions`); the shared request's "Backend answer"
- Touch: `crates/core-design/src/waiting.rs` (new), `crates/core-design/src/lib.rs`, `crates/core-design/src/model.rs`, `crates/core-design/src/store/mod.rs`, `crates/core-design/src/store/proposal_read.rs`, `crates/core-design/src/store/map_proposal_read.rs`, `crates/core-design/src/store/roadmap_proposal_read.rs`, `crates/core-design/src/store/decisions.rs`, `crates/core-design/contract.yaml`, `crates/shadows-http/src/design.rs`, `crates/shadows-http/src/routes/core.rs`, `crates/shadows-http/src/contract.yaml`, `docs/codebase/README.md`, `api/openapi.json`, `crates/shadows-core/tests/waiting.rs` (new), `crates/shadows/tests/design_routes.rs`
- Done when: `cargo test -p shadows-core --test waiting` and `cargo test -p shadows --test design_routes --test openapi --test codemap` pass

### B-283 · The person declines a pending proposal
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-283--the-person-declines-a-pending-proposal
- Needs: B-277, B-282
- Read: `crates/core-design/contract.yaml`; `crates/core-events/contract.yaml` (the project stream); `crates/core-db/migrations/0084_external_design_proposals.sql`
- Touch: `crates/core-db/migrations/0089_declined_proposals.sql` (new), `crates/core-design/src/decline.rs` (new), `crates/core-design/src/store/proposal_decline.rs` (new), `crates/core-design/src/lib.rs`, `crates/core-design/src/store/mod.rs`, `crates/core-design/src/proposals.rs`, `crates/core-design/src/model.rs`, `crates/core-design/src/store/proposal_approval.rs`, `crates/core-design/src/store/map_approval.rs`, `crates/core-design/src/store/roadmap_approval.rs`, `crates/core-design/src/store/decisions.rs`, `crates/core-design/src/waiting.rs`, `crates/core-design/contract.yaml`, `crates/core-events/src/store.rs`, `crates/core-events/contract.yaml`, `docs/codebase/README.md`, `crates/shadows-core/tests/declined_proposals.rs` (new), `crates/shadows-core/tests/waiting.rs`
- Done when: `cargo test -p shadows-core --test declined_proposals --test waiting --test design_decisions --test design_vision --test design_parts` passes

### B-284 · Decline over HTTP
- Status: done
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-284--decline-over-http
- Needs: B-280, B-283
- Read: `crates/shadows-http/src/contract.yaml`; the shared request's "Fields" (the four `decline` rows)
- Touch: `crates/shadows-http/src/design.rs`, `crates/shadows-http/src/roadmap.rs`, `crates/shadows-http/src/routes/core.rs`, `crates/shadows-http/src/contract.yaml`, `api/openapi.json`, `crates/shadows/tests/design_routes.rs`
- Done when: `cargo test -p shadows --test design_routes --test openapi` passes

### B-281 · Acceptance: an external Claude Code asks, then approves
- Status: done (Mohammed, 2026-12-06; evidence `docs/evidence/2026-12-06-external-approvals-live.md`)
- Plan: docs/backend/plans/2026-12-05-external-approvals.md#b-281--acceptance-an-external-claude-code-asks-then-approves
- Owner: Mohammed runs the live Claude Code and browser acceptance.
- Done when: `docs/evidence/<date>-external-approvals-live.md` records the plan's four runs
