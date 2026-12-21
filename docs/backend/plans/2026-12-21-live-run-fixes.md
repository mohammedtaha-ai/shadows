# Fixes from the Nabd live run: Plan

Status: §2 (B-310 to B-315, F-193, F-194) **approved** by Mohammed on 2026-12-21; its tasks are
in `docs/backend/stages.md` and `docs/frontend/stages.md`. §1's small fixes are built (S1
`0ed156b`, S2 `ce4be45`, S4 `ad2d7a5`; S3 moved to L3). §3 waits for Mohammed's decisions.

**Source:** [the Nabd live run findings](../../evidence/2026-12-21-nabd-live-run.md),
2026-12-19 → 21, items 1–58. Each task cites the findings it answers as `(F12)`.

**Goal:** Shadows wakes the Planner only when something changed for it, never re-asks about a
write that changed nothing, keeps progress across plan versions, lets the person say no, hands
the designer what the project already decided, runs every project's language servers and
index, and lets an external agent finish its own plan.

## Global constraints

- Start at `crates/shadows-core/src/app.rs`. The owners named below are from its table. No new
  service and no second way in. A task that finds no owner stops and reports.
- A new operation is one method on one service, with its line in that service's
  `contract.yaml` in the same commit. HTTP and MCP call the same method.
- Each task updates the contracts of the crates it touches, and `docs/codebase/README.md` (or
  the web code map) for any file it adds.
- Served type changes regenerate `api/openapi.json` (`UPDATE_OPENAPI=1 cargo test -p shadows --test openapi`) and `web/src/api/schema.d.ts` (`npm run gen:api`).
- Per-task checks: `cargo test -p <crate>` for each crate touched; web tasks run their tests,
  `npm run typecheck`, `npm run lint`, `npx vitest run src/codemap.test.ts src/architecture`. The
  full gate runs once before the PR.
- "Run it before you document it": every behaviour task ends with a live check on a project
  through `shadows serve` and the web, as in the evidence.

---

## 1 · Small fixes (built now, one commit each)

### S1 · A failed language server stops retrying, and says why (F6, F12)

- **Owner:** `Codebase` (`crates/codebase/src/watch.rs`).
- **Problem:** `sync_servers(retry: true)` restarts every `Failed` server on each scan that finds
  changes. `tsc --lsp --stdio` under TypeScript 6 exited at once and was restarted 9 times in
  50 s while executors wrote files. Its error went to stdout, so the state read
  `Failed { error: None }` and the log said only "the language server exited".
- **Change:**
  - The worker counts consecutive failed starts per server. After 3 it stops retrying on
    scans. It retries again only when the server's switch is turned on again, or Settings
    asks for a retry (`ServerState::Failed` keeps its error).
  - When a start ends with no error line, the error names the command that exited
    (`` `tsc --lsp --stdio` exited at start without a message ``), so Settings › Code shows
    something the person can act on.
- **Tests (`crates/codebase/tests`):** a server whose command exits at once is started at most
  3 times across 5 change scans; its `Failed` error names its command.
- **Contract:** the `sync_servers` / `server_started` lines in `crates/codebase/contract.yaml`.

### S2 · Install hints for Linux and macOS (F6)

- **Owner:** `Codebase` (`crates/codebase/src/lsp/catalog.json`).
- **Change:** fill `install.linux` and `install.macos` where the Windows line has a
  cross-platform equivalent: `go install golang.org/x/tools/gopls@latest`,
  `npm install -g typescript`, `rustup component add rust-analyzer`, `npm install -g pyright`,
  and so on. Leave `null` where none exists.
- **Tests:** the catalog test asserts every entry with a Windows `npm`, `go install` or
  `rustup` line also has Linux and macOS lines.

### S3 · (moved to L3) Index every catalog language (F11, F14, F21)

