# One Event Connection per Browser

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Six or more visible windows of Shadows in one browser keep answering ordinary calls. Every tab's subscriptions travel on one event connection that the tabs share, so five of the browser's six connections to Core stay free.

**Why now:** P6 of the [performance plan](2026-12-16-performance.md) gave each tab one connection. Four windows went from failing 5 of 5 to passing 3 of 3, but six visible windows and ten tabs opened together still fail 3 of 3: six tabs hold six streams, the browser's whole budget for the host, and the sixth tab's GETs wait forever. P6's decision point stopped there, and Mohammed chose this plan on 2026-12-18.

**Architecture:** A `SharedWorker` holds the one connection (`GET /api/streams`) and the one subscription set. Each tab talks to it through a `MessagePort`. Core replays each subscription from its own cursor, so the worker keeps no history, no replay ring and no copy of any parsing rule: it only routes frames. To let two tabs follow the same conversation from different positions on one connection, a subscription's key gains a `view` number. Where `SharedWorker` is missing, each tab keeps P6's own connection.

**Tech Stack:** As the performance plan. No new dependency: Vite builds `new SharedWorker(new URL('./x.ts', import.meta.url), { type: 'module' })` in dev and build.

**Spec:** [Core API and replay](../../core/specs/2026-09-21-persistence-api-and-migrations-design.md) (the multiplexed stream section), [performance plan §4](2026-12-16-performance.md).

**Status:** Draft, 2026-12-18, for Mohammed's approval. On approval, P11a enters `docs/backend/stages.md` as B-309 and P11b enters `docs/frontend/stages.md` as F-192 (after B-309).

## Decisions

