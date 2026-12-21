# Performance results, baseline against candidate (2026-12-19)

Dated fact, not authority. Plan: `docs/frontend/plans/2026-12-16-performance.md` at `1e566ff` (P10). Baseline: `612f3491` (`docs/evidence/2026-12-16-performance-baseline.md`). Candidate: `12526d20` with the P10 runner changes, 5 repetitions per case, Chrome 158.0.8127.37 headless (baseline 158.0.8127.37), debug daemon built from the same tree, copies of the `target/debug` binaries, a disposable data directory, the `fake-acp` provider and no real user text. The numbers files are `web/performance/results/candidate-2026-12-19T00-30-37-117Z.json` (ignored by Git).

The verdict of `node web/performance/measure.mjs --phase candidate --baseline …`: **accepted**. Required outcomes: missing durable entries 0, duplicate entries 0, connections open after every page closed 0, anchor drift 0 px, whole-array entry reads after mount 0, event connections for the browser 1, probe timeouts 0, probe p95 at worst 212 ms (limit 1000).

## Opening a conversation cold

| Conversation | First entry ms, baseline | candidate | DOM rows, baseline | candidate | Heap, baseline | candidate | Bytes, baseline | candidate |
|---|---|---|---|---|---|---|---|---|
| 19 | 489 (worst 562) | 602 (worst 809) | 19 (worst 19) | 10 (worst 10) | 15.6 MB | 13.5 MB | 38 KB | 45 KB |
| 200 | 565 (worst 584) | 566 (worst 607) | 200 (worst 200) | 10 (worst 10) | 21.7 MB | 13.4 MB | 315 KB | 123 KB |
| 580 | 656 (worst 677) | 595 (worst 619) | 231 (worst 231) | 10 (worst 10) | 23.1 MB | 13.7 MB | 423 KB | 112 KB |
| 1000 | 864 (worst 867) | 600 (worst 657) | 651 (worst 651) | 10 (worst 10) | 35.7 MB | 13.7 MB | 701 KB | 110 KB |
| 10000 | 6025 (worst 6296) | 643 (worst 708) | 9651 (worst 9651) | 10 (worst 10) | 298.2 MB | 14.3 MB | 15276 KB | 111 KB |

Mounted rows are bounded (10 at 1280x900) whatever the conversation's size; the 10,000-entry conversation opens in about 0.7 s instead of about 6 s and its heap is 14 MB instead of 298 MB. The 19-entry conversation is the one figure that got worse: its first entry took about 100 ms longer (489 to 602 ms median) and it transferred about 7 KB more, in each of the repeated runs (the runner lists it as above 110% of the baseline). It was not investigated here.

## Tabs, the event connection and recovery

| Case | Baseline runs failing | Candidate runs failing | GET /api/streams requests (all tabs) | Open at most | Control PUTs | Probe p95 ms (worst run) | Probe timeouts |
|---|---|---|---|---|---|---|---|
| projects GET, 1 visible | 0 of 5 | 0 of 5 | 1 | 1 | 1 | 5 | 0 |
| projects GET, 4 visible | 5 of 5 | 0 of 5 | 1 | 1 | 8 | 5 | 0 |
| projects GET, 6 visible | 5 of 5 | 0 of 5 | 1 | 1 | 12 | 5 | 0 |
| projects GET, 10 tabs in 2 s | 5 of 5 | 0 of 5 | 1 | 1 | 19 | 212 | 0 |
| projects GET, 5 hidden after grace | 5 of 5 | 0 of 5 | 1 | 1 | 17 | 7 | 0 |
| daemon restart under 3 tabs | not in baseline | 0 of 5 | 1 | 1 | 1 | n/a | n/a |

The baseline's 4, 6, 10-tab and hidden cases failed in 5 of 5 runs; they now pass in 5 of 5. The 10-tab case has the slowest probes (p95 about 0.2 s while ten pages load). The hidden case makes five tabs hidden through the page's own `visibilitychange` handling (headless Chrome keeps minimized windows visible); one connection stays open for the visible tab. The restart case kills the daemon under three open tabs and restarts it on the same database and port: after 15 s one connection is open and one reconnect request was made.

## Live turns

| Live turn | Bytes, baseline | candidate | Long task ms, baseline | candidate | Missing entries | Duplicate entries | Whole-array reads |
|---|---|---|---|---|---|---|---|
| live turn, burst of 100 | 18480 KB | 79 KB | 1661 | 56 | 0 | 0 | 0 |
| live turn, 100 spaced | 49538 KB | 90 KB | 61 | 0 | 0 | 0 | 0 |

## Not covered

- The runner uses the fixture server only: it proves browser behavior, not provider behavior. The real `shadows serve` acceptance with a real provider, a user-authorized long reply, Stop, an approval, role switching and the installed desktop WebView fallback were not run.
- Not measured here: the 201-entries-while-offline and old-card-resolution scenarios (covered by unit tests, `refresh.test.tsx`, `streamed-reply.test.tsx`), the 350-tool run in a narrow dock, RTL, touch, reduced motion and both themes, a daemon without `streams` (the fallback count), and the deadline-failure row.
- A visual check of the floating button and the large-box rows in a real browser was not made.
- The full branch gate and the whole-branch review were not run.
