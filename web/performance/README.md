# web/performance

Isolated browser fixtures, runner and assertions for the conversation and
multi-tab performance baselines ([plan](https://github.com/mohammedtaha-ai/shadows/blob/1e566ff/docs/frontend/plans/2026-12-16-performance.md), P0).
This is a measurement tool, not part of the web build or its tests.

## What it runs

Everything runs on a disposable data directory under `target/tmp/perf-*` and free
ports. It never uses the person's daemon (4318), dev web (5173) or database.

1. `cargo build` builds the `seed_performance` example, `fake-acp` and, last, the
   `shadows` binary without test hooks.
2. `seed_performance` creates the project and the synthetic conversations of 19,
   200, 580, 1,000 and 10,000 entries through `AppCore` and the Threads service's
   own append. It also creates one empty thread for the live turns.
3. `shadows serve` runs on that database, with `fake-acp` as its Node, adapter and
   harness. The live turns send the prompts `perf-burst-100` and `perf-spaced-100`.
4. The web is built with `VITE_SHADOWS_URL` pointing at that daemon, and served
   by `vite preview`.
5. Chrome runs headless through `playwright@1.64.1`, with one fresh context per case.
   It is the installed Chrome when present, else Playwright's Chromium.

Every process, page and context is closed in `finally`, and the data directory is
then removed. Set `PERF_KEEP=1` to keep it, with the daemon's and web's logs.

## Commands

From the repository root, after `npm ci --prefix web/performance`:

```sh
node --test web/performance/measure.test.mjs            # the fixture, the cleanup and the comparison
node web/performance/measure.mjs --phase baseline       # the matrix, 5 repetitions
node web/performance/measure.mjs --phase candidate \
  --baseline web/performance/results/baseline-<time>.json   # the matrix, then the verdict
node web/performance/acceptance.mjs <candidate.json> <baseline.json>   # the verdict alone
```

`PERF_BIN_DIR` names a folder holding copies of `shadows`, `fake-acp` and
`seed_performance`: the binaries are then used as they are and not built, so a daemon
running from `target/debug` cannot block the link.

The matrix writes `results/<phase>-<time>.json` (every run) and `.md` (median and
worst per metric) here, and prints the table. A case that times out is kept as a
failure. A failed baseline is allowed; an incomplete one exits non-zero.

## The matrix

- Opening each conversation cold: first visible entry, bytes and requests per route,
  long tasks, DOM rows (`[data-entry-kind]`), and the JS heap after settling.
- The time a `GET /api/projects` waits in Chrome's queue, from Chrome's network
  timing (the first probe), then 30 probes in all: their 95th percentile and how many
  did not answer in time. It is measured with 1, 4 and 6 windows open on a
  conversation, with 10 tabs opened within 2 s, and with 5 of 6 windows hidden past the
  hidden-page grace. Headless Chrome keeps a minimized window visible, so the case sets
  `hidden` on the page and dispatches `visibilitychange`, which is what the page's own
  handling reads.
- The event connection, counted by a pass-through in front of the daemon (the shared
  worker's requests are not in a page's network log): `GET /api/streams` requests across
  all tabs, the most open at once, the connections open at the end, and the control
  `PUT`s apart. The 6-window and 10-tab cases fail unless there is exactly one request.
- Reading an older conversation upward: the first visible entry's place before and after
  the page above arrives (`anchorDriftPx`), for the 580, 1,000 and 10,000 conversations.
- The daemon restarted under 3 open tabs: they reconnect without a loop, one connection
  open at the end.
- One live turn with a burst of 100 tool calls, and one with 100 calls 100 ms
  apart. For each: bytes and requests fetched during the turn, and its long tasks.

## The verdict

`compare(baseline, candidate)` in `measure.mjs` refuses a candidate from another
fixture seed, viewport, build mode or browser major (a baseline written before the
fixture was recorded is read as seed `perf-v1`, 1280x900, debug), a baseline scenario
that is missing or failed, and any of these: a durable entry the page never received or
received twice, a connection left open after every page closed, an anchor drift over 2 px,
a whole-array entries read after mount, more than one event connection for the browser, a
probe that did not answer, a probe p95 of 1 s or more. A figure that was not measured is
missing, never zero. A median more than 10% above the baseline is listed for a rerun, not
refused. The candidate's `acceptance` figures are the worst over every run.