1. **Core replays, the worker routes.** Removing P4's objection: P4 dropped a shared worker because the worker would need a late-join replay ring, leases, acknowledgements and a copy of the reply-cut rule. With `view`, a late tab subscribes with its own cursor and Core replays it, exactly as for a tab alone.
2. **`view` is part of the key.** A subscription's key is `(kind, id, view)`. Duplicate keys still fail validation. `view` is a safe nonnegative integer chosen by the client. Frames carry it back. The `streams` protocol rises to 2, and `view` is required in it.
3. **The worker's only state:** the open connection, its handle and revision, and a map from `view` to `(port, the tab's own key)`. A view number is unique inside the worker and never reused while the connection lives.
4. **Limits:** Core allows 256 subscriptions per connection (64 today). Each tab still has at most 64 keys, enforced in the tab as P6 does today.
5. **Hidden tabs:** unchanged from P6. A tab hidden for 5 s releases its keys. The worker closes the connection when no view is left.
6. **Fallback:** where `typeof SharedWorker === 'undefined'`, or the worker fails to start, the tab uses P6's own connection. One key never uses both.
7. **Different builds:** Vite names the worker file by content hash, so tabs of an older build share an older worker and their own connection. This is acceptable and needs no code.

## Global Constraints

Those of the performance plan apply. In particular: never stop or restart the person's dev daemon (4318) or web (5173), no Docker, `crates/**/*.rs` lines ≤100 columns, new tests are real (a real Core over HTTP, real `MessageChannel` ports), no new fake-acp tests.

## P11a · Core: a view number in the stream key (B-309)

**Why:** One connection must carry the same conversation twice when two tabs read it from different positions.

**Files:** Modify `crates/core-events/src/model.rs` (`StreamTarget` gains `view: u64`), `crates/core-events/src/multiplex.rs` (sort, duplicate check and queues by `(key, view)`; `StreamItem` gains `view`; the 64 limit becomes 256), `crates/core-events/src/multiplex_tests.rs`, `crates/core-events/contract.yaml`, `crates/shadows-http/src/streams.rs` (`Target` and `StreamFrame` gain `view`), `crates/shadows-http/src/version.rs` (`STREAMS = 2`), `crates/shadows-http/src/contract.yaml`, `crates/shadows/tests/multiplex_streams.rs`, `crates/shadows/tests/version_route.rs`, `api/openapi.json`, `web/src/api/schema.d.ts`, `web/src/api/protocols.generated.ts`, the Core API spec's multiplexed stream section.

**Interfaces:** `StreamTarget { key, view: u64, generation, after }`; `StreamItem { key, view, generation, payload }`. Wire: each entry of `subscriptions` is `{kind, id, view, generation, after}`; each `frame` is `{kind, id, view, generation, event, data}`. `view` is `0..=9_007_199_254_740_991`; anything else is 400.

- [ ] Test, in `crates/shadows/tests/multiplex_streams.rs` over real HTTP: `two_views_of_one_thread_replay_from_independent_positions` (one thread at `view` 1 `after` 0 and `view` 2 `after` a later sequence: each view gets its own `caught-up`, view 1 gets the earlier events and view 2 does not); `the_same_key_and_view_twice_is_invalid` (400); `257_subscriptions_are_invalid` (400, and 256 are accepted); `a_frame_names_its_view`. In `multiplex_tests.rs`: removing one view leaves the other view of the same thread uninterrupted.
- [ ] RED: `cargo test -p shadows --test multiplex_streams` and `cargo test -p core-events multiplex` fail on the missing field.
- [ ] Add `view` through `StreamTarget`, the registry's sort and duplicate check, the per-subscription queue key and `StreamItem`. Nothing else in Events changes: each `(key, view)` is a subscription like any other.
- [ ] Wire `view` in `streams.rs` (required, `deny_unknown_fields` stays). Raise `STREAMS` to 2.
- [ ] Regenerate `api/openapi.json`, then `npm --prefix web run gen:api`. In `web/src/stream/multiplex-source.ts`, the one existing client, send `view: 0` for every key and accept frames whose `view` is 0, so P6's connection keeps working; that is the only web change in this packet.
- [ ] GREEN: the tests above, `cargo test -p shadows --test openapi`, `--test version_route`, `npx vitest run src/stream src/api` from `web/`, clippy with `-D warnings` on core-events, shadows-http and shadows (all targets, `fake-acp/test-support`), `cargo fmt --all --check`, the 100-column check.
- [ ] Commit `git commit -m "feat(backend): one connection carries a subscription per view"`.

## P11b · Web: the tabs share one connection through a worker (F-192)

**Why:** The browser then holds one stream for every tab, and ordinary calls always find a free connection.

**Files:** Create `web/src/stream/shared-connection.worker.ts` (the worker), `web/src/stream/shared-connection.ts` (the tab's side: an `EventSourceLike` per key over the port), `web/src/stream/shared-connection.test.ts`. Modify `web/src/stream/multiplex-source.ts` (choose the worker or the tab's own connection), `web/src/stream/multiplex-source.test.ts`, `web/src/stream/contract.yaml`, `web/src/architecture/*.test.ts` (the worker's import rule), `docs/frontend/codebase/README.md`, `web/performance/measure.mjs` (`HIDDEN_GRACE_MS` to 5 000, as P6 set it).

**Interfaces:** Messages, tab to worker: `{type:'subscribe', key:string, kind, id, after}`, `{type:'unsubscribe', key}`, `{type:'alive'}`, `{type:'bye'}`. Worker to tab: `{type:'frame', key, event, data}` (Core's original strings), `{type:'error', key}`, `{type:'alive'}`. `key` is the tab's own `JSON.stringify([kind, id])`; the worker maps it to a view.

- [ ] Test `shared-connection.test.ts` with the worker module run in-process over real `MessageChannel` ports and a recorded `EventSource` and PUT: `two tabs, one EventSource`; `the same thread in two tabs gets two views with their own cursors`; `a tab that leaves releases only its views`; `the last view closes the connection`; `a broken connection sends error to every key of every tab, each reconnects from its own cursor`; `a tab silent for 30 s is dropped`; `frames of a stale generation or unknown view are ignored`; `a tab sees Core's ping as alive and a silent worker as error after 45 s`.
- [ ] Test in `multiplex-source.test.ts`: `no SharedWorker uses the tab's own connection`; `a worker that fails to start falls back once and never uses both for one key`.
- [ ] RED: `npx vitest run src/stream/shared-connection.test.ts src/stream/multiplex-source.test.ts`.
- [ ] Move the connection logic of `MultiplexSource` (open, `ready` check, watchdog, one PUT at a time with the dirty flag, the one retry of a lost PUT, `broken`) into a class the worker and the tab's fallback both use, so it exists once. The worker adds only the view map and the ports.
- [ ] The worker opens the connection on the first subscription, gives each `(port, key)` the next view number, sends the whole set as one PUT per microtask, and routes each frame by `view` to its port as `{type:'frame', key, event, data}`. It forwards Core's `ping` to every port as `alive`.
- [ ] Liveness: each tab posts `alive` every 10 s and `bye` on `pagehide`. The worker drops a port silent for 30 s and its views. A tab that hears nothing from the worker for 45 s treats it as a broken connection: `error` to its keys, which reconnect from their own cursors.
- [ ] The worker imports only `@/api/streams`, `@/api/protocols.generated` and the shared connection class; an architecture test refuses React, the query cache or any DOM module in its import graph. If `@/api/streams`' client reaches `window` or `document`, stop and report.
- [ ] Keep P6's per-tab connection as the fallback (Decision 6).
- [ ] GREEN: `npx vitest run src/stream src/api`, the Web gate (typecheck, oxlint, `npm run build`), the desktop build, and the P0 probes with `web/performance/measure.mjs` on a disposable daemon: `windowsCase` with 6 and `tabsBurstCase` pass 3 of 3 with exactly one `/api/streams` request across all tabs; `hiddenCase` releases the connection after 5 s; no GET waits more than 1 s in any case. Never relax a probe to make it pass. Record the numbers in `docs/evidence/2026-12-16-performance-baseline.md` under a dated "after P11" heading.
- [ ] Commit `git commit -m "feat(web): every tab shares one event connection through a worker"`.

## Out of scope

- HTTP/2 on the local server: browsers use it only over TLS, which means a local certificate and its warnings.
- Sharing the query cache or entries between tabs: each tab keeps its own, as the performance plan decides.
