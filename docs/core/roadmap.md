# Project planning — delivery roadmap

- **Date:** 2026-10-03
- **Status:** Active delivery roadmap, expanded by Mohammed's local-first
  completion objective on 2026-10-04. Stages 1 and 2 are done.
- **Purpose:** The whole delivery sequence requested during brainstorming.
  This is the whole-project delivery sequence. Mohammed authorized continued
  work on `codex/full-project-vision`, derived from cleanup commit `e290df6`,
  with local use first. Each subsystem keeps its own owner spec and detailed
  implementation plan; this roadmap does not invent its technical rules.
- **Product intent:** [vision §9](vision.md#9-the-roadmap-shared-contracts-and-the-effect-of-a-change).
- **First release owner:** [§18](specs/2026-10-03-project-planning-workspace-design.md).

## Where it stands

Stages 1 and 2 and §16 1b are merged on `main`; guided planning (§23) PRs 0 to 5
are merged, and PR 3c, the Planner's project switches, is merged in PR #77 (`3b17985f`). Stage 3 is in progress: its slice 1 (the anchor and the sourced
context) is merged in PR #55 (`fc78cb7`); the re-send after a compaction (slice 2) is merged in PR #56
(`024432fc`) and passed its live acceptance on 2026-11-04; the inspection view is merged in PR #57
(`1b413fc4`). Its slice 4 (`Plans::owner_thread`) waits for messaging slice 3. The history of the earlier plans is in
Git at `f1459dcc`.