Not a small fix after all. `crates/codebase/tests/inventory.rs` asserts on purpose that `.py`
and `.php` files have no language, so the four-language `LANGUAGES` table is a recorded
decision, not an oversight. The index feeds only the project status count and the inventory's
`language` label: `code_lsp` answered on Go in the run without it. The fix belongs to L3, where
a server's manifest names the extensions of its language.

### S4 · The designer's conversation names the designer (F22)

- **Owner:** web (`web/src/app/conversation/`).
- **Change:** a UI/UX designer thread's empty state and placeholder say "Ask the Designer…" and
  "Ask the Designer something about these screens." instead of the Planner's text.
- **Tests:** the conversation test for a `ui_ux` thread finds the designer's text.

---

## 2 · Medium fixes (one task each, waiting for approval)

### B-310 · Planner change notes ignore writes that changed nothing (F8, F10, F30)

- **Owners:** `Codebase` (`crates/codebase/src/active.rs`, `ActiveHold`), `Turns`
  (`crates/core-turns/src/changes.rs`, `check_changes`), `Runs` (check runs).
- **Problem:** `ActiveHold::changed()` returns every path the watcher *saw* during the Planner's
  turn. A regenerator that rewrites identical bytes (`npm run gen:api`), and Shadows' own
  re-check of a commit, both raised "You changed these project files without
  project_change_note", costing an Opus turn each time (×4 in the run).
- **Interfaces (as built):**
  - `Codebase::hold_comparing(project)`: `Turns` takes it for each Planner turn. It snapshots each
    file's content digest (SHA-256, ≤ 1 MiB, reused from the last snapshot when size and modified
    time match). `changed()` then drops a path whose digest is the same at the end.
  - `Runs` runs each check under `Codebase::hold_claiming(project, |_| true)`, kept 3 s past the
    check, so what a check writes never reaches the Planner's hold. The existing claim mechanism
    does this; no new `hold_for_check`.
- **Tests:** identical rewrite during a turn → no notice; a check run's write during a turn → no
  notice; a real edit → the notice as today; a file deleted and recreated with the same bytes →
  no notice.
- **Contracts:** `codebase` (`ActiveHold::changed`, `hold_for_check`), `core-turns`
  (`check_changes`), `core-runs` (check runs open a hold).
- **Live check:** run `npm run gen:api` with no change during a Planner turn; no Shadows notice
  follows.

### B-311 · Done marks carry over to a new plan version for unchanged tasks (F36, F49, F51)

- **Owners:** `Runs` (marks: `crates/core-runs/src/lib.rs` `mark_done`,
  `store/marks.rs`), reading task identity from `Plans`.
- **Problem:** marks are keyed by `(workflow, version, task)`. Approving v2 reset every v1 done
  task, even ones the plan page itself labels unchanged. The Planner re-marked them by hand
  (Accounts) or had to decide not to start them again (Staff).
- **Interfaces (as built):** the carry is read, not written. `Plans` approves versions and `Runs`
  only reads them, so approval can't call `Runs` without a dependency cycle.
  `RunsStore::carried_in(tx, plan)` gives each task with no mark of its own the done mark of its
  unchanged copy in the nearest earlier version, with the reason "carried from vN". `mark_in`
  (the task page, `done_in` and `needs`), `progress` and `plan_complete_in` all read it. A mark
  of the task's own overrides it.
- **Tests:** v2 with T1–T7 unchanged and a new T8 → 7/8 done after approval; a changed T3 → not
  done; a v1 task not done → not done; a carried mark appears in the next recheck.
- **Contracts and spec:** `core-runs` (`carry_marks_in`), `core-plans` (approval calls it); the
  executors design's "done marks" paragraph.

### B-312 · Decline and withdraw a Planner card; approvals name who approved (F52–F54, F5)

**As found when building (2026-12-21):** most of this already existed. `Design::decline_proposal`
declines any pending vision, map or roadmap proposal, and any decision, the Planner's included
(`POST …/vision-proposals|map-proposals|roadmap-proposals/{id}/decline`,
`…/decisions/{id}/decline`). Approvals already record their approver (`approved_agent`,
`approved_by`). What was missing was the button.
- **Built (F-193):** Decline beside Approve on the Planner's vision, map and roadmap cards
  (`useProposalApproval` with `declineProposal`), and beside Accept on its decision card.
