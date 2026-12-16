# Performance: Findings and Draft Plan

**Status:** draft for discussion with Mohammed. Nothing here is approved and nothing enters stages
until it is. Written 2026-12-16 on `feature/ui-polish-and-fixes` from a check of the code and two
live reproductions against the dev daemon (port 4318) and web client (port 5173).

**Scope:** Mohammed brought a list of 31 common performance practices. Each one was checked
against Shadows as it is today. Shadows is local-first: one daemon and its SQLite database on the
person's own machine, a web client served by Vite in development and bundled into the AYLUL
desktop app. Practices meant for a public website on remote servers mostly do not apply.

---

## 1. Problems found and reproduced

### 1.1 Several browser tabs freeze the client

**Reproduced:** four tabs open on the same conversation. In the fourth tab,
`fetch('http://127.0.0.1:4318/api/projects')` did not answer within 8 seconds. After closing three
tabs the same call answered 200 at once.

**Cause:** the daemon speaks HTTP/1.1, and a browser allows at most 6 open connections to one
host. Every tab holds its own live streams: the project's events
(`/api/projects/{id}/events`) and the open conversation's stream, plus one per executor or linked
conversation shown in the dock, and a check's output while it runs. Three tabs use all six
connections; every later request in any tab waits forever.

**Options:**

| Option | What it does | Cost |
|---|---|---|
| A. One connection per browser | A `SharedWorker` (or a leader tab chosen with `navigator.locks`, relaying through `BroadcastChannel`) holds the streams once and fans the frames out to every tab. `stream/thread-registry.ts` already shares one connection per key inside a tab; this lifts it to the browser. | Medium. Web only. |
| B. One stream per tab | The daemon multiplexes the project and thread streams into one SSE per tab. | Medium, both sides. Still freezes at six tabs. |
| C. HTTP/2 | Many streams share one connection. | Browsers speak HTTP/2 only over TLS, so the daemon would need a local certificate. Large. |

**Recommendation:** A. It removes the limit for any number of tabs without changing Core.

### 1.2 An executor's conversation opened as a Planner conversation

**Reproduced:** opening an executor thread (`Task T11 execution`) at
`/projects/{p}/threads/{t}` shows the composer and `HARNESS_START_FAILED`. The daemon log names
the cause: `an executor thread opens only for its attempt`. Every Retry or reload repeats it.

**Two defects:**

1. **Web:** the conversation page does not know the thread is an executor's. It should show it
   read-only, as the task page's Run tab does, or send the person to that tab.
2. **Core:** `core-harness/src/setup.rs` refuses the thread only after it has spawned the
   adapter (`node`), so each attempt starts and kills a process. The kind check belongs before
   the spawn.

**Decided (Mohammed, 2026-12-16):** no link in the client leads to an executor thread on the
conversation page (sidebar, design cards, vision, map and handoff all name Planner or designer
threads); only a typed or remembered URL reaches it. The web change is dropped. The Core change
stays as a small, low-priority task: check the thread's kind before spawning.

### 1.3 Long conversations load and draw everything

`GET /api/threads/{id}/entries` has no paging: the whole conversation is read and sent, and
`messages.tsx` draws every entry. A conversation with hundreds of tool calls and long replies
grows the page and its memory with no bound.

**Direction:** page the entries (the newest first, older ones loaded when the person scrolls up),
and draw only what is near the screen (a virtualised list). This changes how the conversation
scrolls, pins to the bottom and follows a hash link, and overlaps the jump-to-latest plan
(`2026-12-16-jump-to-latest.md`). It needs its own plan, and takes in the jump-to-latest plan (Mohammed, 2026-12-16).

---

## 2. The 31 practices, one by one

### Already in place

| # | Practice | In Shadows |
|---|---|---|
| 1 | Skeleton loading | `Skeleton` components in 57 files |
| 3 | Duplicate API calls | TanStack Query shares one request per key; streams share one connection per key in a tab (but see 1.1 across tabs) |
| 13 | AI streaming | Replies, tools and plans stream over SSE |
| 15 | Lazy loading | Routes load on demand (27 dynamic imports) |
| 16 | Parallel requests | Independent queries run side by side |
| 17 | Database indexes | 44 indexes in the migrations |
| 22 | Code splitting | Per-route chunks from the lazy routes |
| 25 | Connection pooling | One SQLx pool in `core-db` |
| 26 | Unnecessary re-renders | `memo`, `useMemo` and `useCallback` in 55 places; not measured under a long stream |

### Missing, worth doing

