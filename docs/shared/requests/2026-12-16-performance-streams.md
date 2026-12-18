# One multiplexed stream per tab

- Status: accepted (the performance plan was approved by Mohammed, 2026-12-18)
- Asked by: Masada, 2026-12-18
- Screen: [performance plan](../../frontend/plans/2026-12-16-performance.md), P6 (F-185)
- Built by: P5a and P5b (B-301, B-302), after the protocol versions (B-307); the web side waits for both and for F-191.

## Need

A tab opens one stream and carries every subscription it needs on it: the project, the open
conversation, the dock's threads and a running check. Opening a fifth tab must not starve the
browser's six connections. Each subscription keeps its own replay cursor, so switching
conversation or reconnecting never duplicates or loses text.

## Fields

| Call | Sends | Gets back |
|---|---|---|
| `GET /api/version` | — | `protocols.streams: [1]` once this lands; without it the web keeps the per-key routes |
| `GET /api/streams` (SSE) | — | first event `ready` `{version: 1, connection_id: string}` (a fresh UUIDv4 per connection) |
| `PUT /api/streams/subscriptions` | `{connection_id, revision, subscriptions: [{kind: "thread"\|"project"\|"recheck", id, generation, after}]}` | `{revision}` |
| SSE event `frame` | — | `{kind, id, generation, event, data}`; `data` is the exact string the old EventSource listener received |
| SSE event `ping` | — | `{}` every 15 s |

Rules: the PUT replaces the whole desired set atomically; revision and generation start at 1;
a recheck's `after` is 0; at most 64 keys; duplicate keys are invalid; an identical retry at the
same revision answers the original `{revision}`; an empty set releases everything. A new
generation is a new subscription; frames of an older generation are dropped. Closing the
stream never stops a turn. The old per-key routes stay as protocol `events` 1.

## Errors

| When | The screen shows |
|---|---|
| PUT with a stale revision, or a changed body at the same revision | 409; the web resends its current set with the next revision |
| unknown or expired `connection_id` | 404; the web reopens the stream and resubscribes |
| malformed set or more than 64 keys | 400, the set unchanged; a client defect, logged |
| a per-key `subscription-error` frame | that view's own error line; other keys keep streaming |
| control from another origin | refused by the existing origin guard |

## Backend answer

As asked. Core Events owns the connection's subscription set and replay (`core-events`,
`multiplex.rs`); `shadows-http` serves the SSE and the PUT and reuses the one frame encoder
of the existing streams. No database row: the set lives with the connection.

## Frontend reply

Accepted.
