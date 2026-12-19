# Shadows Performance Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep ordinary calls responsive with multiple tabs open, fetch only new transcript data during a turn, and keep the reader anchored while long replies stream.

**Architecture:** Core Events owns resumable subscriptions, Runs owns check output, Threads owns ordinal reads and Harness owns adapter eligibility. HTTP translates those operations. Each tab carries all its subscriptions on one multiplexed connection and keeps its own query cache, and the conversation uses one measured viewport for history and follow.

**Tech Stack:** Rust 1.94+, Tokio, axum, utoipa-axum, SQLx 0.9 and SQLite. Web uses React 19, Vite 8, TypeScript 6, @tanstack/react-query 5.103.2, openapi-fetch, Motion, Lucide, Vitest and happy-dom. P9 alone adds a web runtime dependency, `@tanstack/react-virtual@3.15.0` with `@tanstack/virtual-core@3.21.0` for layout infrastructure.

**Spec:** [Core API and replay](../../core/specs/2026-09-21-persistence-api-and-migrations-design.md), [harness](../../core/specs/2026-09-24-harness-controls-design.md), [visual direction](../specs/2026-11-01-visual-direction.md), [NYLRA](2026-12-16-nylra-activity-motion.md), [jump behavior](2026-12-16-jump-to-latest.md), and the proposed wire contracts in §4 below. Read these with the owner contracts named per task.

**Status:** Revised draft, 2026-12-16, amended after the controller's review against the code (deadline gaps, protocol versions, a per-tab stream instead of a shared worker, one contiguous history range, measurement on a real daemon). Supersedes the task breakdown at `960279bb`. Reviewed against the web integration through `e3d3ae64` (F-182). NYLRA has landed through the Studio integration. Rebase the task's line references on the integrated branch by symbol before execution. Preserve that work. **Approved by Mohammed, 2026-12-18.** Stages: P0 B-297, P1 B-298, P2a B-299, P2b B-300, P5a B-301, P5b B-302, P7 B-303 (`docs/backend/stages.md`); P3a F-183, P3b F-184, P6 F-185, P8a F-186, P8b F-187, P9a F-188, P9b F-189, P10 F-190 (`docs/frontend/stages.md`).

## Global Constraints

- “Every task in Core begins at `crates/shadows-core/src/app.rs`.” Follow its service and contract. Keep SQL inside the owning store and keep HTTP types out of Core.
- “One rule, one method, one owner.” Never duplicate turn status, permission settlement, executor eligibility, replay ordering or tool grouping rules.
- “Motion: bounded. A live activity indicator repeats only while its activity is true.” Reduced motion is respected. Use the current NYLRA component with its 33 px conversation mark and 1.25× rate.
- Ordinary server deadline 30 s, slow feedback 10 s, one eligible read retry after 2 s, no automatic mutation retries. A proposed 5 s client grace allows the server error body to arrive.
- Last 200 entries by default, hard maximum 200 per response. Keep tool groups continuous in presentation. Preserve the existing array route. Every cursor is scoped to one thread.
- Durable seq, thread ordinal and command ID are different identifiers. Never use one as another. Never infer a missing event from a gap in global seq.
- Every new wire contract carries a protocol version from [versions and releases](../../backend/plans/2026-12-16-versions-and-releases.md): `streams` 1 (P5) and `entry_pages` 1 (P7), announced by `GET /api/version` (its R3). A Core without `/api/version` is refused as older than the web (amended 2026-12-19). The web reads them from the generated client, never from a hand-typed number. R3 lands before P5 and P7.
- Existing Core origin and origin guard, explicit allowed origins, response redaction, tab-specific plan-show, read-only executor and deleted views, Stop, Queue, forks, approvals and reconnect behavior remain acceptance requirements.
- No second composition root, raw UI fetch, per-sidebar-row subscription, global browser history cache, extra build cache, provider execution in fixtures, real user text in evidence or edits to generated schemas by hand.

## Review Focus

1. A response is lost after Core applied a change. A second click must preserve intent without repeating the side effect (P2b, P3b).
2. A tab opens during a streamed answer, another closes, then Core restarts. Replay must not duplicate text or cross tabs (P5, P6).
3. An old card changes while the head advances by more than 200 rows. The cache must retain history, update that card and finish the streamed handoff exactly once (P7, P8).
4. A hash targets a folded tool amid a prepend, image resize and dock change. The target must open without jumping back to the bottom or stealing keyboard focus (P9).
5. A hidden tab, slow subscriber or running check must not exhaust the connection pool or leave unbounded queues, orphan adapters or timers (P1, P5, P6, P10).

---

## Execution index