| # | Practice | Finding | Proposal |
|---|---|---|---|
| 5, 23 | Pagination, virtualization | Conversations load and draw whole (1.3) | Own plan |
| 12 | API timeouts | No request timeout in the daemon's HTTP layer and none in the web client's `fetch` | A server timeout for ordinary routes (streams excluded), and a client timeout that turns a hung request into a visible error. Small. |
| 31 | Performance testing | No benchmark or load test anywhere | One repeatable check: open a long recorded conversation and several tabs, and measure load time and memory. After 1.1 and 1.3. |
| 11 | Unused dependencies | Nothing checks for them | `cargo machete` and `knip` once by hand; add to CI only if they find something. Small. |

### Small gain here

| # | Practice | Finding |
|---|---|---|
| 2 | WebP / AVIF | 10 PNG images, 320 KB in all. Converting saves little. |
| 4 | Debounce | 2 places; no search box sends a request per key that was seen. |
| 9 | Brotli / Gzip | The daemon compresses nothing. Its answers travel inside the same machine, and the web bundle is served by Vite or by the desktop app, not the daemon. Worth it only for large JSON answers such as a whole conversation, which 1.3 shrinks anyway. |
| 14 | Optimistic UI | 1 place. Local answers arrive in milliseconds; more is not needed. |
| 24 | Required columns only | About 9 `SELECT *` in stores (`core-extensions`, `core-design`, `core-agents`). Tidy-up, not a speed problem at this size. |
| 27 | Browser caching | Attachments and mockups answer `no-store` on purpose. Static files are Vite's or the desktop app's. |
| 29 | Font optimization | Fonts ship with the app through `@fontsource`; no network fonts. |

### Does not apply to a local-first app

| # | Practice | Why |
|---|---|---|
| 6 | CDN | Nothing is served from the internet. |
| 7 | Background job queue | Core runs long work as its own operations (turns, attempts, checks) on tokio tasks; a separate queue adds nothing on one machine. |
| 8 | N+1 queries | Not audited; SQLite on the same disk makes each query cheap. Look only if a profile points at one. |
| 10 | Redis caching | One local SQLite database; React Query caches in the client. |
| 18 | OpenTelemetry | `tracing` in 16 crates and the daemon's log cover one local process. |
| 19 | Server / database proximity | The daemon and the database are on the same machine. |
| 20 | SSR / static generation | A local single-page client behind a daemon; no search engines, no first-visit cost. |
| 21 | Third-party scripts | None in the client. |
| 28 | Load balancing | One daemon per person. |
| 30 | Real user monitoring | No remote telemetry by design; local logs instead. |

---

## 3. Proposed order

1. **1.1 One stream connection per browser** (web, medium). Fixes the freeze.
2. **1.2 Executor thread kind checked before the spawn** (Core, small, low priority). Stops the wasted
   processes.
3. **Timeouts** (Core and web, small).
4. **1.3 Long conversations** (own plan, large), together with the jump-to-latest plan.
5. **Performance check and unused dependencies** (small), after 1.1 and 1.3.

## 4. Open questions for Mohammed

- **Decided (Mohammed left it to the controller, 2026-12-16):** 1.1 takes A and B together, in two
  steps. A alone still freezes once the tabs show six different conversations, because the
  shared holder would open one connection per conversation; B alone still freezes at six tabs.
  1. **One holder per browser (web):** a `SharedWorker` owns every stream and fans frames out to
     the tabs; where `SharedWorker` is missing, each tab keeps its own connections as today. Fixes
     the common case: several tabs on the same project or conversation.
  2. **One connection for all streams (Core and web):** the daemon serves one multiplexed stream
     per holder; the worker adds and drops the project and conversation subscriptions on it as
     tabs open and close, and each subscription resumes from its own `after` sequence. Then any
     number of tabs and conversations uses one connection.
  HTTP/2 (C) stays out: browsers need TLS for it, so a local certificate for every person.
- **Decided (2026-12-16):** 1.3 loads a conversation's newest 200 entries, then 200 older ones
  each time the person reaches the top, never splitting a turn's tool box; only entries near the
  screen are drawn. Measured on the dev database: 159 conversations, median 19 entries, 90% under
  58, the longest 580 entries (365 KB) served whole in 0.05 s, so drawing, not loading, is the cost.
  Only the open conversation is loaded; the sidebar keeps reading titles only.
- **Decided (2026-12-16):** an ordinary request times out in the daemon after 30 seconds with a
  clear error; streams and routes with their own longer bound (the marketplace read, 120 s) are
  excluded by name. The client shows "still waiting" after 10 seconds and an error with Retry at
  30 seconds.