Stage 4 is started, not done. On `main`: the ACP upgrade and the Codex app-server (PRs #62 and #63, `3a443ea0`
and `217d7540`); executor slices 0 and 1 (PR #64, `c71b263d`); and the Planner that runs and judges tasks, sets the
project up first, and reads the code and each commit (PR #65, `617d806f`; PR #66, `5a52a06a`, is its review); and Codex images, the language servers (`code_lsp`), the question card and Settings › Code (PR #67, `db760593`). The browser run of an executor (B-94) and Codex's acceptance on a real Planner (B-88) were accepted on 2026-11-15. Tasks that run together (slice 4 of the executors design) are on `main` (PR #68, `d73bb646`): their browser acceptance ran on 2026-11-14; their live tests ran on 2026-11-18 (B-164, PR #72). Checks and messages to a task's agent (slice 5 of the executors design) are on `main` (PR #69, `4031168f`): Shadows confirms a task's checks on a quiet project and returns a failed one to its executor, the Planner judges on the recorded results, and `message_agent` reaches a task's agent; the acceptance is in evidence (`docs/evidence/2026-11-15-slice-5-checks.md` at `4031168f`). Stop control, interruption, project rechecks and decisions (slice 6 of the executors design) are on `main` (PR #70, `449d4f95`): the Planner lists the attempts that still hold a scope, a new Start continues from a stopped attempt's files, the Planner hears of an interrupted attempt and of the person's Stop, a done mark reruns the checks of the plan's done tasks, and the Planner proposes project decisions that the person accepts; the browser acceptance on `testing6` ran on 2026-11-16. Executor choices per task (each task's CLI, model and effort, saved and used by Start), the Codex protocol check and global external connections (one token over the projects a person selects) are on `main` (PR #71, `0e281585`); executor choices were accepted in the browser on 2026-11-18 (B-159). The local delivery program is complete. The task contract is checked against the code (PR #73, `7b7abec`): a task may not modify, delete or create a file the project's listing contradicts, and a task's promised symbols are checked by its language server after its report and before it is marked done; the code record's slice 2 (the project's state, its diagrams and `code_where`, with the record sent to the Planner) is on `main` (PR #75, `4d69977d`). Its slice 3, code no plan wrote, moved to importing an existing
codebase, the last feature ([§23.1](specs/2026-10-08-guided-planning-design.md); Mohammed, 2026-11-25). Codex's commit recovery (a denied Git write is approved and retried, a held lock is told apart from it) is on `main` in the same PR; its live acceptance closed on 2026-11-23 (B-196): a person cannot reject a Codex Git approval, since Codex's own reviewer answers it. Project rechecks from the plan page, screens that follow the stream instead of polling, and the backend review fixes are on `main` (PR #76, `e7b9332`); the last five of those fixes (B-244 to B-248) and the removal of the suspended name index are on `main` in PR #79 (`6680cfd8`). Delivery links between a plan, its tasks and its roadmap outcome (§18.3), and named external connections with an editable project scope, are on `main` (PR #78, `261c1abe`); the outcome's acceptance is not built (§18.3 OPEN). The critic is replaced by the Planner's judgment ([executors design §5.1](../backend/specs/2026-11-08-executors-design.md#51-the-planner-judges-mohammed-2026-11-11)). External agents work like the Planner, and the guided MCP tools, are on `main` (PR #80, `ec50f66f`); the external agents' live acceptance (B-262) is open. External approvals are on `main` in PR #81 (`4345a65d`): an external agent approves its own proposals and decisions after asking the person, and the person can decline what waits; the "Waiting for you" queue is in the web. The live acceptance ran on 2026-12-06 (B-281).

## Shared foundations

The first release establishes §18's element identity, free organization,
roadmap references, immutable agreed contract versions, explicit participant
adoption and work-state separation. Later stages reuse those identities.
The roadmap does not reproduce their decisions.

| Stage | Runnable result | Design owner / prerequisite |
|---|---|---|
| 1. Planning workspace (done) | Write a vision, create nested parts, attach existing plans, build a stage from outcomes and navigate its related work | §18; existing §16 plans |
| 2. Shared API agreements (done) | Link two plans' tasks to one API contract; propose a revision, inspect impact, approve it and track adoption | §18; Stage 1 |
| 3. Planner context | Start planning at an explicit part or stage with bounded, attributable context; inspect what was included | Extend §13's session owner and specify the planning context compiler after Stages 1–2 |
| 4. Executors and verification | Configure an executor and critic, run bounded tasks (independent ones together, [executors design](../backend/specs/2026-11-08-executors-design.md)), resolve a needed symbol and review actual results | §17 execution and §19 profiles/critic dispatch after review; Stages 2–3; adapter scope enforcement and person authority |
| 5. Executive manager and specialists | Investigate problems, direct repairs, dispatch selected specialists; configure extensions and additional tested provider connections | §19 profiles/extensions plus a later manager authority owner; Stage 4 evidence; separate runnable slices for manager, tools and providers |
| 6. Diagrams and views | Explore structured schema or screen design and regroup the same elements by architecture or domain | A later owner spec using Stage 1 identities; specialized diagrams are not an execution prerequisite |
| 7. Local operations and release | Start a configured local installation, inspect health, back up and recover data, upgrade safely and understand compatibility limits | Extend configuration/process owners and specify local lifecycle after execution evidence exists |
| 8. Safe concurrency | Concurrency in one folder ships at Stage 4; this stage keeps separate workspaces: reconcile their results and preserve verification provenance | Later execution/workspace owner; serial execution and recovery from Stages 4–5 first |
| 9. Teams and company server | Share Roadmaps and approved contracts through a server owner, with bounded local workers | §1.7 deployment/sync and §24.6 external authority; detailed tenant/store/worker design and complete local release first |

Each stage ends with a Windows browser trial and a dated evidence record.
Readiness is measured on the running product, separately from automated tests.

**Local-first completion (2026-10-04):** deliver the complete local journey
through Stage 7, then proven local concurrency and the company direction.
The goal is not reduced to the first shared-contract release. Local planning,
contracts, execution, verification, manager decisions, diagrams and operational
recovery all belong to its acceptance inventory. Remote accounts or deployment
are not prerequisites for beginning these local stages.

**2026-10-03 refinement:** the core value is reusable understanding followed
by focused execution. Prove that loop before specialized visual editors.
Stage 1 retains simple map/navigation views. Preparation and coordination cost
count toward success. The person configures many roles but runs only tasks
that are ready and safe together; no large simultaneous swarm is required. The dated
research record (`docs/evidence/2026-10-03-focused-agent-orchestration.md` at `0187365`)
separates external reports and inspected code from unmeasured expectations.

## First release: the smallest complete contract-change journey

Deliver the minimal Stage 1 foundation followed by Stage 2. Do not implement
every future view or executor component in these PRs.

1. A person creates Backend and Frontend parts, with another level below one
   of them, without a mandatory template.
2. A roadmap outcome, "A user can log in", references both parts and their
   existing plans.
3. A project API contract contains a login operation. The person agrees v1.
4. Each plan's Draft binds its relevant task to that operation and exact v1,
   as provider or consumer; the person can approve the plans.
5. Frontend proposes v2 with a reason. The review shows what changed and
   the registered affected tasks and plan states.
6. The person agrees v2. Both old plan versions still refer to v1.
7. Continuing an affected plan creates a new Draft; adopting v2 is explicit.
   The person sees which participant still uses v1.
8. Restarting the daemon preserves the hierarchy, agreements, bindings and
   review history. Existing conversations and plans remain readable.

The first release's Planner may read and propose through project-scoped tools.
It does not yet get the automatic context compiler or task execution.

## Where §16 1b fits

§16.7's task-to-task links remain a separate feature. Their targets follow
the other plan's latest version. §18's agreement bindings name an exact
contract version. The two relations must not be conflated.

Deliver the remaining §16 1b work as a separately scoped plan/PR in Stage 2,
with §16 owning its checks and graph. Stage 2 delivery starts with that PR,
then delivers shared API agreements in their own scope. §16.9 owns the
migration sequence: Stage 1 uses 0013–0015, 1b ships 0016, and agreements start
at 0017. This orders schema delivery; the two relation kinds retain their
independent semantics. Amend §16.9 in place if unshipped numbering changes.
Never create unused schema merely to reserve a number.

## Stage exits

- **1:** identity survives rename/reparent; containment rejects cycles; old
  plans can be attached without rewriting Frozen content; one outcome can
  reference several parts; reload and restart retain the result.
- **2:** agreement and plan versions remain immutable; proposal/approval
  does not silently migrate consumers; stale impact review cannot be accepted;
  an archived plan remains readable and its bindings remain visible.
- **3:** browsing leaves planning scope fixed; the context manifest names its
  sources and revisions; a changed ancestor invalidates a reused summary;
  a too-large packet is refused or explicitly narrowed. Compare actual token
  use for a focused case and a whole-project case.
- **4:** write boundaries are enforced before a run; a wrong-plan report
  cannot rewrite a Frozen plan; execution evidence and review remain distinct;
  stop/retry/crash paths are demonstrated for the selected adapter. Demonstrate
  a targeted lookup, an unresolved dependency escalation and rejection of a
  stale location. Compare equivalent accepted work with and without prepared
  context, including preparation, retries, review, time and human corrections.
  A Dashboard-selected critic reviews the attempt's actual result, and failed
  review reaches the person/Planner until the manager exists (§19.3).
- **5:** a proposed contract revision does not indiscriminately stop work;
  affected runs have an explicit decision, reason and authority; escalation
  and recovery are demonstrated with a real executor. Show one local repair
  resolved by the manager, one plan-level issue resolved through the Planner,
  and one reserved decision reaching the person. Budget exhaustion stops the
  repair loop; restart neither loses a decision nor duplicates a dispatch.
  Demonstrate a selected researcher/library-reviewer profile, one plugin and
  one MCP connection enabled for a role, and one additional tested provider
  connection without mixing profile configuration or leaking credentials (§19).
- **6:** the diagram and detail editor describe one design; the same element
  keeps its identity in different views; intended design and observed code or
  schema are distinguishable. No inferred match is presented as proof.
- **7:** explicit data/config locations survive restart; an online backup is
  recoverable; migrations preserve existing user records; interrupted upgrades
  fail visibly; the local installation can be started and stopped by the person.
  Observed model/tool usage and unmeasured values remain distinguishable. The
  Web formatter gate and Rust overflow gate reject actual formatting drift.
- **8:** independent work runs in isolated workspaces. Overlapping writes,
  read/write dependencies and shared build state cannot silently corrupt an
  attempt. Integration has a new source/result digest and fresh checks; old
  verification never approves the combined result. Stop/crash/restart do not
  duplicate dispatch or lose a worktree's recoverable changes.
- **9:** tenant boundaries, actor authority and contract distribution are
  enforced end to end. A local client can continue approved work with explicit
  offline limits and reconcile after reconnect. PostgreSQL stays behind its
  persistence owner; SQLite remains a functional personal deployment. No
  company deployment is claimed from a local test.

## Work deliberately left for later designs

[§17.12](specs/2026-10-01-task-contracts-and-evidence-design.md#1712-production-operations-extension)
records the future AWS production-operations journey: observe, diagnose, propose,
authorize, act and verify. It builds on execution/verification and explicit remote
authority. Start with read-only observation, then a disposable-environment action;
it does not replace or block the complete local release and is not a hackathon gate.

The optional NYLRA integration has a separate delivery path in the
the shared cloud architecture (§14, delivery order) in the separate `shadows-backend` repository.
It does not block or replace Stages 3–8. §1.7 now owns the personal/team and
synchronization decision; Stage 9 still requires its detailed implementation
design and evidence. No cloud capability is delivered by that decision.

Parallel writes, team accounts, a company server and remote execution remain
in the full vision and need their own scope and proof at Stages 8–9. §19 introduces a staged path for profiles, extensions
and additional provider connections; it promises no universal CLI/model
compatibility. These capabilities do not exist merely because Stage 1 allows
arbitrary project structure.

The manager's enforceable authority policy, agreement deprecation, automated compatibility
classification and specialized diagrams are decided in their stage owners,
not in a detailed task list written prematurely here.

## Completion audit

For each stage, retain the owner spec, implementation commits, contract/API
checks, full automated gate, rendered UI trial and restart/recovery evidence.
Draft specifications, generated interfaces, passing unit tests and an agent's
claim do not establish an entire stage. An incomplete, unsupported or
unmeasured capability stays visible until its acceptance path is proven.
