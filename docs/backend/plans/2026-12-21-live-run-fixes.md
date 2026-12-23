# Fixes from the Nabd live run: Plan

Status: §1 and §2 are **on `main`** in PR #86 (`a8b8610`) and no longer hold open tasks; their full text is in Git at
`6830196`. In §3, L2 is **on `main`** in PR #87 (`e94efa9`). L4 is **on `main`** in PR #88 (`7c3ad7c6`).
L1's plan is approved and its tasks are in stages. L3 was **decided** by Mohammed on 2026-12-21 and is **not built**: each Large fix needs its own plan, approved by Mohammed, before it enters
`docs/backend/stages.md`. This file stays until L1, L3 and L5 are built or replanned.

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

## 1 and 2 · Shipped in PR #86 (`a8b8610`)

Built, and removed from the stages files (their Shipped table row names this merge). The full text of each task (owner, interfaces, tests, live check) is in Git at `6830196`.

- Small fixes: S1 a failed language server stops retrying after 3 starts and names its command (`0ed156b`); S2 install lines for macOS and Linux (`ce4be45`); S4 the designer's empty conversation names the designer (`ad2d7a5`). S3 moved to L3: the inventory tests assert that `.py` and `.php` have no language, so the four-language table is a recorded decision, not an oversight.
- Medium fixes: B-310 change notes ignore identical rewrites; B-311 done marks carry over to a new plan version; B-312 Decline on the Planner's cards (F-193), with the Planner's `withdraw` tool and F5 moved to L2; B-313 the designer receives the project's decisions and approved mockups; B-314 an external agent links its plan to a roadmap outcome (F-194 for the web); B-315 a recheck runs each distinct check command once.

---

## 3 · Large fixes (decided by Mohammed 2026-12-21; each gets its own plan before stages)

### L1 · Wake the Planner less (F2, F9, F15, F29, F32, F46)

Its plan is approved (2026-12-23) and decides where it differs from this text: [L1](2026-12-23-l1-wake-the-planner-less.md).

The Opus Planner thread was about 92% of the run's cache-read tokens (28.0M of 30.4M). Its
context reached 365k and was compacted mid-plan. Each wake re-reads the thread.

**Proposed:**
1. An approval or acceptance on a Planner card queues a short fact for the next wake ("B5–B7
   approved; map approved") instead of needing a typed message (`Turns`).
2. Notices that arrive while a Planner turn runs, or within a short window of each other, wake
   it once (`Turns`, with `Runs` notices).
3. `vision_propose` takes a list, so one field's cards are one call (`Design`, MCP).
4. The plan page's spend line adds the Planner's wakes and cache-read tokens for that plan.
5. **Continue after a usage limit** (F46; added by Mohammed on 2026-12-21). When the provider's limit
   cut a turn, the conversation and the task it cut show a "Continue" button, enabled once the
   limit has reset. One press resumes the work: the Planner's turn, or a new attempt at the task,
   which gets its saved files back (L4). Shadows never resumes by itself, because that spends the
   person's limit without asking.
   - **A state of its own: "Waiting for the limit to reset"**, with the time, instead of "Failed".
     It is shown on the conversation, the task and the plan.
   - **The reset time is already stored.** `Harness::latest_limits` keeps each CLI's five-hour and
     seven-day windows with `resets_at` (`harness_limit`), as the CLI reports them. The live run
     read it only from the provider's message.
   - **A limit stops everything on that account**, not one task. Executors on the same CLI wait
     together, so the page says it once. A task can go on by choosing an executor on another
     provider.
   - **The cases** (Codex's review, 2026-12-21):

     | Case | What Shadows does |
     |---|---|
     | The limit cuts a turn that was changing files | L4 saves them; the task waits |
     | Another provider's executors | They go on |
     | The limit has reset | "Continue" is enabled; nothing starts by itself |
     | The reset time is unknown | The state says so, and "Continue" stays enabled |
     | Shadows is closed while a task waits | The waiting state is there after the restart |

   - **The limit is stored for each CLI, not for each account** (`harness_limit` is keyed by
     `harness_kind`). Two accounts on one CLI would overwrite each other. L1's plan says whether it
     adds the account or names this as its limit.
   - Resuming by itself, as a setting the person switches on, is a later idea and not in L1.
   - **For L1's plan to settle:** how a turn cut by the limit is told from any other failure (by a
     code from the CLI, not by reading its message), whether the window is always reported when the
     limit is hit.

**Decided (2026-12-21):** as proposed, with item 5 added the same day. An approval does not wake the Planner by itself; it
rides the next wake. The person can still wake it now from the card. **Done when:** the same Setup + Accounts brief costs at least 40% fewer Planner
cache-read tokens, with the same corrections found.

### L2 · What "Waiting for you" lists (F18, F52) · built in PR #87 (`e94efa9`)

`Design::waiting` lists only external agents' proposals (`grant_id` set), so the page said
"Nothing is waiting for you" while the Planner's D1, D2 and B8 waited. **Decision needed:** list
the Planner's pending cards and decisions too (grouped by thread, linking back to the card), or
rename the page to what it is.

**Decided (2026-12-21) and built (PR #87, `e94efa9`):** list them ([its plan](2026-12-21-l2-waiting-for-you.md), kept
for F-196 and the live checks it still lists). The page shows everything waiting on the person, the
Planner's pending cards and decisions included. It also took what B-312 left: a Planner tool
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

**Decided (2026-12-21):** (b), with the Stop confirmation. Its plan `docs/backend/plans/2026-12-21-l4-save-a-stopped-attempt.md`
at `7c3ad7c6` is on `main` (B-321 to B-326, F-200, F-201), including the file list per attempt.

### L5 · One map of the project, from its goals to its files (Mohammed, 2026-12-21)

The State page is a list of counts. Mohammed asked for one drawing that joins the vision, the plans,
the tasks, their files and their executors. [Its plan](2026-12-21-l5-project-map.md) is a draft. It
comes after L4, whose list of an attempt's files it reads.

### Order (Mohammed, 2026-12-21)

L4 → L1 → L5's slice 1 → L3 → L5's slice 2. After them, L6: what a change to a file affects. It is an
idea in [the future list](../../core/future.md) and has no plan.

### Web defects to schedule with these

- Some assistant lines render twice (F3, F23, F29): **open**, F-196 in the L2 plan; not reproduced.
- Mockup labels "Screen E6 · r2" vs "Approve revision 1" (F26): done in PR #87 (F-197).
- The preview's state bar covers the form at 1440×900 (F25): done in PR #87 (B-320, F-198); its live check is not run.
- The designer has no model picker and inherits the last one (F24): done in PR #87 (F-199).
- Installing the designer agent leaves `.claude/` untracked in the project (F35): done in PR #87 (B-319).

## What the run showed works (keep)

- The Planner's judgment: it caught every real problem the executors left (F13, F16, F45).
- LSP on Go (F27). The design cycle and mockup pinning into acceptance (F28).
- Restart and limit recovery (F7, F34), the external-agent loop (F57), and the recheck (F50).
- Sonnet 5.5 at low effort was enough for all 24 tasks; none was raised to medium.
