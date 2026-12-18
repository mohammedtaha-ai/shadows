# web/performance

Isolated browser fixtures, runner and assertions for the conversation and
multi-tab performance baselines ([plan](../../docs/frontend/plans/2026-12-16-performance.md), P0).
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
node --test web/performance/measure.test.mjs            # the fixture and cleanup
node web/performance/measure.mjs --phase baseline       # the matrix, 5 repetitions
```

The matrix writes `results/<phase>-<time>.json` (every run) and `.md` (median and
worst per metric) here, and prints the table. A case that times out is kept as a
failure. A failed baseline is allowed; an incomplete one exits non-zero.

## The matrix

- Opening each conversation cold: first visible entry, bytes and requests per route,
  long tasks, DOM rows (`[data-entry-kind]`), and the JS heap after settling.
- The time a `GET /api/projects` waits in Chrome's queue, from Chrome's network
  timing. It is measured with 1, 4 and 6 windows open on a conversation, with 10
  tabs opened within 2 s, and with 5 of 6 windows minimized past the 30 s
  hidden-page grace.
- One live turn with a burst of 100 tool calls, and one with 100 calls 100 ms
  apart. For each: bytes and requests fetched during the turn, and its long tasks.