- **Decided (Mohammed, 2026-12-16):** requests that need longer get their own bound, named in one
  table the timeout task keeps beside the layer, and the client waits as long as that bound before
  its error. Found in the code today:

  | Request | Bound in Core | Where |
  |---|---|---|
  | Codex marketplace read | 120 s | `core-extensions/src/native_cli.rs` (`CODEX_READ_SECONDS`) |
  | Native plugin install or remove | 90 s | `native_cli.rs` (`change`) |
  | Other native CLI reads (installed list, Claude marketplace) | 15 s | `native_cli.rs` (`run`) |
  | Opening a conversation's session | 20 s setup, more on a cold start | `core-harness/src/sessions.rs` (`setup_wait`) |
  | A language server starting for code tools | 120 s | `codebase/src/watch.rs` (`START_WAIT`) |
  | Streams (SSE) | none, open by design | every `/events` and `/subscribe` route |

  The timeout task re-reads the routes before it sets the table; anything with a Core bound above
  30 s gets that bound plus a margin, never the 30 s default.
- **Decided (Mohammed, 2026-12-16):** a failed or timed-out request can be tried again. A read
  (`GET`) retries by itself once after 2 seconds and then shows Retry. A change never retries by
  itself: it shows Retry, and since a mutating command carries its `CommandId`, a retried change
  is answered once and never applied twice.

---

## 5. Tasks

**Status:** proposed with the decisions above, for Mohammed's approval. On approval the tasks
enter stages as B and F numbers. Each task starts at `AppCore` (`crates/shadows-core/src/app.rs`)
for Core, or the code map for the web, and stops and reports if the named owner is wrong. Each
updates its contract and the code map in the same commit. A new dependency's commit says it is a
library for infrastructure. Web checks per task: the named tests, `npm run typecheck`,
`npm run lint`, `npm run build`, `npx vitest run src/codemap.test.ts src/architecture`.

Order: P1, P2 and P3 are independent. P4 → P5 → P6. P7 → P8. P9 last.

### P1 · Core: an executor thread is refused before anything starts (small)

- **Today:** `core-harness/src/live.rs` starts the adapter (`node`) and only then asks
  `Setups::for_opening` (`setup.rs`), which refuses an executor thread with no attempt
  (`an executor thread opens only for its attempt`). Every refused open starts and kills a process.
- **Change:** move the kind check to the start of the open path, before the spawn, with the same
  error. `for_opening` keeps its check as the second guard.
- **Test:** opening an executor thread that has no attempt answers the same error and spawns
  nothing (the live count and the process spawn log stay unchanged).

### P2 · Core: an ordinary request times out at 30 seconds (small)

- **Change:** a timeout layer in `shadows-http`'s router (`lib.rs`, beside the trace layer)
  answers an ordinary request that runs past 30 s with an `ErrorBody` (`REQUEST_TIMEOUT`, 504).
