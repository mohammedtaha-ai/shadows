# Fixes from the Nabd live run: Plan

Status: **draft**, for Mohammed's review. Only the small fixes (§1) are being built now, each as
its own commit with its tests. That is CLAUDE.md's "small" size, which needs no plan. Every task
in §2 and §3 waits for approval before it enters `docs/backend/stages.md` or
`docs/frontend/stages.md`.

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

### S3 · Index every catalog language, not four (F11, F14, F21)

- **Owner:** `Codebase` (`crates/codebase/src/scan.rs`, `LANGUAGES`).
- **Problem:** `language_for` knows rust, typescript, tsx and javascript only, so a Go project
  indexed 5 of its 20 source files and `/code/files` showed `language: null` for every `.go`
  file, even though gopls served them.
- **Change:** `language_for` answers from the language-server catalog's extensions (its
  `extensions` map gives each extension a language id), so every language Shadows can run a
  server for is indexed. The existing four keep their names: `rust`, `typescript`, `tsx`,
  `javascript`.
- **Tests:** `language_for("a/b.go") == Some("go")`, `.py` → `python`; a scan of a folder with
  Go and TS files lists both; the four existing names don't change.
- **Contract:** the `language_for` and `keeps` lines in `crates/codebase/contract.yaml`.
- **Spec:** the language servers design's inventory paragraph.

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
- **Interfaces:**
  - `ActiveHold` stores a content digest (SHA-256, the same 1 MiB cap as the scan) of each path
    on its first sight. `changed()` drops a path whose digest is unchanged at turn end.
  - `Runs` opens its check runs under a `Codebase` "check hold" (`Codebase::hold_for_check`), and
    `ActiveHold::changed()` drops paths written only while a check hold was open.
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
- **Interfaces:**
  - When a version is approved, `Runs::carry_marks_in(&mut Tx, workflow, from, to)` copies the
    done mark of every task whose content digest is equal in both versions (`Plans` gives the
    digest it already uses for "changed"). The copy's reason is `carried from v{from}`, and its
    checks are the last ones that passed.
  - Called from the same transaction as the approval (`Plans` approves; it calls `Runs` through
    the `*_in` method).
- **Tests:** v2 with T1–T7 unchanged and a new T8 → 7/8 done after approval; a changed T3 → not
  done; a v1 task not done → not done; a carried mark appears in the next recheck.
- **Contracts and spec:** `core-runs` (`carry_marks_in`), `core-plans` (approval calls it); the
  executors design's "done marks" paragraph.

### B-312 · Decline and withdraw a Planner card; approvals name who approved (F52–F54, F5)

- **Owner:** `Design` (`crates/core-design/src/`: vision, map and roadmap proposals; decisions).
- **Problem:** a Planner card has only *Approve*. Neither the person nor the Planner can decline
  or withdraw one; the only undo is a removal card. The approval record doesn't name the approver.
- **Interfaces:**
  - `Design::decline_proposal(by: Person, id)` and `Design::withdraw_proposal(by: Proposer, id)`
    for vision, map and roadmap proposals, and the same for decisions. The proposal's status
    becomes `Declined` or `Withdrawn`, as external proposals already record.
  - Every approval and acceptance records `approved_by` (the person, or a grant).
  - MCP: `vision_withdraw`, `map_withdraw`, `roadmap_withdraw`, `decision_withdraw` for the
    proposer. HTTP: `POST /api/projects/{id}/proposals/{proposal}/decline`.
- **Web (F-193):** a *Decline* button beside *Approve* on every Planner card and decision card; a
  declined card shows "Declined by you".
- **Tests:** a declined card can't be approved; a withdrawn card disappears from pending; the
  Planner's next workspace read shows the decline; `approved_by` is set.
- **Map outdated (F5), same task:** a pending map proposal is marked outdated only when the
  approved vision change touches a goal the map serves.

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
- **Interfaces:**
  - `conversation_roles` returns the offer's real reason ("The plan changed after this offer.
    Ask the Planner for a fresh offer.") with recovery `planner`. The Planner's thread gets a
    Shadows notice that its offer went stale.
  - `design_screen_context` adds the project's accepted decisions (id, title, text) and the list
    of approved mockups for other screens.
  - `Design::mockup_get(grant, screen, revision)`: read-only, any approved mockup in the
    designer's project.
- **Tests:** a plan edit after an offer gives the stale reason and one Planner notice; the
  context includes an accepted decision; the designer reads an approved mockup of a screen
  outside its offer, and can't save one.

### B-314 · An external agent links its plan to a roadmap outcome (F56)

- **Owners:** `Plans` (`plan_edit`), `Design` (outcome links, §18.3), `shadows-mcp`.
- **Problem:** an external agent's plan can't be approved until it serves a roadmap outcome, and
  the agent has no tool to link one (`plan_edit` has no outcome op; `draft_start` sets outcomes
  only at creation). The person had to open Workspace › Roadmap, tick the plan under an
  outcome, and save. `workspace_get` gave the agent no stage and no plan list.
- **Interfaces:**
  - `plan_edit` op `outcomes: [OutcomeId]` on a draft, by its author (Planner or external).
  - `workspace_get` adds `stage` and `plans` (id, title, latest version and state).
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

## 3 · Large fixes (decisions for Mohammed, then a plan each)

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

**Decision needed:** whether an approval should wake the Planner by itself, or only ride the
next wake. **Done when:** the same Setup + Accounts brief costs at least 40% fewer Planner
cache-read tokens, with the same corrections found.

### L2 · What "Waiting for you" lists (F18, F52)

`Design::waiting` lists only external agents' proposals (`grant_id` set), so the page said
"Nothing is waiting for you" while the Planner's D1, D2 and B8 waited. **Decision needed:** list
the Planner's pending cards and decisions too (grouped by thread, linking back to the card), or
rename the page to what it is.

### L3 · Language servers as manifests that adapt to the project (F6, F14; Mohammed, 2026-12-21)

A server is a manifest, not code. A manifest carries:
- its extensions;
- detection (project-local first: `node_modules/.bin`, the `typescript` version in
  `package.json`, the `go.mod` toolchain, `rust-toolchain`; then PATH);
- a version probe, and the command per version (`tsc --lsp --stdio` for TypeScript ≥ 7,
  `typescript-language-server --stdio` with the project's `tsserver` below 7);
- install hints per OS, and a health check.

`codebase` and `shadows-lsp` keep process management, requests, backoff and reporting. The same
manifest tells the index which extensions are which language (S3 becomes data). A manifest the
person adds needs their approval once, like a native extension. Amends
`docs/backend/specs/2026-11-13-language-servers-design.md`.

### L4 · Executors share one working tree (F43, F44, F46)

A stopped T5, and later a limit-cut T7, left uncommitted files in the project folder, and other
tasks' checks then read "inconclusive". **Options:**
- (a) a git worktree per attempt, merged on commit;
- (b) on stop or cut, the attempt's files are stashed under its id and restored when it
  restarts.

(b) fits what we saw and is smaller. (a) also allows truly parallel work. Either way, Stop
asks for confirmation and says what happens to the files.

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
