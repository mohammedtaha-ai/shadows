# Request deadlines and timeout failures

- Status: accepted (the performance plan was approved by Mohammed, 2026-12-18)
- Asked by: Masada, 2026-12-18
- Screen: [performance plan](../../frontend/plans/2026-12-16-performance.md), P3a and P3b (F-183, F-184)
- Built by: P2a and P2b (B-299, B-300); the web side waits for both.

## Need

Every request the web makes has a deadline. After 10 s the screen says it is still waiting;
at the deadline it stops waiting and says so plainly. A read may be retried once after 2 s; a
change is never retried on its own, and the person is shown how to check whether it applied.
The web must learn each operation's deadline from the API document, never from a number
typed in the client.

## Fields

| Call | Sends | Gets back |
|---|---|---|
| every bounded `/api` operation in `api/openapi.json` | — | the operation's `x-shadows-timeout-ms`: the **client** deadline in ms (server deadline + 5 s) |
| a bounded operation that ran past its server deadline | — | 504 `ErrorBody { code: "REQUEST_TIMEOUT", message: "The request timed out." }` |
| a `Finish` operation when the work pool is full | — | 503 `ErrorBody { code: "REQUEST_BUSY" }` with `Retry-After` (exposed through CORS) |
| streams, `POST /api/external/task-wait`, `/mcp` | — | no `x-shadows-timeout-ms`: their own protocols bound them |

The server deadlines per route are the table in P2a: `Read(30)`, `Finish(30)`, `Finish(60)`
for every route that opens a session (including `POST /api/threads/{id}/queue`), and the native-extension and code-refresh exceptions.

## Errors

| When | The screen shows |
|---|---|
| 10 s without an answer | "Still waiting…" beside the action, the action stays cancellable |
| `REQUEST_TIMEOUT` on a read | one retry after 2 s, then "Shadows did not answer in time" with Retry |
| `REQUEST_TIMEOUT` on a change | "This may still finish." and a check of the command's receipt; never a second send |
| `REQUEST_BUSY` | "Shadows is busy" and Retry after `Retry-After` seconds |
| the person cancels | no error line; the request is aborted |

## Backend answer

As asked. `shadows-http` owns the deadline table (`deadline.rs`) and the two failures; Core
services are unchanged except `ErrorCode::RequestTimeout` and `ErrorCode::RequestBusy` in
`shadows-core`. A timed-out `Finish` request keeps running under its owner (P2b), bounded by
the 32 and 8 slot pools.

## Frontend reply

Accepted.