- **Exceptions, named in one table beside the layer**, each with its own bound plus 10 s: the
  streams (`/api/subscribe`, `/api/projects/{id}/events`, `/api/rechecks/{recheck}/output` and
  P5's stream: none), the Codex marketplace read (120 s), native installs and removals (90 s),
  opening a session (`POST /api/threads/{id}/session`), and code tool reads that wait for a
  language server (120 s). Before setting the table, read every route's Core bound again
  (`Duration::from_secs` in the owning crates) and add any above 30 s.
- **Tests:** a route stub that sleeps past the bound answers 504 with the body; a stream and a
  listed route are not cut at 30 s; the table names only routes that exist (checked against the
  route list).

### P3 · Web: waiting, timeouts and retries (small)

- **Change:**
  - `web/src/app-root.tsx`: the one `QueryClient` gets `retry: 1` with a 2 s delay for queries
    and `retry: 0` for mutations (today queries retry 3 times by default).
  - `web/src/api/transport/index.ts`: each request carries a timeout from the same classes as
    P2 (30 s, or the listed bound plus margin), and a timed-out call becomes a `Problem` the
    screens already know how to show, with Retry.
  - A pending view shows "Still waiting…" after 10 s (`page-pending.tsx` and the shared pending
    states), and an error with Retry when the call fails or times out.
  - A change retried by the person sends the same `CommandId`, so Core answers it once.
- **Tests:** a query that fails retries once after 2 s, then shows Retry; a mutation never
  retries by itself; "Still waiting…" appears at 10 s and not before; a timeout shows Retry; a
  retried change sends the same `CommandId`.

### P4 · Web: one stream holder per browser (medium)

- **Change:** `web/src/stream/thread-registry.ts` already shares one connection per key inside a
  tab. Lift the holder into a `SharedWorker` (`web/src/stream/stream-worker.ts`, a module worker
  Vite builds): tabs ask the worker for `thread:<id>` and `project:<id>`, the worker opens each
  key once, keeps its last `seq`, and fans frames out; a tab's frames arrive exactly as from its
  own `EventSource` today, so the reducers in `thread-stream.ts` do not change. A key closes
  when its last tab lets go; the worker closes with the last tab. Where `SharedWorker` is missing
  the registry connects per tab as today.
- **Tests:** two tabs (two worker ports in the test) on one thread open one connection; the
  second tab gets the replay from the worker's `seq`; closing one tab keeps the other live;
  closing both closes the connection; the fallback path is today's.
- **Live check:** four tabs on one conversation, a fifth request answers at once (the 1.1
  reproduction).

### P5 · Core: one stream for many subscriptions (medium)

- **Change:** the Events service, which owns `subscribe` and `subscribe_project`, gains a
  multiplexed subscription: `GET /api/streams?client=<id>` opens one SSE, and
  `POST /api/streams/{client}/subscriptions` adds or drops `{thread_id, after}` and
  `{project_id, after}`. Every frame carries its subscription key; each subscription replays
  from its own `after`, then `caught-up`, then live, exactly as its single route does. The
  single routes stay for the fallback and for other clients. Owner: the Events service and
  `shadows-http/src/sse.rs`.
- **Tests:** two subscriptions on one stream each replay and go live independently; dropping one
  stops only its frames; an unknown client answers 404; a reconnect with each `after` loses and
  repeats nothing.

### P6 · Web: the worker uses the one stream (medium)

- **Change:** the P4 worker opens P5's stream once and adds or drops subscriptions as tabs come
  and go, routing frames by key to the same subscribers.
- **Tests:** six tabs on six different conversations hold one connection; a dropped tab's
  subscription is removed on the daemon.
- **Live check:** six tabs on six conversations, a seventh request answers at once.

### P7 · Core: a conversation is read in pages (medium)

- **Today:** `Threads::entries` (`core-threads/src/lib.rs`) returns the whole conversation, and
  the client refetches the whole of it each time an entry is added during a turn
  (`web/src/stream/use-thread-stream.ts` invalidates the entries query): a 580-entry
  conversation is 560 KB per refetch.
- **Change:** `GET /api/threads/{id}/entries` takes `before=<ordinal>` and `limit` (default
  and max 200) and answers the newest entries before that ordinal, widened so a turn's tool calls
  are never split, with `has_more`. `around=<ordinal>` answers the page holding that entry, for a
  hash link to an old entry. With no parameters it answers the newest page.
- **Tests:** paging walks a 580-entry fixture back to the start with no gap or repeat; a page
  boundary inside a turn's tool run widens to the whole run; `around` holds its entry; ordering
  is by ordinal.

### P8 · Web: the conversation draws only what is near the screen (large)

- **Change:**
  - The entries query becomes paged: newest page first, older pages when the person reaches the
    top, the page holding a hash link's entry when one is followed. A new entry during a turn
    refetches the newest page only.
  - `messages.tsx` draws a virtualised list (`@tanstack/react-virtual`, a new dependency, a
    library for infrastructure) with measured row heights, so long replies, open tool boxes and
    images keep their place.
  - The scroll-follow rules move into one owner with the jump-to-latest button, taking in
    [2026-12-16-jump-to-latest.md](2026-12-16-jump-to-latest.md) Task 1 (pin boundary, smooth
    jump, manual scroll wins, hash link first), adapted to the virtual list.
- **Tests:** the jump-to-latest plan's tests, plus: reaching the top loads the older page once
  and keeps the reader's place; a hash link to an entry three pages back lands on it; a
  580-entry fixture mounts far fewer rows than entries; a new entry during a turn refetches the
  newest page only.
- **Live check:** the 580-entry Rasid conversation opens, scrolls to its start and back, and
  follows a live turn.

### P9 · Checks: performance and unused dependencies (small)

- A repeatable check, written up as evidence: load time and memory of the 580-entry
  conversation, and requests answering with six tabs open, before P4 and after P8.
- `cargo machete` and `npx knip` run once by hand; what they find is removed or recorded. They
  join CI only if they find something.
