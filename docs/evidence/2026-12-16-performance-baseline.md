# Performance baseline: conversations and many tabs

Dated fact, not authority. Packet P0 of the performance plan, `docs/frontend/plans/2026-12-16-performance.md` at `1e566ff`.

- **Measured:** 2026-12-18, Windows 11, Chrome 158.0.8127.37 headless through `playwright@1.64.1`.
- **Commit:** `612f3491`. The runner records the commit it ran on in its results, so the
  numbers are from the work tree at that commit plus this packet's uncommitted files.
- **Setup:** the debug `shadows` binary, built without test hooks, ran `serve` on a disposable
  data directory and free ports. `fake-acp` was its Node, adapter and harness. The web was built
  with `vite build` and served by `vite preview`.
- **Repetitions:** 5 per case, each in a fresh browser context. A timeout counts as a failure.

Commands, from the root:

```sh
npm ci --prefix web/performance
node --test web/performance/measure.test.mjs        # 2 pass: fixture read back, cleanup
node web/performance/measure.mjs --phase baseline   # the matrix below
```

## Opening a conversation cold

The conversations were seeded by `seed_performance`. The 580-, 1,000- and 10,000-entry
conversations each hold a run of 350 tool calls. Times are in ms and sizes in bytes, as
median / worst.

| Entries | First visible entry | Long tasks (count, total ms) | DOM rows | JS heap | Bytes fetched |
|---|---|---|---|---|---|
| 19 | 489 / 562 | 4, 314 / 400 | 19 | 15.6 MB / 16.0 MB | 37,583 / 43,073 |
| 200 | 565 / 584 | 5, 664 / 677 | 200 | 21.7 MB / 21.9 MB | 314,911 / 352,968 |
| 580 | 656 / 677 | 5, 711 / 728 | 231 | 23.1 MB / 23.1 MB | 422,518 / 437,751 |
| 1,000 | 864 / 867 | 7–8, 1,416 / 1,435 | 651 | 35.7 MB / 35.8 MB | 700,926 / 700,926 |
| 10,000 | 6,025 / 6,296 | 14, 19,413 / 20,181 | 9,651 | 298.2 MB / 298.2 MB | 15,276,156 / 15,277,438 |

Requests per route, one opening of the 10,000-entry conversation:

- `GET /api/threads/{id}/entries`: 3 requests, 13,361,586 bytes (the whole array, 3 times).
- `GET /api/subscribe`: 1,896,503 bytes of replay.
- `GET /api/projects/{id}/threads`: 4 requests.
- Every other route: 1–2 requests, each under 2 KB.

At 19 entries the entries route is fetched once (19,934 bytes). The DOM holds every entry except
the folded tool run, which renders as 1 row: 580 entries give 231 rows, and 10,000 give 9,651.

## Chrome's queue for `GET /api/projects`

| Case | Result |
|---|---|
| 1 window | queue 0.5 / 0.7 ms, total 3.1 / 4.1 ms |
| 4 windows on one conversation | 5 of 5 failed: a later window never showed its first entry within 60 s |
| 6 windows | 5 of 5 failed, as with 4 windows |
| 10 tabs opened within 2 s | 5 of 5 failed: the GET was not answered within 30 s |
| 6 windows, 5 then minimized past the 30 s grace | 5 of 5 failed before the minimizing: a window never loaded, as with 4 windows |

The browser stops loading from 4 windows onward. The cause is not assigned here: P0 measures
and does not diagnose. The runner records the queue wait for the request it makes itself. It
does not record which requests held the connections; the next phase's comparison has to read
that from the JSON runs.

## A live turn of 100 appends

The `fake-acp` prompts `perf-burst-100` and `perf-spaced-100` ran on an open conversation.
Each turn appended 101 entries: the person's message and 100 tool calls, confirmed through
`GET /entries`.

| Turn | Duration (ms) | Bytes fetched | `GET /entries` requests | Long tasks |
|---|---|---|---|---|
| burst of 100 | 5,734 / 7,749 | 18.5 MB / 30.9 MB | 104 | 1–2, 1,661 / 1,861 ms |
| 100 spaced 100 ms apart | 18,467 / 19,850 | 49.5 MB / 62.0 MB | 104 | 1, 61 / 67 ms |

Limits of these numbers:

- The live conversation is the same across the 10 turns, so each turn starts 101 entries longer
  than the one before. The worst case is the last turn.
- The bytes count the requests started during the turn. They leave out the SSE stream that was
  already open, so the stream's frames are not in them.

## Records

The runner writes `web/performance/results/baseline-<time>.json`, with every run's routes, and
a `.md` table. `results/` is ignored by git; the numbers above were copied from
`baseline-2026-12-18T18-37-42-598Z`.

## After P11 (2026-12-19)

Every tab shares one event connection through a SharedWorker (F-192). Chrome headless, a
disposable daemon behind a counting proxy (the worker's requests do not appear in a page's
network log, so the proxy counts `GET /api/streams`), 3 repetitions per case, each in a fresh
context. The proxy script was kept outside the repository.

| Case | Runs passing | Stream requests (all tabs) | Open streams at most | Slowest `GET /api/projects` |
|---|---|---|---|---|
| 1 window | 3 of 3 | 1 | 1 | 5 ms |
| 6 windows | 3 of 3 | 1 | 1 | 4 ms |
| 10 tabs opened within 2 s | 3 of 3 | 1 | 1 | 31 ms |
| 6 windows, 5 made hidden | 3 of 3 | 1 | 1 | 9 ms |

Limits of these numbers:

- Headless Chrome kept every minimized window `visible` (the same reason the baseline's hidden
  case failed 5 of 5), so the hidden tabs were made hidden by the page's own
  `visibilitychange` path: the page's `visibilityState` was overridden and the event
  dispatched. With 5 tabs hidden for 8 s, 1 stream stayed open for the visible tab; closing it
  left 0 open, so the 5 hidden tabs had released their keys.
- The matrix runner (`measure.mjs`) was not rerun in full: it asserts none of these counts.