- **Left, needs a decision:** a Planner `withdraw` tool. The person can decline instead, so is it
  needed? Also F5: keep a pending map proposal valid when an approved vision change touches no
  goal it serves. Both go with L2.

### B-313 · The designer receives the project's decisions and its approved mockups (F20, F23, F40, F41)

- **Owners:** `Turns` (`crates/core-turns/src/design_session.rs`, `design_targets.rs`), `Design`
  (`crates/core-design/src/mockups.rs`).
- **Problem:**
  - After the Planner edited the plan, the design offer's check failed with "Draft changed.
    Request a new offer", but the card showed "Ask the Planner for an eligible task or a fresh
    offer" and both designers stayed disabled.
  - The designer guessed rules that accepted decisions D2 and D3 had fixed.
  - It couldn't open approved mockups outside its offered screens: `mockup_targets_for` reads
    only the session's screens.
- **Interfaces (as built):**
  - `conversation_roles` gives a linked offer whose Draft moved on the reason "The plan changed
    after this offer. Ask the Planner for a fresh offer." There is no Planner notice: the card
    states the cause, and a read can't send one.
  - `design_screen_context` adds `decisions` (the newest accepted revision of each) and
    `approved_mockups` (the approved mockups of other screens).
  - Instead of a new `mockup_get`, the existing `mockup_list` and `mockup_file` let a designer read
    every approved mockup of the project. Unapproved drafts outside its offer stay hidden.
- **Tests:** a plan edit after an offer gives the stale reason and one Planner notice; the
  context includes an accepted decision; the designer reads an approved mockup of a screen
  outside its offer, and can't save one.

### B-314 · An external agent links its plan to a roadmap outcome (F56)

- **Owners:** `Plans` (`plan_edit`), `Design` (outcome links, §18.3), `shadows-mcp`.
- **Problem:** an external agent's plan can't be approved until it serves a roadmap outcome, and
  the agent has no tool to link one (`plan_edit` has no outcome op; `draft_start` sets outcomes
  only at creation). The person had to open Workspace › Roadmap, tick the plan under an
  outcome, and save. `workspace_get` gave the agent no stage and no plan list.
- **Interfaces (as built):**
  - `PlanOp::OutcomesLink { outcomes }` (`outcomes_link`) in `plan_edit`. It ties the draft to the
    roadmap outcomes it serves in the edit's own write; the content doesn't change. The approver
    still approves.
  - `workspace_get` stays `Design`'s: it can't read `Plans` (the dependency points the other
    way). The stage and plans are already in `project_state` and `workflow_list`, so its
    description now points there. The Planner's prompt lists `outcomes_link`.
- **Web (F-194):** the plan page's "Link a roadmap outcome" blocker opens an outcome picker on
  the plan page itself.
- **Tests:** an external draft with an outcome op passes approval checks; the person still
  approves; `workspace_get` lists the plans.

### B-315 · A recheck runs each distinct check command once (F48, F58)

- **Owner:** `Runs` (rechecks: `crates/core-runs/src/store/rechecks.rs`, the batch runner).
- **Problem:** the plan-complete recheck ran 59 rows with 22 distinct `(run, folder)` pairs: 25
  duplicate runs (`go vet ./...` ×8, `npm test` ×4…). Stateful suites ran back to back and
  tripped the project's own rate limit.
- **Interfaces:** a batch groups rows by `(run, folder, timeout)`, runs each group once, and
  writes the shared result to every row in the group (each row keeps its own task, check id
  and attempt). Contract rows (`run: []`) are unchanged.
- **Tests:** a batch whose 3 tasks share `go vet ./...` spawns it once and writes 3 rows with
  the same outcome; distinct folders still run separately.