| Commit units | Start here | The change is complete when |
|---|---|---|
| P0 | [Browser baseline](#p0--capture-reproducible-baseline) | Measurements survive comparison with the same fixtures |
| P1 | [Adapter preflight](#p1--reject-an-unowned-executor-before-adapter-work) | The rejected open never creates an adapter |
| P2a, P2b | [HTTP policy](#p2a--classify-route-deadlines-once) | Timeout responses preserve cleanup and long-running protocols |
| P3a, P3b | [Web recovery](#p3a--request-deadlines-cancellation-and-retry-classification) | Only eligible reads retry, uncertain writes recover safely |
| P5a, P5b | [Core delivery](#p5a--events-owns-multiplex-subscription-sets) | One connection carries independent resumable keys |
| P6 | [Multiplex transport](#p6--one-multiplexed-connection-per-tab) | Each tab opens one physical stream |
| P7 | [Entry API](#p7--add-bounded-ordinal-reads-without-changing-the-array-route) | Stable bounded pages and old clients coexist |
| P8a, P8b | [Incremental cache](#p8a--page-transport-and-a-race-safe-transcript-cache) | Fresh entries do not refetch history |
| P9a, P9b | [Viewport](#p9a--measure-logical-blocks-and-preserve-row-state) | Scroll, jumps, tools and approvals survive recycling |
| P10 | [Acceptance](#p10--compare-the-baseline-and-prove-recovery) | Reproducible comparisons and explicit live evidence |

## 1. Evidence and limits

- The original four-tab reproduction saw a projects GET wait over 8 s and recover after three tabs closed. HTTP/1.1 SSE can consume the browser's per-host connection budget. The current ThreadStream releases a hidden document after 30 s. Six tabs opened within that grace still hold six connections even if one is visible, and the multiplexed stream's control `PUT` then waits for a free connection. P6 therefore shortens the hidden-tab grace to 5 s (long enough to ride over switching windows, to be tuned by P0's measurements) and gives each tab one multiplexed connection; starvation then needs six tabs visible at once or opened within 5 s. The shared worker's late-join replay, leases and acknowledgements would cost far more and stays out unless measurement shows the need. The shared worker is dropped from this delivery. P0 must distinguish a short queue stall, background throttling and permanent starvation. Use actual network queue timing.
- The previous draft cited both 365 KB and 560 KB for 580 entries. These are unverified historical figures. In the review's read-only sample the visible Rasid list had 10 threads, maximum 273 entries (199,505 response bytes, 43 ms in one local call), the serialized last 200 occupied 127,310 bytes, and 27 operations occupied 21,171 bytes. Among 16 execution threads the maximum was 54. Reproduce 580 synthetically. No claim about browser render time follows from a daemon GET.
- The existing `refresh.ts` invalidates entries on live ThreadEntryAppended and Operation* events and reconciles at caught-up. Deltas alone do not request the whole thread. An isolated three-page invalidation with installed Query 5.103.2 refetched [0,1,2]. P8 separates range reads and reconciliation.
- Current `list_thread_entries` projects `design_target_resolution.status`. Old cards can change. `shownReply` also uses ordinals and a fetch timestamp. Loading old pages must never count as a fresh end-of-turn read.
- Keep the 31-practice audit in Git at `960279bb:docs/frontend/plans/2026-12-16-performance.md` §2. CDN, Redis, HTTP/2 certificates, WebSocket migration, unrelated asset conversions and dependency cleanup are outside this delivery. A later maintenance task can investigate cargo-machete and Knip with separate evidence.

## 2. File map and execution rules

All paths below are repository-relative. Expand these aliases literally in stage scopes and git paths.

| Alias | Path / responsibility |
|---|---|
| H | `crates/core-harness/src` session eligibility |
| E | `crates/core-events/src` durable replay and multiplex lifecycle |
| T | `crates/core-threads/src` entry reads |
| K | `crates/shadows-core/src` composition, exports and stable error codes |
| R | `crates/shadows-http/src` HTTP policy and typed transport |
| I | `crates/shadows/tests` public integration tests |
| W | `web/src` application root |
| A | `web/src/api` generated client, query keys, errors and cache |
| S | `web/src/stream` registry, fan-out and refresh |
| C | `web/src/app/conversation` chat, read-only history, board and scroll |
| B | `web/performance` isolated browser fixtures, runner and assertions |
| MAP-B / MAP-F | `docs/codebase/README.md` / `docs/frontend/codebase/README.md` |
| API / HAR / LOOK | the first three linked specs in the header, in order |

**Automatic scope expansion for every packet.** For H/E/T include its crate's `contract.yaml`. For R include `R/contract.yaml`. For A/S/C include the corresponding `contract.yaml`. Include MAP-B or MAP-F for new source files and changed responsibilities, including frontend module membership, public entries and test ownership. Shared UI files directly under `W/app` belong to MAP-F's shared list. Keep the existing architecture checks strict. Add no public shortcut to `A/transport`. A named test path without “create” exists at baseline. Each subtask below is a separate reviewable commit. A task inherits the dependencies and rules of its parent.

**How to use the code.** Snippets pin the tricky branches, call sites and assertions. They are excerpts scoped by the packet, with imports and surrounding declarations supplied by the named files. The explicit test cases and wire rules still apply. The plan itself is documentation, not compiled implementation.

**Check commands.** Run each RED command first with the new assertion. Expect a specific mismatch described in the step or the missing new symbol. Correct fixture/import failures. GREEN repeats exactly the RED command, then applies these gates before commit.

- **Rust** from root: `cargo fmt --all --check`, `cargo test -p shadows --test codemap` for mapped files, and the named integration tests. No workspace-wide gate per commit.
- **Wire** after the Rust tests: in PowerShell set `$env:UPDATE_OPENAPI='1'`, run `cargo test -p shadows --test openapi`, remove it with `Remove-Item Env:UPDATE_OPENAPI` in finally, then rerun the test without the variable. Inspect the intended diff in `api/openapi.json`. The dependent web packet starts with `npm --prefix web run gen:api` and includes `A/schema.d.ts`. Preserve the two ownership scopes. Serialize wire commits in order P2 → P5 → P7 so a generated diff never includes a concurrent contract change.
- **Web** from `web/`: `npm run typecheck`, `npm run lint`, `npm run build`, `npx vitest run src/codemap.test.ts src/architecture` plus focused tests. Keep test-only code out of production. Green means every process exits 0 and the named assertions ran.
- **Commit** from root: stage each expanded file explicitly via `git add -- <individual paths>`. Review `git diff --cached --check` and `git diff --cached --stat`. Use the exact subject at the end of the packet, followed by the repository's attribution trailer. Do not stage concurrent work, push or switch branches.

## 3. Scheduling

1. P0 captures the baseline before changes. P1 can then run independently. P2a → P2b → P3a → P3b deliver request behavior.
2. P5a → P5b → P6 give each tab one connection. P6 requires P5b, the generated types and versions R3/R4. The old routes remain usable throughout as `events` 1.
3. P7 → P8a → P8b → P9a → P9b deliver history. P8b also needs integrated NYLRA and the current tool row implementation. P6 and P8b both touch the refresh path, so land P6 first. Do not build the old scroll hook as a second implementation.
4. P10 compares the same fixture and browser settings. Owner-specific B/F IDs are allocated after approval. Keep evidence, automated checks, browser checks and real-provider acceptance distinct.

## 4. Cross-owner agreements to record after approval

Use `docs/shared/requests/TEMPLATE.md` and the [shared request process](../../shared/README.md). Draft these at status asked, obtain the owner's answer and acceptance, then build backend first. The following tables supply the fields and failure cases. Never pre-mark a request accepted.

| Request under docs/shared/requests | Producer → consumer | Exact decision |
|---|---|---|
| `2026-12-16-performance-deadlines.md` | P2 → P3 | ErrorCode REQUEST_TIMEOUT and operation-specific deadlines, exposed Retry-After, exceptions in P2a |
| `2026-12-16-performance-streams.md` | P5 → P6 | One connection-scoped subscription set, bounded replay and existing legacy endpoints |
| `2026-12-16-performance-pages.md` | P7 → P8 | New additive typed page and by-ID projections, cursor semantics, old array compatibility |

### Wire decisions

- Versions: `GET /api/version` lists `streams: [1]` and `entry_pages: [1]` once these land. The web uses the multiplexed stream only when `streams` shares a version with it, and otherwise keeps the per-key routes. It reads every conversation in pages, so a Core that shares no `entry_pages` version, or answers no `/api/version`, is refused with the plain "older than this window" message; there is no whole-array fallback (Mohammed, 2026-12-19: web and Core ship together). No capability is guessed from `openapi.json`.
- New stream handshake: `GET /api/streams` returns SSE. First event `ready` carries JSON `{version:1,connection_id:string}`. Core allocates a fresh random UUIDv4 per connection. Never accept a client-selected reusable handle. No connection id in a logged URL. All controls use `PUT /api/streams/subscriptions` with JSON `{connection_id, revision, subscriptions:[{kind,id,generation,after}]}`. Kinds are thread, project, recheck. For recheck after must equal 0. Revision and generation start at 1. Integers must be safe nonnegative JS integers. Keys are tuples, duplicate keys fail validation. PUT replaces the desired set atomically. A retry of identical revision and body returns the original `{revision}`, a stale revision or changed body at equal revision returns 409. This is connection-local desired state, no durable command or database row. Empty set releases all keys. Unknown/expired handle 404. Reject malformed or >64 keys with 400 before changing the set. Restrict control to the opening origin (including absent origin on both sides for trusted non-browser clients) through the existing guard. Keep handles out of logs.
- SSE event `frame` carries JSON `{kind,id,generation,event,data}` where data is the exact **string** previously given to EventSource listeners. Keep plain fatal messages, empty lagged payloads and serialized JSON distinct. `event` includes the existing names and a per-key `subscription-error` with a stable code string. A new generation is a new subscription. A retained generation ignores later cursor movement in control snapshots and continues uninterrupted. Drop queued stale-generation frames on both ends. One heartbeat event `ping` with data `{}` every 15 s, even when idle. Disconnect is never Stop.
- History: `GET /api/threads/{id}/entries/page` accepts optional `limit` (1–200, default 200) plus at most one exclusive `before`, exclusive `after` or inclusive target `around`. Response `EntryPage {items:ThreadEntry[], has_older:boolean, has_newer:boolean, head_ordinal:number|null}`, ascending ordinal. Empty history returns [] with false flags and null head. Missing around target 404. Invalid selectors/range 400. Additional `GET /api/threads/{id}/entries/{entry_id}` returns the projected ThreadEntry if it belongs to that thread, else 404. Static page path must win over the dynamic ID. Existing `GET /entries` remains a complete array. No change to operation history or other readers' response types.

## 5. Implementation packets

### P0 · Capture reproducible baseline

**Why:** The previous byte counts conflict, and an 8 s stall can finish before the hidden-tab grace expires. Separate browser queueing, server work and rendering before assigning a cause.

**Files:** Create `crates/shadows/examples/seed_performance.rs`, `B/.gitignore`, `B/package.json`, `B/package-lock.json`, `B/measure.mjs`, `B/measure.test.mjs`, `B/README.md`, `docs/evidence/2026-12-16-performance-baseline.md`. Modify `crates/fake-acp/src/prompts.rs` and `crates/fake-acp/contract.yaml` (amended 2026-12-18: fake-acp had no script that appends 100 entries).

**How:** measure the real product. Start `shadows serve` on a disposable data directory and port (never the person's database or daemon), and serve the built web with `vite preview`.

- **History** is seeded by `seed_performance`, a Rust example that builds `AppCore` on the disposable data directory and writes synthetic conversations of 19, 200, 580, 1,000 and 10,000 entries through the Threads service's own append method (markdown, a long code block, a folded run of 350 tool calls, an image, a pending permission). It goes through the real store and journal; it writes no SQL of its own and touches no other database. There is no public route that appends arbitrary entries, and none is added for this.
- **Live appends** (one burst of 100 and one sequence of 100 spaced appends during a turn) come from `fake-acp` scripted as the conversation's provider, through two new prompts in `prompts.rs`, modelled on `tool-activity`: `perf-burst-100` sends 100 tool calls back to back, each started and completed, and `perf-spaced-100` sends the same with 100 ms between them; each turn must append exactly 100 entries, checked through `GET /entries`. `shadows serve` points its Node path at the built `fake-acp` binary, as `crates/shadows-core/src/testing/acp.rs` does, because a real provider cannot repeat the same turn. This is a measurement tool, not a test: no new test runs on `fake-acp`. Drive Chrome with `playwright@1.64.1` (the desktop's version), one fresh context per case.

- [ ] Write `node:test` cases for the measured fixture (unique IDs, ascending ordinals, no real text, read back through `GET /entries`) and for cleanup (every child process and page closed in `finally`).
- [ ] RED from root: `node --test web/performance/measure.test.mjs` fails before the seed exists.
- [ ] Measure, five repetitions each, median and worst, timeouts kept as failures: entries bytes and requests per route; Chrome queue wait for a projects GET with 1, 4 and 6 visible windows, with 10 tabs opened within 2 s, and with hidden tabs after the grace; first visible entry; long tasks; DOM rows; JS heap after settling; bytes fetched during a 100-append turn.
- [ ] GREEN: run the matrix with `node web/performance/measure.mjs --phase baseline`. Write the numbers, commit SHA and commands to the evidence. A failed baseline is allowed, an incomplete one is not.
- [ ] Commit `git commit -m "Capture repeatable conversation and multi-tab performance baselines"`.

### P1 · Reject an unowned executor before adapter work

**Why:** The deferred setup branch starts an adapter before discovering that the attempt is gone. Checking only the final live count misses the wasted process.

**Files:** Modify `H/setup.rs`, `H/live.rs`, `H/sessions.rs`, `I/core_harness.rs`, `I/fixtures/app.rs`, HAR and H contract. Read `I/fixtures/app.rs`, `I/fixtures/plan.rs`, `H/sessions.rs`.

**Interfaces:** crate-visible `Setups::executor_for_open(&self, thread: &ThreadId, kind: ThreadKind)` returns `Result<Option<ExecutorSession>, String>`, using the exact cloned value type already stored in Setups.executors. Both callers use the same method. No new public service.

- [ ] Add `executor_open_without_attempt_spawns_nothing` through the public session route with an ended executor fixture. Assert `assert_eq!(body["code"], "HARNESS_START_FAILED")`, unchanged spawn count and live handles, and no new grant. Cover a legitimate executor attempt, ordinary planner, designer and cached session. A transient spawn followed by kill must fail the test. Add a per-Sessions test-support AtomicUsize directly before process::spawn in H/live.rs with a test-only accessor in H/sessions.rs, initialized at Sessions construction. Never count unrelated processes on the machine.
- [ ] RED: `cargo test -p shadows --test core_harness executor_open_without_attempt_spawns_nothing`. Observe the extra spawn on the adapter branch that defers setup.
- [ ] Extract the locked lookup and executor/None refusal from `Setups::for_opening`. Preserve the error string `an executor thread opens only for its attempt`. The lookup cannot call forget, issue a grant or start a process. In `Sessions::open_selected` after turn_context_in and check_context, before cached reuse, replacement, opening, CLI probing and spawn, invoke it and map with OpenError::Start. Re-check the same method at grant construction in for_opening to handle a withdrawn attempt. Keep the existing cleanup if that second check fails. Never move grant issuance before the process on all providers.
- [ ] GREEN: run `cargo test -p shadows --test core_harness --test harness_choices` and Rust gate. Both early and late setup paths must pass.
**Implementation reference**

```rust
// H/setup.rs — inside impl Setups. The executor value stays with its existing owner.
pub(crate) fn executor_for_open(
    &self, thread: &ThreadId, kind: ThreadKind,
) -> Result<Option<ExecutorSession>, String> {
    if matches!(kind, ThreadKind::Planning) { return Ok(None); }
    self.executors.lock().unwrap_or_else(|p| p.into_inner())
        .get(thread).cloned().map(Some)
        .ok_or_else(|| "an executor thread opens only for its attempt".into())
}
// H/live.rs — directly after self.check_context(&context).await?
self.setups.executor_for_open(thread, context.kind).map_err(OpenError::Start)?;
// H/setup.rs — in for_opening replace the previous lookup/match with
if let Some(executor) = self.executor_for_open(thread, kind)? {
    return self.for_executor(thread, project, executor, harness).await;
}
```

- [ ] Commit `git commit -m "Check executor ownership before acquiring a harness adapter"`.

### P2a · Classify route deadlines once

**Why:** The external hook can legally wait 540 s. One blanket limit breaks that contract. A generated classification prevents drift between handler and client as routes evolve.

**Files:** Create `R/deadline.rs`, `R/deadline_tests.rs`. Modify `R/lib.rs`, `R/openapi.rs`, `I/openapi.rs`, `K/error.rs`, `R/failure/mod.rs`, `R/failure/mapping_tests.rs`, API, MAP-B. Wire output `api/openapi.json`. Read `R/routes/mod.rs`, `R/routes/core.rs`, `R/routes/aylul.rs`, `R/external_wait.rs`, `R/native_extensions.rs`, `H/live.rs`, `crates/core-extensions/src/native_cli.rs`.

**Interfaces:** `Deadline::for_route(method: &Method, template: &str) -> Deadline`, `enum Deadline { Managed, Read(u64), Finish(u64) }` in seconds. Read permits cancellation of a side-effect-free future. Finish means work must retain its owner after an HTTP timeout. Managed defers to the named protocol. Add `ErrorCode::RequestTimeout`, `ErrorCode::RequestBusy`, `Failure::request_timeout() -> Self` and `Failure::request_busy() -> Self`.

- [ ] Write `all_deadline_exceptions_are_real_operations` walking generated OpenAPI operations. Assert `assert_eq!(policy(GET, "/api/projects"), Read(30))`, `assert_eq!(policy(POST, "/api/external/task-wait"), Managed)`, SSE and the table below. Here policy is the test alias for for_route. Reject an exception for a nonexistent method/path. Assert `REQUEST_TIMEOUT` serializes and the documented 504 response references ErrorBody.
- [ ] RED: `cargo test -p shadows-http --lib deadline` and `cargo test -p shadows --test openapi`. Expect missing policy/code.
- [ ] Implement this ordered table against axum MatchedPath, never user-provided substrings. Unknown/unmatched routes retain normal 404/405. Inspect the named handlers' sequential inner limits in this packet and lock the table in tests. Do not equate one process timeout with a whole request's cleanup time.

| Method and template | Server policy | Web deadline |
|---|---|---|
| GET /api/subscribe, /api/projects/{id}/events, /api/rechecks/{recheck}/output, P5 GET /api/streams once mounted | Managed | event lifecycle only |
| POST /api/external/task-wait | Managed, preserve default 300 s, ceiling 540 s and hook limit 600 s | outside web |
| /mcp | separate router outside middleware | outside web |
| GET /api/extensions/native/{cli} and /api/extensions/native/{cli}/items/{item} | Read(130) for the shared provider template, keep shorter inner CLI limits | 135 s |
| POST /api/extensions/native/{cli}/changes | Finish(100), preserve receipt even on timeout | 105 s |
| POST /api/extensions/native/{cli}/changes/{command_id}/reconcile | Finish(130) | 135 s |
| POST /api/threads/{id}/session and PUT /api/threads/{id}/session/{model,effort,mode} (three literal paths) | Finish(60), proposed two 20 s setup windows plus 20 s for probe/teardown | 65 s |
| POST /api/projects/{id}/code/refresh | Finish(130) | 135 s |
| POST /api/threads/{id}/turns, /api/threads/{id}/queue (added in B-299: it opens a session for images and starts the turn on an idle thread), /api/threads/{id}/queue/{qid}/send-now, /api/groups/{id}/messages | Finish(60): sending opens a closed session first (`core-turns` `open_for_images`) | 65 s |
| POST /api/projects/{id}/threads/{parent}/design-sessions | Finish(60): opens the designer's session | 65 s |
| POST /api/workflows/{workflow}/versions/{version}/tasks/{task}/attempts | Finish(60): opens the executor's session | 65 s |
| remaining GET /api operations | Read(30) except any side-effectful read uncovered by the cancellation test, which uses Finish(30) | 35 s |
| remaining POST/PUT/PATCH/DELETE /api operations | Finish(30) | 35 s |

- [ ] Before locking the table, list every handler that reaches `Sessions::open` or `open_for_images` (today: session open, the three session settings, sending, send-now, group messages, design sessions, attempts) and give each the session bound; a test fails when a new caller of either method has no row.
- [ ] Keep ordinary code status/list endpoints ordinary. A 120 s LSP wait on an MCP tool is no evidence that every code-related HTTP GET starts a server. Verify against `R/code.rs`. For native changes validate whether execution and verification can run sequentially past 100 s. A longer owner budget requires amending this table and its request before landing, never truncating owner cleanup.
- [ ] Export `x-shadows-timeout-ms` on each bounded OpenAPI operation from the same table with the **client** value. Expose Retry-After with cors.expose_headers. Add 504 ErrorBody to bounded operations and 503 ErrorBody (`REQUEST_BUSY`, P2b) to Finish operations. In Failure use HTTP 504, code REQUEST_TIMEOUT and text `The request timed out.` with no internal cause or payload exposed. Do not introduce a wildcard enum match to bypass exhaustive mappings.
- [ ] GREEN: repeat tests, Wire and Rust gates. Confirm no change to unbounded operation schemas except the shared ErrorCode enum.
**Implementation reference**

```rust
// R/deadline.rs — the tested return values, durations in seconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Deadline { Managed, Read(u64), Finish(u64) }
impl Deadline {
    fn client_ms(self) -> Option<u64> {
        match self {
            Self::Managed => None,
            Self::Read(s) | Self::Finish(s) => Some((s + 5) * 1000),
        }
    }
}
```

- [ ] Commit `git commit -m "Describe bounded HTTP requests and timeout failures in the API contract"`.

### P2b · Enforce timeouts without losing cleanup

**Why:** Abandoning the HTTP wait must not cancel a change halfway: a grant, a process or a write that started has to finish under its owner.

**Files:** Modify `R/deadline.rs`, `R/deadline_tests.rs`, `R/lib.rs`, `R/failure/mod.rs`, `crates/shadows/src/cli/mod.rs`, MAP-B. Create `I/request_deadlines.rs`. Read `R/guard.rs`, `R/external_wait.rs`.

**Interfaces:** `DeadlinePool` in deadline.rs: a cloneable handle to the two `Arc<Semaphore>` (32 for Finish work, 8 for Stop and permission answers) and an admission flag, with `new()`, `close_admission()` and `async drain(timeout: Duration) -> bool`. `crates/shadows/src/cli/mod.rs` builds one `DeadlinePool`, passes it to `shadows_http::router(state, mcp, pool.clone())`, and keeps the same clone for shutdown, so the middleware and the shutdown path share one state. `async fn enforce(State(pool): State<DeadlinePool>, request: Request<Body>, next: Next) -> Response` through `axum::middleware::from_fn_with_state(pool, enforce)`, with a private `run_with_deadline` that takes the policy, the future and an injectable test duration. Existing test callers of `router` pass `DeadlinePool::new()`.

- [ ] Write `timeout_has_cors_and_trace_status`, `external_wait_and_stream_survive_ordinary_bound`, `finish_work_completes_after_timeout`, `late_work_is_bounded_and_drained_on_shutdown` (100 simultaneous Finish requests leave at most 32 running, the rest are refused with 503 before starting, Stop still passes, shutdown waits for the permits). Assert 504 with the JSON code and the allowed-origin header, unchanged preflight and MCP, and that a Finish job past a 20 ms bound still reaches its end once, and a replayed command gives one durable result.
- [ ] RED: `cargo test -p shadows --test request_deadlines` and `cargo test -p shadows-http --lib deadline`.
- [ ] Apply to API routes after extractor normalization and **before** `.merge(mcp)`; guard, CORS and trace stay outside. Bound only the wait for response headers, never an SSE body.
- [ ] Read: `tokio::time::timeout` on the handler. Finish: move the request into `tokio::spawn` and time the wait on its handle; never abort the task at the cutoff, so the handler finishes as it would have. A panic maps to the existing safe 500. The request moves into the task whole, under the existing body limits; no body buffering.
- [ ] Bound the work that can outlive its response with a `tokio::sync::Semaphore` of 32 permits, taken **before** a Finish request starts (`try_acquire_owned`) and carried inside its task to its end, so 100 simultaneous requests can never leave more than 32 running. Without a permit the request is refused with 503 `REQUEST_BUSY` before it starts. Stop and permission answers take a separate semaphore of 8 and are never refused for the other's load. Each late task logs once when its response times out and once when it ends (route template and duration, never a body). On shutdown (`crates/shadows/src/cli/mod.rs`, which owns the shutdown sequence), close admission and wait up to 10 s for the permits to return before `serve` returns, logging any left; keep `core.shut_down` and the second Ctrl+C as they are.
- [ ] GREEN: repeat RED plus `cargo test -p shadows --test core_harness --test native_changes --test stream_frames` and the Rust gate.
- [ ] Commit `git commit -m "Bound API response waits while letting started changes finish"`.

### P3a · Request deadlines, cancellation and retry classification

**Why:** Query defaults alone miss explicit retryLost overrides and incorrectly treat a session-opening POST as a read. Classify the actual HTTP request, keep cancellation distinct and count retries once.

**Files:** Create `web/scripts/request-deadlines.mjs`, `A/transport/deadlines.generated.ts`, `A/transport/deadline.ts`, `A/transport/deadline.test.ts`, `A/error.test.ts`. Modify `web/package.json` gen:api script, `A/schema.d.ts`, `A/transport/index.ts`, `A/transport/error.test.ts`, `A/error.ts`, `W/app-root.tsx`, MAP-F. Read `A/sessions.ts`, `A/permissions.ts`, `A/native-extensions.ts`, `A/runs.ts`, `A/project-state.ts`, `A/conversation-roles.ts`, `A/code-record.ts`.

**Interfaces:** `deadlineFor(method:string, pathname:string): number | null`, `retryLost(failures:number,error:Error): boolean` (retain public name), `retryDelayMs(attempt:number,error:Error): number`. Extend Problem with `{kind:'timeout'}`. Add optional `method?: string` and `retryAfterMs?: number` metadata to ApiError. In the fetch wrapper, catch network or timeout errors with the originating method before openapi-fetch drops the Request context. Associate successful Response objects with method using a private WeakMap for subsequent HTTP errors. If a body parse times out with no method available, fail closed for retries. Keep its existing constructors compatible.

- [ ] Test `a read retries once at 2s`, `abort is silent and timeout is typed`, `a POST wrapped in useQuery never auto-retries`. Assert `expect(retryLost(0,get503)).toBe(true)`, `expect(retryLost(1,get503)).toBe(false)`, `expect(retryDelayMs(0,get503)).toBe(2000)`. Test 400/401/403/404/409/422, 429 with and without exposed Retry-After, caller signal already aborted, timeout while parsing a response, and client/server timeouts classified separately.
- [ ] RED in web: `npx vitest run src/api/transport src/api/error.test.ts src/api/sessions.test.ts`. Expect the typed timeout/eligible retry assertions to fail.
- [ ] Append the generator to the existing gen:api command. Read `../api/openapi.json`, emit sorted method/template/milliseconds tuples for bounded operations and explicit null for managed operations. Match literal segments before parameters by segment count and equality, use URL.pathname only, strip the configured daemon base path. Test complete parity with OpenAPI. P5/P7 regenerate both outputs. No duplicated hand-maintained exceptions.
- [ ] In the single createClient fetch wrapper combine the incoming Request signal and local deadline via AbortSignal.any and AbortSignal.timeout. Preserve caller cancellation and distinguish the winning reason. Keep the deadline through body parsing. Carry method and optional Retry-After across response parsing using response metadata and the error conversion boundary. Catch timeout DOMException before the current TypeError mapping. Never reclassify arbitrary thrown bugs or user cancellation as offline. Forward the Query signal in the new page reads.
- [ ] Set QueryClient query defaults to retryLost and retryDelayMs, mutation retry false. Only GET is eligible. Allow unreachable, timeout and 502/503/504 once after 2000 ms. For 429 parse integer seconds or an HTTP date, retry once at max(2 s, requested delay) only when valid and ≤30 s, otherwise leave manual Retry. Preserve explicit retry:false on session and permissions. Existing retryLost callers inherit the stricter policy. No retry loop in transport. Retain cached data during background failures.
- [ ] GREEN: repeat RED plus `npx vitest run src/api/code-record.test.ts src/api/project-state.test.ts src/api/native-extensions.test.ts` and Web gate. Assert retry timings with fake clocks and a production-configured client, since test-app defaults alone cannot prove application defaults.
**Implementation reference**

```ts
// A/error.ts — transport supplies method and retryAfterMs on ApiError.
export function retryLost(failures: number, error: Error): boolean {
  if (failures !== 0 || !(error instanceof ApiError) || error.method !== 'GET') return false
  const p = error.problem
  if (p.kind === 'unreachable' || p.kind === 'timeout') return true
  if (p.status === 429) return error.retryAfterMs != null && error.retryAfterMs <= 30_000
  return [502, 503, 504].includes(p.status)
}
export function retryDelayMs(_attempt: number, error: Error): number {
  return Math.max(2000, error instanceof ApiError ? error.retryAfterMs ?? 0 : 0)
}
// W/app-root.tsx
const queryClient = new QueryClient({defaultOptions: {
  queries: {retry: retryLost, retryDelay: retryDelayMs},
  mutations: {retry: false},
}})
```

- [ ] Commit `git commit -m "Use the API deadline contract and retry only transient read failures"`.

### P3b · Visible slow requests and safe recovery

**Why:** A timeout is evidence of a missing answer only. Keeping the original command and checking its receipt prevents a person from reapplying a successful change.

**Files:** Create `W/app/request-wait.tsx`, `W/app/request-wait.test.tsx`. Modify `W/app/page-pending.tsx`, `W/app/error-line.tsx`, `C/conversation.tsx`, `C/use-session-settings.ts`, `C/use-session-settings.test.tsx`, `C/use-send.ts`, `C/conversation.test.tsx`, `W/app/extensions/change-attempt.ts`, `W/app/extensions/change-review.tsx`, `W/app/extensions/change-review.test.tsx`, `W/app/extensions/contract.yaml`, MAP-F, LOOK. Read `A/command-id.ts`, `A/native-changes.ts`, `C/use-session.ts`, `C/permission-answer.tsx`.

**Interfaces:** `RequestWait({pending,requestKey}: {pending:boolean; requestKey:string})` and `ErrorLine({error,onRetry}: {error:Error; onRetry?:()=>void})`. A screen supplies a real refetch or a safe existing action. No generic mutation replay.

- [ ] Test `one waiting hint per request`: at 9999 ms absent, 10000 ms present once, settle/unmount/new key clears. Confirm initial load and session use the hint, background refresh retains the transcript. Test lost send → retry same ID, changed prompt → fresh ID, changed model → read current choices first, lost native change → receipt read first.
- [ ] RED: `npx vitest run src/app/request-wait.test.tsx src/app/conversation/use-session-settings.test.tsx src/app/extensions/change-review.test.tsx src/app/conversation/conversation.test.tsx`.
- [ ] Add a polite status `Still waiting…` beside existing pending content, visible until settlement including an automatic retry. Keep existing skeletons. ErrorLine gains an optional native Retry button, suppress while refetching. Attach to entries, operations and existing session retry, without duplicating controls. Show `The request timed out. Try again.` only for confirmed safe reads. PagePending measures router wait only. A 35 s budget applies per attempt, not to the total of two attempts.
- [ ] For an uncertain write show `The result is not confirmed. Checking its status…` while actually reconciling. Preserve pending Attempt through timeout, keep draft and files, reuse attemptFor only for identical input. New user intent creates a fresh ID. For effort/model, use current session choices before offering manual reapply. Use nativeReceipt(cli,id) and the existing explicit reconcile action for CLI changes. For unknown outcomes with no verification available say `Result unknown. Check the current state before retrying.` Do not provide a blind retry. Never auto-send a permission answer.
- [ ] GREEN: repeat RED plus `npx vitest run src/api/command-id.test.ts src/app/conversation/permission-card.test.tsx` and Web gate. Verify no duplicate alerts after navigation.
**Implementation reference**

```tsx
// W/app/request-wait.tsx — key the timer by the current pending operation.
export function RequestWait({pending,requestKey}: {pending:boolean; requestKey:string}) {
  const [shown, setShown] = useState<string | null>(null)
  useEffect(() => {
    setShown(null)
    if (!pending) return
    const id = setTimeout(() => setShown(requestKey), 10_000)
    return () => clearTimeout(id)
  }, [pending, requestKey])
  return pending && shown === requestKey ? <span role="status">Still waiting…</span> : null
}
```

- [ ] Commit `git commit -m "Show delayed request feedback and reconcile uncertain changes"`.

### P4 · Dropped

A `SharedWorker` holding streams for every tab (late-join replay ring, leases, acknowledgements, a copy of the reply-cut rule) is not built. (2026-12-18: P6's decision point showed six visible windows still starve; [one connection per browser](2026-12-18-one-stream-per-browser.md) proposes a worker that only routes, with Core replaying each view.) Hidden tabs already release their streams after 30 s, so one multiplexed connection per visible tab (P5, P6) is enough. The registry keeps sharing one stream per key inside a tab, as today.

### P5a · Events owns multiplex subscription sets

**Why:** Sharing the same thread still permits six different threads to exhaust HTTP/1.1 connections. Each logical source must keep its own replay cursor and cancellation even on one physical connection.

**Files:** Create `E/multiplex.rs`, `E/multiplex_tests.rs`. Modify `E/lib.rs`, `E/model.rs`, `E/error.rs`, `crates/core-events/Cargo.toml`, `Cargo.lock`, `K/app.rs`, `K/lib.rs`, MAP-B, API. Read `E/subscription.rs`, `crates/core-runs/contract.yaml`, `crates/core-runs/src/recheck_live.rs`. Add existing workspace uuid for connection handles and internal core-runs dependency for the first check subscriber. No new store or table.

**Interfaces:** Wire `runs.clone()` from the existing construction immediately before Events::new in AppCore. `Events::open_stream(self: &Arc<Self>, origin: Option<String>) -> StreamLease`, `Events::replace_stream(&self, origin: Option<&str>, connection_id: &str, revision: u64, desired: Vec<StreamTarget>) -> Result<u64, StreamControlError>`. StreamTarget carries the §4 typed key, generation and after. `StreamLease::next(&mut self) -> Option<StreamItem>` and `StreamLease::id(&self) -> &str`. StreamItem carries key, generation and a typed Delivery, RecheckOutput or per-key failure. No SSE names or JSON in service types.

- [ ] Tests `replays_per_key_before_live`, `replacement_is_atomic_and_idempotent`, `drops_old_generation_before_delivery`, `overflow_does_not_starve_another_key`, `disconnect_releases_watchers`. Assert revisions 1,1 equal succeed, 1 changed and older fail, missing/foreign handle fails, 65 keys reject with previous set unchanged. Use two different after values, same string ID across kinds, a commit during replay, an invalid project, a completed recheck and a hot thread.
- [ ] RED: `cargo test -p core-events --lib multiplex`.
- [ ] Keep an Events-owned map of connection IDs to origin, revision, canonical desired vector and watch sender. A lease holds a weak owner for Drop cleanup. Validate all targets before swapping the watch value. Sort by kind then ID for equality. No lock across await. Same generation retains its subscription, changed generation cancels that key before replacement. Reject cursor changes on retained generations unless normalized to their original start value.
- [ ] One child per key consumes existing Events::subscribe or subscribe_project. For rechecks call Runs::watch_recheck and preserve its initial output and End semantics. Acquire the source only once. Never create a second journal reader algorithm. Cancel on release by dropping/aborting the child, never cancel the underlying turn or check. Supervise tasks under the lease. A bad key returns per-key failure without tearing down peers.
- [ ] Use per-key bounded queues (64 items) and a bounded ready-key channel (64 keys). Wake once per nonempty key, dequeue one then requeue if still nonempty. Pause the reader at capacity. Preserve existing lagged notification for transient overflow. Watch receiver drop and shutdown alongside blocked sends. Guard against stale items after a rapid remove/re-add. No unbounded task per message.
- [ ] GREEN: rerun RED and `cargo test -p core-events`, Rust gate and `cargo tree -p core-events --depth 1`. Verify Runs → Events cycle is absent and no recheck SQL or new live registry escaped its owner.
**Implementation reference**

```rust
// E/model.rs — typed keys, no HTTP path or serde payload in the owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamKey { Thread(ThreadId), Project(ProjectId), Recheck(String) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamTarget {
    pub key: StreamKey,
    pub generation: u64,
    pub after: i64,
}
// E/multiplex.rs — under one map lock, after canonicalization and validation
if revision < current.revision ||
    (revision == current.revision && desired != current.desired) {
    return Err(StreamControlError::Conflict);
}
if revision == current.revision { return Ok(revision); }
// Watch replacement and tracked revision advance together before releasing lock.
```

- [ ] Commit `git commit -m "Multiplex existing subscriptions through Events with bounded delivery" -m "Reuse workspace UUID infrastructure and the Runs service for live check output."`.

### P5b · Serve and describe multiplex SSE

**Why:** Duplicating frame encoding would let old and new endpoints disagree on transient data. A single wire encoder keeps both clients compatible during rollout.

**Files:** Create `R/streams.rs`, `I/multiplex_streams.rs`. Modify `R/lib.rs`, `R/routes/core.rs`, `R/sse.rs`, `R/runs.rs`, `R/failure/mod.rs`, `R/deadline.rs`, `R/deadline_tests.rs`, `R/openapi.rs`, `I/openapi.rs`, MAP-B, API, `api/openapi.json`. Read `I/stream_frames.rs`, `I/project_events.rs`.

**Interfaces:** `streams::open` extracts State and Origin, returns SSE. `streams::replace` reads the control DTO and returns JSON revision. Use the existing handler visibility and utoipa pattern. Name the control body StreamSubscriptions and the acknowledgement StreamAck. Keep the requested connection handle private to its caller. Private `WireFrame {event: &'static str, data: String}` in sse.rs converts to legacy Event or the §4 frame envelope. Expose only within R.

- [ ] Tests `legacy_and_multiplex_decode_equally`, `control_before_ready_or_after_drop_is_unknown`, `partial_subscription_failure_keeps_siblings`. Assert ready precedes any frame, group revisions acknowledge, missing handle 404, malformed selector 400, stale revision 409 and restart gives a new ID. Compare real JSON and non-JSON data through both encoders including commands, plan-show, usages, error, lagged, transient tools, terminal frames and recheck end.
- [ ] RED: `cargo test -p shadows --test multiplex_streams`.
- [ ] Register the two paths via utoipa routes in core.rs and mark GET managed, PUT bounded. Map control failures to existing InvalidCommand, CommandConflict and NotFound conventions through Failure. Preserve CORS/guard and ensure logs contain neither handle nor frame body. Publish frame schema and version in OpenAPI. Extract one payload encoder from durable_frame/frame and one from recheck_output. Keep legacy routes byte-compatible and avoid reading serialized axum Event back.
- [ ] Select on shutdown, receiver closed, 15 s heartbeat and lease.next(). Bound outgoing HTTP queue to 128 events. If blocked for 10 s drop the connection and release its lease. Do not block shutdown on a full queue. Check dropped receiver even when no events arrive. Retain the single-route tests.
- [ ] GREEN: RED plus `cargo test -p shadows --test stream_frames --test project_events --test runs_routes`, Wire and Rust gates.
**Implementation reference** — PUT example, with short fixture identifiers. The endpoint must use real typed identifiers in integration tests.

```json
{
  "connection_id": "8a320065-7ffe-49a6-ad79-a31eab271b71",
  "revision": 3,
  "subscriptions": [
    {"kind":"thread","id":"t1","generation":1,"after":180},
    {"kind":"project","id":"p1","generation":2,"after":34},
    {"kind":"recheck","id":"r1","generation":1,"after":0}
  ]
}
```

- [ ] Commit `git commit -m "Serve multiplexed event streams alongside legacy SSE routes"`.

### P6 · One multiplexed connection per tab

**Why:** Each tab today opens one stream per project, conversation, dock thread and running check. One connection per tab carrying all of them keeps the browser's six-connection budget for ordinary calls.

**Files:** Create `A/streams.ts`, `A/streams.test.ts`, `S/multiplex-source.ts`, `S/multiplex-source.test.ts`. Modify `S/thread-registry.ts`, `S/thread-registry.test.tsx`, `S/thread-stream.ts`, `S/recheck-output.ts`, `S/recheck-output.test.tsx`, `A/schema.d.ts`, `A/transport/deadlines.generated.ts`, MAP-F.

**Interfaces:** `streamsUrl(): string`, `replaceSubscriptions(body: components['schemas']['StreamSubscriptions'], signal: AbortSignal): Promise<{revision:number}>` through the generated client. `MultiplexSource` gives each key an `EventSourceLike`, so `ThreadStream`'s parsers and the registry's per-key sharing stay as they are.

- [ ] Test `core restart resubscribes every key from its cursor` (a new `connection_id`, the full desired set sent again, no duplicate or lost durable frame), `hidden for 5 s releases the connection`, `one tab, many keys, one socket`, `lost control answer repeats the same desired set`, `late frames after a generation change are ignored`, `one malformed key leaves the others`, `no shared stream version uses the per-key routes`. Assert one EventSource for a project, a conversation, two dock threads and a check; tab-targeted plan-show unchanged; a finished check releases its key.
- [ ] RED: regenerate API, then `npx vitest run src/api/streams.test.ts src/stream/multiplex-source.test.ts src/stream/thread-registry.test.tsx`.
- [ ] Open the stream on the first key, validate `ready` and its version within 5 s, batch key changes in one microtask, send one PUT at a time with a dirty flag, retry a lost control PUT once with the same body (no product side effect), then reopen. Keep the existing backoff (ten attempts, 500 ms to 10 s). Release the whole connection when the tab has been hidden for 5 s (today 30 s), and reconnect with every key's cursor when it shows again. Parse each envelope once and pass the original string to its key's listeners.
- [ ] When `GET /api/version` shares no `streams` version, keep today's per-key routes. Never open both transports for one key.
- [ ] **Decision point:** if the six-visible-windows probe still starves ordinary calls, stop before landing P6 and bring the recorded numbers to Mohammed; a shared worker is then re-evaluated on those numbers. Never relax the probe to make it pass.
- [ ] GREEN: `npx vitest run src/stream`, Web gate, desktop build and the P0 tab probes: one stream per visible tab, none per tab hidden past 5 s, no stuck GET with 10 tabs opened within 2 s or 6 visible windows.
- [ ] Commit `git commit -m "Route each tab's subscriptions through one resumable event connection"`.

### P7 · Add bounded ordinal reads without changing the array route

**Why:** Changing the old array to a page object would break existing clients before the web rollout. A separate path supports old links and a hard read limit even inside a long run.

**Files:** Create `T/page.rs`, `T/store/page.rs`, `R/entry_pages.rs`, `I/entry_pages.rs`. Modify `T/lib.rs`, `T/model.rs`, `T/store/mod.rs`, `T/store/entry.rs`, `crates/core-threads/tests/entries.rs`, `K/lib.rs`, `R/lib.rs`, `R/routes/core.rs`, `I/openapi.rs`, MAP-B, API, `api/openapi.json`. Read `R/conversation.rs`, `I/thread_routes.rs`. Implement the page agreement in §4.

**Interfaces:** `EntryWindow {before:Option<i64>,after:Option<i64>,around:Option<i64>,limit:Option<u16>}`, `EntryPage {items:Vec<ThreadEntry>,has_older:bool,has_newer:bool,head_ordinal:Option<i64>}`. Public async `Threads::entry_page(&self, thread:&ThreadId, window:EntryWindow) -> Result<EntryPage, ThreadsError>` and `Threads::projected_entry(&self, thread:&ThreadId, entry:&ThreadEntryId) -> Result<ThreadEntry, ThreadsError>`. Export via K. HTTP Query DTO only translates. Keep `Threads::entries` and existing list_entries untouched.

- [ ] Build deterministic fixtures in the existing entries test pattern. Assert `assert_eq!(page.items.len(),200)`, exact backward sizes [200,200,180] for 580, full forward traversal sorted with unique IDs, 201 appended records consumed in two after calls, and `around` first/middle/last for limits 1, 2 and 200. Assert flags, unknown/removed threads, missing target, empty history, cross-thread ID refusal, invalid simultaneous cursors, negative ordinal and limits 0/201. Include a 350-tool run, nullable operation IDs, forked references, attachments and status resolution.
- [ ] RED: `cargo test -p core-threads --test entries` and `cargo test -p shadows --test entry_pages`. Old GET must still deserialize as Vec even for 580 entries.
- [ ] Validate nonnegative selectors and safe integer range at Threads. Use ThreadsError::InvalidCommand and StorageError::NotFound through existing failure mappings. Confirm thread existence using the owner's readable-history rule, including removed history. Do not query another service's tables.
- [ ] In one reader transaction compute the actual last ordinal and page. Reuse the exact existing EntryRow column order, attachment decode, JSON resolution join and ThreadsStore::into_entry. Share a private projection constant, with bound parameters for thread, ordinal, entry and limit. Use indexed keyset scans, never fetch all to slice or use global OFFSET:

```sql
-- latest omits the upper bound. Reverse this bounded result before returning.
WHERE thread_id = ? AND ordinal < ? ORDER BY ordinal DESC LIMIT ?
-- new since cursor, in delivery order
WHERE thread_id = ? AND ordinal > ? ORDER BY ordinal ASC LIMIT ?
```

- [ ] For around first verify exact target, take up to floor(limit/2) predecessors, include target, fill right, and fill remaining space left if near the end. Use bounded scans with no ordinal arithmetic assumptions. For nonempty results use indexed EXISTS on either edge for has_older/has_newer. Empty after means no newer rows, has_older equals history nonempty. Empty before is symmetric. Do not advance to head_ordinal until fetched. Check EXPLAIN QUERY PLAN on 10k rows for the thread/ordinal index and no temporary sort before considering a migration.
- [ ] Add both typed routes beside list_entries via routes/core.rs with 200/400/404/500 and P2 generated policy. Check OpenAPI static page and entry ID paths, full response parity against existing GET, and unchanged /operations. No tool presentation policy in SQL.
- [ ] GREEN: repeat RED plus `cargo test -p shadows --test thread_routes --test thread_contract`, Wire and Rust gates.
**Implementation reference**

```rust
// T/page.rs — validation before acquiring the reader.
let limit = window.limit.unwrap_or(200);
let cursors = [window.before, window.after, window.around];
if !(1..=200).contains(&limit)
    || cursors.iter().flatten().count() > 1
    || cursors.iter().flatten().any(|&v| !(0..=9_007_199_254_740_991).contains(&v))
{
    return Err(ThreadsError::InvalidCommand("invalid entry window".into()));
}
// For limit=200 and target ordinal 1, return up to 200 from the start.
// For the last ordinal, fill unused right capacity from its predecessors.
```

- [ ] Commit `git commit -m "Read projected thread entries through bounded ordinal windows"`.

### P8a · Page transport and a race-safe transcript cache

**Why:** Invalidating a standard infinite query refetches all its loaded pages. Separate range flights and functional merges make ordinary network cost proportional to new entries.

**Files:** Create `A/entry-pages.ts`, `A/entry-pages.test.ts`, `A/entry-history.ts`, `A/entry-history.test.ts`. Modify `A/threads.ts`, `A/threads.test.ts`, `A/schema.d.ts`, `A/transport/deadlines.generated.ts`, MAP-F. Read `A/saved-answer.ts`, `A/design-targets.ts`. Implement under a new cache key. The legacy entriesQuery still returns an array. Keep public re-exports in threads.ts and do not import threads.ts at runtime from either new module.

**Interfaces:** Export via the API domain entry `A/threads.ts`. `type EntryPage = components['schemas']['EntryPage']`, `type WindowRequest = {limit?:number;before?:number;after?:number;around?:number}`. `readEntryPage(threadId:string, window:WindowRequest, signal:AbortSignal):Promise<EntryPage>`, `readProjectedEntry(threadId:string,id:string,signal:AbortSignal):Promise<ThreadEntry>`. `historyQuery(threadId:string)` returns queryOptions for History. `loadWindow(client:QueryClient,threadId:string,window:WindowRequest):Promise<void>`, `syncHead(client:QueryClient,threadId:string,target?:number):Promise<void>`, `refreshProjected(client:QueryClient,threadId:string,ids:readonly string[]):Promise<void>`.

```ts
type History = {
  items: readonly ThreadEntry[]     // one contiguous ascending range, ending at the head unless an old link replaced it
  hasOlder: boolean
  hasNewer: boolean                 // true only while an old link's window is shown
  rangeEnd: number | null           // last ordinal inside items
  knownHead: number | null          // highest ordinal Core has announced (stream hint or head read)
  through: number | null            // last ordinal merged contiguously from the head; equals rangeEnd while the range is at the head
  headReadStartedAt: number         // start of the most recent successful head read
  completedReadGeneration: number
  revision: number
}
const historyKey = (id: string) => ['threads', id, 'history-v1'] as const
```

- [ ] Test `five cached pages survive one append` using real QueryClient, mocked generated transport and request recording. Assert `expect(requests).toEqual(['after=1000&limit=200'])` after canonicalizing params, unchanged references to 1,000 historical items, unique IDs after a repeated response, and exactly two calls for 201 new rows. Test raced older/after results, one in-flight request per cursor, cancellation, unchanged empty responses, target outside data, newer status winning a stale page, and duplicate ordinal with conflicting ID forcing resync.
- [ ] RED: regenerate API, run `npx vitest run src/api/entry-pages.test.ts src/api/entry-history.test.ts src/api/threads.test.ts`.
- [ ] Use generated client.GET with params and signal. Initial useQuery reads the newest 200 once. Set staleTime Infinity, refetchOnWindowFocus false, gcTime 5 minutes. Store normalized merged results in the single History cache. No infinite-query invalidation. Use queryClient.fetchQuery for each short-lived window keyed by thread and selector, with gcTime 0, staleTime 0. Maintain a WeakMap keyed by QueryClient of active per-thread flights, not a second cache of messages. Release flights on settlement and on final unmount. If a sync arrives during initial load await that query and drain the pending target after it.
- [ ] Serialize head sync per thread. Coalesce append hints in a 50 ms window, track highest announced ordinal. Skip covered hints. Read after=through in ascending pages until has_newer=false or the captured target is covered. If another hint arrived while fetching, drain again. For unknown target (end/catch-up) perform an authoritative head check even when no new rows exist. Empty history uses latest. Empty page with has_newer or a non-advancing cursor fails once with a visible retry, never busy-loops. Skip silent retries on a stale aborted generation. Retain prior history on error.
- [ ] Merge via a functional setQueryData update against the **current** object. Deduplicate by stable entry ID. Sort ascending by ordinal. Do not replace projected fields with a slower response issued before a targeted read. A conflict at an existing ordinal triggers a fresh latest snapshot and invalidates incompatible segments. Track requests by epoch so an old thread or discarded window cannot overwrite a new mount. Keep stable references for unchanged rows. A cursor response establishes contiguity only along the requested direction, not merely because two arbitrary windows are present.
- [ ] Keep one contiguous range. `before` prepends; `after` appends. An old link outside the range replaces it with the `around` window (`hasNewer` true); `loadNewer` walks forward until it reaches the head, and Latest replaces the range with the newest page at once. Appends while an old window is shown raise `knownHead` only; `loadNewer` and Latest read from `rangeEnd`, so nothing between the window and the head is skipped. No eviction in this delivery: virtualization bounds the DOM, and memory is measured in P10 before any trimming is designed.
- [ ] GREEN: repeat RED and Web gate. Assert the legacy key `['threads',id,'entries']` is unchanged. Record network counts and absence of historical refetch on append.
**Implementation reference**

```ts
// A/entry-pages.ts — input and result types are generated or named above.
export function readEntryPage(threadId:string, window:WindowRequest, signal:AbortSignal) {
  return unwrap(client.GET('/api/threads/{id}/entries/page', {
    params: {path:{id:threadId}, query:{limit:200,...window}}, signal,
  }))
}
// A/entry-history.ts — apply a validated after result against the latest cache.
client.setQueryData<History>(historyKey(threadId), current => {
  if (!current || current.through !== requestedAfter || !sameEpoch()) return current
  const last = page.items.at(-1)?.ordinal ?? current.through
  const atHead = current.rangeEnd === current.through
  // Only a head read merges rows, so only it may advance through.
  const knownHead = Math.max(current.knownHead ?? -1, page.head_ordinal ?? -1)
  // Under an old link's window nothing is merged: only knownHead moves. Latest or
  // loadNewer reads from rangeEnd later, so no row is skipped.
  if (!atHead) return {...current, knownHead}
  return {...current, knownHead, through:last, rangeEnd:last, revision:current.revision+1,
    items:[...current.items,...page.items], hasNewer:page.has_newer}
})
// sameEpoch compares captured request epoch to active coordinator epoch.
// Strictly increasing, disjoint rows only here. Validate, trim and reconcile
// overlap before publishing. Head freshness advances only after the drain.
```

- [ ] Commit `git commit -m "Cache ordinal windows and merge only unseen conversation entries"`.

### P8b · Connect refresh, streamed reply and editable cards

**Why:** Old cards are projected from current decisions. History reads can also finish after a turn ends. Both require explicit reconciliation independent of which messages happen to be mounted.

**Files:** Modify `A/threads.ts`, `A/entry-history.ts`, `C/permission-card.test.tsx`, `C/conversation.test.tsx`, `A/design-targets.ts`, `S/refresh.ts`, `S/refresh.test.tsx`, `S/use-thread-stream.ts`, `S/use-thread-stream.test.tsx`, `C/use-conversation.ts`, `C/use-conversation.test.tsx`, `C/reply.ts`, `C/reply.test.ts`, `C/streamed-reply.test.tsx`, `C/use-activity-visual.ts`, `C/activity-visual.test.ts`, `C/conversation.tsx`, `C/executor-run.tsx`, `C/deleted-conversation.tsx`, `C/messages.tsx`, `W/test/test-app.tsx`, `W/test/fake-daemon.ts`, MAP-F. Create `C/use-entry-history.ts`, `C/use-entry-history.test.tsx`. Read `W/app/design-handoff.tsx`, `A/questions.ts`, `C/person-question-card.tsx`, `C/permission-card.tsx`.

**Interfaces:** `useEntryHistory(threadId:string): EntryHistoryView` exposes current visible segment via data plus isPending, isError, error, refetch, knownHead, headReadStartedAt, hasOlder, hasNewer, loadingOlder, loadOlder(), loadNewer(), seek(ordinal:number), returnToHead() and rangeError. Async actions return Promise<void>. Pass view as optional `history` alongside the existing entries prop to Messages. `useConversation` keeps `entries` as this view. Do not pass paged objects where ThreadEntry[] is expected.

- [ ] Add tests `reconciles once on caught-up`, `late page cannot settle an unfinished handoff`, `resolves a suggestion outside the head`, `permission outside viewport survives recycling`, `old link plus live append leaves reader anchored`. Assert one copy of streamed text after a 201-entry turn, one GET after the burst plus required continuation, no full entries GET, no head refetch on unrelated project event, and no new action on deleted/read-only rows. Test replacement of a request from another tab and a missing permission.
- [ ] RED: `npx vitest run src/stream/refresh.test.tsx src/stream/use-thread-stream.test.tsx src/app/conversation/use-entry-history.test.tsx src/app/conversation/streamed-reply.test.tsx src/app/conversation/reply.test.ts`.
- [ ] Extend the existing fake route table so a test providing only GET /entries can serve page requests via a deterministic slice of the same fixture. Record the **actual** requested URL and preserve explicit page overrides. Do not synthesize production fallback on arbitrary 404. Update legacy cache assertions only where a reader migrated. P0's seed already writes cards whose status changes later, so the measurement exercises both routes.
- [ ] In classifyRefresh add `{kind:'entry-appended',threadId,ordinal}` for a valid live ThreadEntryAppended. At dispatch call syncHead with its ordinal, route malformed hints to a safe head check. Keep operation refresh and thread-list invalidation. During replay coalesce to one head reconciliation per thread at caught-up. On a terminal operation force an immediate after check, even for an empty response. Preserve project-only and plansOnly filtering. Maintain legacy invalidateEntries for genuine older consumers, without making history a descendant of the old key. Centralize explicit question/handoff invalidations through the same sync path.
- [ ] Remove unconditional entries-key invalidation in refreshDesignScope for a paged reader. Handle DesignTargetSuggestionResolved and DesignTargetsChanged through current project and thread listeners. Refresh the addressed loaded entry by ID when present. If no target ID or after reconnect, re-read only loaded unresolved suggestion cards by ID in batches of four. Also update pending question cards through their existing owner queries and permission status through waitingPermissionsQuery. No full-history polling. Check an unresolved visible card after a late response. A settled approval must never become actionable through a recycled old row.
- [ ] Preserve useConversation's streaming reducer and per-tab plan-show targeting. Build the durable ordinal set from the retained active head/cuts, memoized on data identity. Replace entries.dataUpdatedAt with headReadStartedAt, recorded only for a successful head read **started after** the end event. Increment a local request generation at head-read start and capture its current value on terminal observation. A completion counts only if completedReadGeneration exceeds that captured generation. A forced terminal sync arriving during a pending read sets a dirty flag and starts another check after it resolves. Historical, projected and around reads cannot settle a live reply. Keep the existing covered-cuts shortcut. While an old link's window is shown, hide detached head-only text, live lists and composer-tail activity from that segment. Keep the active state available for the jump button. Return to head without duplicating text.
- [ ] Feed useActivityVisual the active head and retained pending entries, not the virtual viewport. Today `C/use-activity-visual.ts` enables `waitingPermissionsQuery` only when a loaded `PermissionAsked` card exists (`enabled: asked.length > 0`); with one range that card can be outside it. Enable the query whenever the conversation is open and take the waiting state from its answer filtered to this thread, so it never depends on which entries are loaded. Test a new permission request arriving while an old link's window is shown: NYLRA shows the waiting state and the way back to the live card. Memoize asked/busy inputs on entry, running-ID and tool identity so each text delta does not scan all history. Keep pending approval query independent of whether the card is mounted. Provide a visible path back to a live pending card beyond the first page. Preserve operationsQuery and turnReducer seq precedence. Shared RunTab and deleted view receive paging controls without a composer or write actions. Disable fork and latest-only actions on detached ranges. Until P9 expose functional Load older / Load newer / Latest controls.
- [ ] GREEN: repeat RED plus `npx vitest run src/app/conversation src/stream src/api/entry-history.test.ts` and Web gate. Recheck designer handoff, deep links, first send and queued messages. Synthetic 100 spaced appends transfer only new entries plus targeted changes and small metadata.
**Implementation reference**

```ts
// S/refresh.ts — replace the old unconditional entry invalidation branch.
if (event.kind === 'ThreadEntryAppended' && event.threadId !== null) {
  const ordinal = typeof payload === 'object' && payload !== null &&
    'ordinal' in payload ? payload.ordinal : undefined
  targets.push(typeof ordinal === 'number' && Number.isSafeInteger(ordinal) && ordinal >= 0
    ? {kind:'entry-appended',threadId:event.threadId,ordinal}
    : {kind:'entries',threadId:event.threadId})
}
// Add entry-appended to RefreshTarget, thread-scope filter and dispatchRefresh.
// During replay collapse to the baseline thread refresh rather than enqueueing
// a separate fetch per historical ordinal.
```

- [ ] Commit `git commit -m "Reconcile transcript appends and mutable cards without reloading history"`.

### P9a · Measure logical blocks and preserve row state

**Why:** Rendering one node per entry still scales with transcript length. Rendering a single giant expanded turn also defeats windowing. Stable logical keys keep user choices across both changes.

**Files:** Modify `web/package.json`, `web/package-lock.json`, `C/messages.tsx`, `C/turn-blocks.ts`, `C/turn-blocks.test.ts`, `C/turn-box.tsx`, `C/turn-box.test.tsx`, `C/tool-group.tsx`, `C/tool-group.test.tsx`, `C/activity-rows.ts`, `C/conversation.test.tsx`, `W/index.css`, MAP-F, LOOK. Create `C/transcript-items.ts`, `C/transcript-items.test.ts`, `C/transcript-window.tsx`, `C/transcript-window.test.tsx`, `C/use-message-follow.ts`, `C/use-message-follow.test.tsx`. Read `W/test/fake-resize-observer.ts`, `C/entry.tsx`, `C/permission-answer.tsx`.

**Interfaces:** `transcriptItems(blocks:readonly Block[], extras:readonly TranscriptItem[]): TranscriptItem[]` where each item has a stable key, type, covered ordinals and render payload. `TranscriptWindow` receives items, renderItem, history and threadId. `useMessageFollow(threadId:string, history:EntryHistoryView|undefined, items:readonly TranscriptItem[])` returns scroller, virtualizer, detached, jump and seeking. It alone chooses scroll targets. The virtualizer performs measurements. Timestamps, text length and array index never identify a row.

- [ ] Add `prepends inside one tool run`, `keeps expanded detail after unmount`, `target inside a collapsed turn`, `a 580-entry list mounts at most 60 rows at 1030×901` using ordinary 48+ px fixtures. Assert `expect(visibleKeysAfter).toContain(anchorKey)`, `expect(Math.abs(afterTop-beforeTop)).toBeLessThanOrEqual(2)`. Cover first/last item, empty state, repeated top trigger, a 350-tool run, selection/focus retention and RTL. Mock geometry in happy-dom, repeat physical layout in Chrome.
- [ ] RED: `npx vitest run src/app/conversation/transcript-items.test.ts src/app/conversation/transcript-window.test.tsx src/app/conversation/use-message-follow.test.tsx`. Missing adapter or unbounded DOM fails.
- [ ] From web run `npm install --save-exact @tanstack/react-virtual@3.15.0` and `npm ls @tanstack/react-virtual @tanstack/virtual-core`. Expect 3.15.0 / 3.21.0. No unrelated lockfile refresh. Add a compile-time use of anchorTo, followOnAppend, scrollEndThreshold, scrollToEnd and cancelScroll. The public declarations were checked during planning. [Virtualizer reference](https://tanstack.com/virtual/latest/docs/api/virtualizer).
- [ ] Preserve the current sequence: filter silent/handed-over entries → activityRows with reply cuts → withLiveSteps → turnBlocks for Planner or flat AYLUL rows → live reply/todos/subagents/NYLRA/operational label. Group after merging contiguous pages. Keep tool grouping in one owner. A run crossing a boundary joins with its neighbor after prepend. No fabricated rows for unloaded entries. Use entry.id, durable callId or live call ID, and operation identity + kind for transient rows. When a group's previous first row moves, reconcile expansion by surviving child IDs, never by ordinal position alone. Keep each box's covered ordinal set for hash lookup.
- [ ] Lift TurnBox chosen state, ToolGroup open state and StepLine's expanded detail ID to a per-thread map in TranscriptWindow. Retain the default open-while-live behavior until an explicit choice. Preserve the existing detail queries, load only expanded completed calls. For expanded large runs flatten visible step rows under one group header with one shared expansion model so that a single giant box cannot mount 350 detail components. Keep standalone ToolGroup behavior for other screens. Use a rangeExtractor to retain currently focused actionable rows and in-flight permission controls, avoiding remount of a pending answer. Prune obsolete keys when the range is replaced and on thread change.
- [ ] Configure the virtualizer in use-message-follow.ts. Use the existing flex scroll container and a relative ol of getTotalSize(), top-level measured li elements with data-index, a stable ref to measureElement and absolute block positioning. Separate translateY from Motion entrance transforms. Do not retain recycled rows through AnimatePresence or replay their entrance on every scroll. Include spacing in measured geometry, avoid double-counting old gap-6 and py-8. Provide a small semantic list fallback when no layout is measurable in tests, and test the actual measured path independently.

```ts
const virtualizer = useVirtualizer({
  count: items.length,
  getScrollElement: () => scroller.current,
  getItemKey: i => items[i]!.key,
  estimateSize: i => items[i]!.type === 'tool' ? 56 : 112,
  overscan: 6,
  anchorTo: 'end',
  followOnAppend: false,
  scrollEndThreshold: 48,
})
```

- [ ] Move existing pinned/followed/hash effects out of Messages. Own the strict `scrollHeight - scrollTop - clientHeight < 48` rule in the hook (47 pinned, 48 detached). Keep followOnAppend false because the hook explicitly controls appended rows, including hash and manual interruption. Use the virtualizer's end anchoring for growth of the last measured item, test exact boundary behavior. Avoid any independent ResizeObserver that also writes scrollTop. On an unlinked initial head place the viewport at the end after first measurement. During prepend retain the first visible stable key and fractional offset, correct residual drift only if the library failed to preserve it. Composer height, dock changes and late images must respect detachment.
- [ ] Trigger one loadOlder within 160 px of the top on user scroll, guard same cursor and in-flight call. At the end of an old link's window loadNewer until it reaches the head. On failure retain the anchor with an inline retry. Never repeatedly fetch on initial zero-height layout. For #entry-N resolve index by covered ordinal before DOM lookup, await seek(N) when missing, open the exact turn/tool, scrollToIndex centered, then correct once after measurement. Record success only after the actual element is visible. Cancel stale hash work on navigation/incoming user scroll. Show `Message unavailable` for missing target, no request loop.
- [ ] GREEN: repeat RED and `npx vitest run src/app/conversation/turn-blocks.test.ts src/app/conversation/turn-box.test.tsx src/app/conversation/tool-group.test.tsx src/app/conversation/conversation.test.tsx`, Web gate, then real prepend/resize/hash cases from P10. Ensure native selection and keyboard focus survive routine scrolling.
- [ ] Commit `git commit -m "Virtualize measured conversation blocks and retain their reading position" -m "Use TanStack Virtual as layout infrastructure for dynamically measured rows."`.

### P9b · Return to current output with NYLRA

**Why:** Readers need to inspect older output while work continues. Returning to a moving target must remain interruptible and must preserve NYLRA’s live visual state.

**Files:** Create `C/jump-to-latest.tsx`, `C/jump-to-latest.test.tsx`. Modify `C/messages.tsx`, `C/transcript-window.tsx`, `C/use-message-follow.ts`, `C/use-message-follow.test.tsx`, `C/conversation.test.tsx`, `W/index.css`, MAP-F, LOOK. Read [jump plan](2026-12-16-jump-to-latest.md) Task 1 and the integrated `C/activity-visual.ts`, `W/app/activity-mark.tsx`.

**Interfaces:** `JumpToLatest({state,onJump}: {state:ActivityState;onJump:()=>void}): React.JSX.Element`. Use existing ActivityVisual with state, operationId and showTail. P9a hook supplies jump and detached. Keep current title logo, role icons, header badge, board and studio unchanged.

- [ ] Write `jump yields to the reader`, `reactivates follow after streaming growth`, `uses the current activity until settled`. A 1000 px document in a 500 px viewport at 453 is pinned and 452 is detached. Simulate growth to 1260 while jumping, require final offset 760. Assert `expect(button.getAttribute('aria-label')).toBe('Jump to latest message')`, no automatic activation on hover, one activation for Enter/Space/touch, no button in read-only or pinned views.
- [ ] RED: `npx vitest run src/app/conversation/jump-to-latest.test.tsx src/app/conversation/use-message-follow.test.tsx src/app/conversation/conversation.test.tsx`.
- [ ] Place a 44×44 native type=button in the relative transcript wrapper, centered horizontally 12 px above its lower edge, outside the ol and above the composer. Only render for detached readable chat history or an old link's window that has not reached the head. Show 33 px ActivityMark at the integrated 1.25× while activity.showTail, otherwise ArrowDown. Hover/focus-visible swaps mark → arrow in 140 ms, restore on leave/blur. Coarse pointer has a permanent arrow cue. Reduced motion swaps immediately. One accessible name, decorative SVGs. Never intercept wheel events outside the hit target.
- [ ] On click cancel pending seek, returnToHead if necessary, await its measured rows, then start the single hook-owned jump. Adapt the original 260 ms ease-out to variable height by computing `start + (maxNow - start) * (1 - (1 - p) ** 3)` once per animation frame and using virtualizer.scrollToOffset with instant behavior. At the end call scrollToEnd with instant behavior and onSettled. Re-pin only when reached and still the active jump. Reduced motion skips the animated portion. During this operation suppress own scroll events, never suppress wheel, touch drag, scrollbar pointer input, PageUp/Down, arrows, Home/End or a new hash. Those cancel the frame and virtualizer.cancelScroll, invalidate callbacks by generation and let the reader win. Cleanup on thread switch/unmount.
- [ ] GREEN: repeat RED and Web gate. Browser-check the overlay in a narrow dock and Arabic text. Confirm only one animated mark is visible for the same output position, and the composer stays usable.
**Implementation reference**

```tsx
// Overlay, a sibling of the scroller in the positioning wrapper.
{detached && !readOnly && hasContent && (
  <JumpToLatest
    state={activity?.showTail ? activity.state : 'idle'}
    onJump={jump}
  />
)}
// use-message-follow.ts — release the guard only for the current gesture.
virtualizer.scrollToEnd({behavior:'instant', onSettled: reached => {
  if (generation !== jumpGeneration.current) return
  jumping.current = false
  setDetached(!reached || gap(scroller.current) >= 48)
}})
// gap(el) returns max(0,scrollHeight-scrollTop-clientHeight), Infinity if null.
```

- [ ] Commit `git commit -m "Return to streaming output from the floating NYLRA activity button"`.

### P10 · Compare the baseline and prove recovery

**Why:** An improved median can hide hangs, lost events and growing memory. Compare the same workloads and require correctness before accepting a speed improvement.

**Files:** Modify `B/measure.mjs`, `B/measure.test.mjs`, `crates/shadows/examples/seed_performance.rs`, `B/README.md`. Create `B/acceptance.mjs`, `docs/evidence/2026-12-16-performance-results.md`. No production fixes in this packet. Send a reproduced regression back to its owning task.

**Interfaces:** `compare(baseline, candidate): {passed:boolean, failures:string[]}` consumes the P0 output shape and refuses different fixture seed, viewport, build mode or browser major. Add explicit CLI flags `--phase candidate` and `--baseline <json>`. P0 and P10 store machine-readable results locally in the same documented, ignored location, with redacted numeric summaries in the dated evidence.

- [ ] Test `fails on dropped durable events, timeout and anchor drift`. Assert `assert.equal(compare(base, withMissingEvent).passed,false)`, fail on a duplicate ordinal, connection leak or wrong target tab. A missing scenario must be reported as missing, never zero.
- [ ] RED: `node --test web/performance/measure.test.mjs` fails on absent comparison.
- [ ] Execute P0's exact case matrix against the final fixture server. Record each separately. The following thresholds are proposed acceptance targets, not measurements.

| Scenario | Required outcome |
|---|---|
| 4 same, 6 distinct pages, some hidden, 10 opened within 2 s, with an active check | One SSE per visible tab, none per tab hidden past 5 s. No stuck GET. 30 probes, p95 under 1 s on the same local setup. Control PUTs counted separately. |
| No shared `streams` version, daemon restart, one silent tab | Measured fallback counts documented. Visible clients recover or show Retry. No hidden unlimited reconnect loop. |
| Disconnect during replay, stale revision, operation end before refetch | Ordered unique durable seq per subscription, no duplicate reply, no old ending animation, no permission action from a stale row. |
| 580 / 1k / 10k entries | First page ≤200, bounded mounted rows ≤60 for the regular-height fixture, no whole transcript GET. Compare first-visible and heap against baseline. Highlight regressions >10% and rerun before accepting. |
| 100 appends, 201 while offline, old resolution | Only after pages and specifically addressed cards fetched. Zero automatic refetch of all loaded history. Final head and visible rows equal control fixture. |
| 350 consecutive tools, delayed media, narrow dock, deep link | One logical run, reachable commands, retained expansion, first visible anchor drift ≤2 CSS px after settling. Test a 390 px and a 1030 px viewport, both themes, RTL, keyboard, touch and reduced motion. |
| Cancel/jump during growth, tab close, next thread | Manual scroll wins. Fresh thread does not move on an old callback. Eventually zero active leases/sources after final close, no orphan handler or unhandled promise. |
| Deadline failures | Correct 504, 503 `REQUEST_BUSY` at 32 late tasks, no automatic write replay, waiting indication after 10 s, verified cleanup and no regression of external wait, session, MCP or recheck. |

- [ ] GREEN: `node --test web/performance/measure.test.mjs`, then `node web/performance/measure.mjs --phase candidate --baseline web/performance/results/baseline.json`. Inspect Chrome trace for queueing, layout and scripting separately. Include commit hashes, environment and raw sample counts. The fixture server proves browser behavior only.
- [ ] Run a separate real `shadows serve` acceptance on a disposable project with the actual web client. Read redacted daemon logs. Verify shared streams and active checks, real user-authorized long reply, Stop, approval, role switching, composer, dock, reading and return. Test installed desktop/WebView fallback separately. Do not claim provider or desktop acceptance from mocked HTTP. A real user's approval is never automated. Record anything untested explicitly.
- [ ] Before PR run the root AGENTS.md full branch gate once, the frontend checks and the required independent whole-branch review. Verify only intentional API diffs, no test-support in production and no unowned changes. Performance work does not authorize deployment, unrelated package removal or a push.
**Implementation reference**

```js
// B/acceptance.mjs — compare each candidate to its matched baseline sample.
assert.equal(candidate.missingDurables,0)
assert.equal(candidate.duplicateEntries,0)
assert.equal(candidate.openAfterCleanup,0)
assert.ok(candidate.anchorDriftPx <= 2)
assert.equal(candidate.fullEntryReadsAfterMount,0)
assert.equal(candidate.ssePerVisibleTab,1)
assert.equal(candidate.probeTimeouts,0)
```

- [ ] Commit `git commit -m "Record performance comparisons and browser recovery acceptance"`.

## 6. Handoff and references

| Original concern | Packet / evidence |
|---|---|
| Executor refusal, deadline exceptions, uncertain writes | P1, P2a–b, P3a–b |
| Tabs, independent cursor replay, pressure, rechecks | P5a–b, P6 |
| Page reads, incremental updates, late card changes | P7, P8a–b |
| Long conversation layout, hash, jump, NYLRA | P9a–b |
| Reproduction, baseline, acceptance | P0, P10 |

Use [the SSE connection limit](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events) to interpret the multi-tab cases. [Tokio timeout](https://docs.rs/tokio/latest/tokio/time/fn.timeout.html) explains cancellation of the awaited future. [AbortSignal.timeout](https://developer.mozilla.org/en-US/docs/Web/API/AbortSignal/timeout_static) describes the client exception. [Query retries](https://tanstack.com/query/latest/docs/framework/react/guides/query-retries) and [Infinite Query refetch behavior](https://tanstack.com/query/latest/docs/framework/react/guides/infinite-queries) constrain P3 and P8. Do not copy documentation examples over existing ownership boundaries.
