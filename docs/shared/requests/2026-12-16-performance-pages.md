# A conversation's entries in pages

- Status: accepted (the performance plan was approved by Mohammed, 2026-12-18)
- Asked by: Masada, 2026-12-18
- Screen: [performance plan](../../frontend/plans/2026-12-16-performance.md), P8a and P8b (F-186, F-187)
- Built by: P7 (B-303), after the protocol versions (B-307); the web side waits for it.

## Need

Opening a conversation reads its last 200 entries; scrolling up reads the 200 before; a live
turn reads only what is new; a link to an old entry reads the page around it. An old card
whose state changes (an approval answered, a design target resolved) is read again by its id
alone. The web never refetches the whole conversation during a turn.

## Fields

| Call | Sends | Gets back |
|---|---|---|
| `GET /api/version` | — | `protocols.entry_pages: [1]` once this lands; without it the web reads the whole array |
| `GET /api/threads/{id}/entries/page` | query `limit` (1–200, default 200) and at most one of `before` (exclusive), `after` (exclusive), `around` (inclusive) ordinal | `EntryPage {items: ThreadEntry[], has_older: boolean, has_newer: boolean, head_ordinal: number\|null}`, ascending ordinal |
| `GET /api/threads/{id}/entries/{entry_id}` | — | the projected `ThreadEntry` of that thread |
| `GET /api/threads/{id}/entries` | — | unchanged: the whole array, for old clients |

An empty conversation answers `[]` with both flags false and a null head. The static `page`
path wins over the dynamic entry id. Every cursor belongs to one thread.

## Errors

| When | The screen shows |
|---|---|
| `around` names an ordinal that does not exist | 404; the link opens at the newest page with "That message is no longer here" |
| invalid selector or range (two selectors, limit out of range) | 400; a client defect, logged |
| an entry id from another thread | 404; the card keeps its last state |

## Backend answer

As asked. Core Threads owns the ordinal reads (`core-threads`, `page.rs` and its store);
`shadows-http` translates them in `entry_pages.rs`. The array route and other readers'
response types do not change.

## Frontend reply

Accepted.