---

## 3 · Large fixes (decided by Mohammed 2026-12-21; each gets its own plan before stages)

### L1 · Wake the Planner less (F2, F9, F15, F29, F32)

The Opus Planner thread was about 92% of the run's cache-read tokens (28.0M of 30.4M). Its
context reached 365k and was compacted mid-plan. Each wake re-reads the thread.

**Proposed:**
1. An approval or acceptance on a Planner card queues a short fact for the next wake ("B5–B7
   approved; map approved") instead of needing a typed message (`Turns`).
2. Notices that arrive while a Planner turn runs, or within a short window of each other, wake
   it once (`Turns`, with `Runs` notices).
3. `vision_propose` takes a list, so one field's cards are one call (`Design`, MCP).
4. The plan page's spend line adds the Planner's wakes and cache-read tokens for that plan.

**Decided (2026-12-21):** as proposed. An approval does not wake the Planner by itself; it
rides the next wake. The person can still wake it now from the card. **Done when:** the same Setup + Accounts brief costs at least 40% fewer Planner
cache-read tokens, with the same corrections found.

### L2 · What "Waiting for you" lists (F18, F52)

`Design::waiting` lists only external agents' proposals (`grant_id` set), so the page said
"Nothing is waiting for you" while the Planner's D1, D2 and B8 waited. **Decision needed:** list
the Planner's pending cards and decisions too (grouped by thread, linking back to the card), or
rename the page to what it is.

**Decided (2026-12-21):** list them. The page shows everything waiting on the person, the
Planner's pending cards and decisions included. It also takes what B-312 left: a Planner tool
to withdraw its own card, and F5 (a pending map proposal stays valid when an approved vision
change touches no goal it serves).

### L3 · Language servers as manifests that adapt to the project (F6, F14; Mohammed, 2026-12-21)

A server is a manifest, not code. A manifest carries:
- its extensions;
- detection (project-local first: `node_modules/.bin`, the `typescript` version in
  `package.json`, the `go.mod` toolchain, `rust-toolchain`; then PATH);
- a version probe, and the command per version (`tsc --lsp --stdio` for TypeScript ≥ 7,
  `typescript-language-server --stdio` with the project's `tsserver` below 7);
- install hints per OS, and a health check.

`codebase` and `shadows-lsp` keep process management, requests, backoff and reporting. The same
manifest tells the index which extensions are which language (S3 moves here: the inventory
tests that assert `.py` and `.php` have no language change with it). A manifest the
person adds needs their approval once, like a native extension. **Decided (2026-12-21):**
approved. Amends
`docs/backend/specs/2026-11-13-language-servers-design.md`.

### L4 · Executors share one working tree (F43, F44, F46)

A stopped T5, and later a limit-cut T7, left uncommitted files in the project folder, and other
tasks' checks then read "inconclusive". **Options:**
- (a) a git worktree per attempt, merged on commit;
- (b) on stop or cut, the attempt's files are stashed under its id and restored when it
  restarts.

(b) fits what we saw and is smaller. (a) also allows truly parallel work. Either way, Stop
asks for confirmation and says what happens to the files.

**Decided (2026-12-21):** (b), with the Stop confirmation.

### Web defects to schedule with these

- Some assistant lines render twice (F3, F23, F29).
- Mockup labels "Screen E6 · r2" vs "Approve revision 1" (F26).
- The preview's state bar covers the form at 1440×900 (F25).
- The designer has no model picker and inherits the last one (F24).
- Installing the designer agent leaves `.claude/` untracked in the project (F35).

## What the run showed works (keep)

- The Planner's judgment: it caught every real problem the executors left (F13, F16, F45).
- LSP on Go (F27). The design cycle and mockup pinning into acceptance (F28).
- Restart and limit recovery (F7, F34), the external-agent loop (F57), and the recheck (F50).
- Sonnet 5.5 at low effort was enough for all 24 tasks; none was raised to medium.
