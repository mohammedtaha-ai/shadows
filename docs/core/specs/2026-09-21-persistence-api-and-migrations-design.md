# Section 5 — Persistence Model and API

> Part of the [Shadows design specification](./README.md). Section numbers are
> stable across files, and every `§x.y` reference resolves through the ownership
> map there — many of them point into a different file.

## 5.1 Concrete Storage

`Storage` is one concrete struct in `crates/core-db/src/lib.rs`: a reader pool, one
write connection and a committed-sequence watch. `Storage::reader()` hands a
service store the reader pool; writes go through its transaction.

No `Database` trait, no generic `Repository<T>`, and no trait per entity in v1.

SQLx types are private to `core-db` and each service crate's `store`; the
architecture ratchet lists the transaction-local `*_in` exceptions.

`core_db::StorageError` is mapped to `CoreError` once (`crates/shadows-core/src/error.rs`),
and each adapter maps `CoreError` to its own shape.

## 5.2 External vs internal writes

```rust
enum WriteOrigin {
    External(CommandContext),

    Internal {
        actor: ActorRef,
        causation: Option<CausationRef>,
        correlation_id: Option<CorrelationId>,
    },
}
```

External:

```text
CommandRecord
+ DB-enforced idempotency
+ command-kind/request-fingerprint equality check on replay
```

Internal:

```text
no CommandRecord
+ stable caller-generated entity identity when retryable
+ CAS/unique invariants
+ provenance
```

Storage does not interpret generic business commands.

## 5.3 Stable identity for internal creates

For any retryable internal durable creation, the owning application module generates the entity ID **before** calling storage.

Example:

```rust
struct NewOperation {
    id: OperationId,
    kind: OperationKind,
    // ...
}
```

A retry uses the same ID.

This prevents:

```text
commit succeeds
response is lost
caller retries
new random UUID creates duplicate logical work
```

## 5.4 Causation

```rust
enum CausationRef {
    Operation(OperationId),
    Command(CommandRef),
    Workflow(WorkflowId),
    Runtime(RuntimeInstanceId),
}
```

Do not invent fake operations solely to obtain a causation ID.

## 5.5 Representative storage capabilities

The names below are representative, not the code's. The groups for decisions,
research, verification, workflow dispatch and the thread snapshot are not built.

### External idempotent

```text
create_project
create_planning_thread
close_planning_thread
create_workflow_draft
supersede_workflow
start_workflow_dispatch_from_command
transition_workflow_from_command
create_operation_from_command
```

For artifacts that can be written by external or internal actors:

```text
append_thread_entry(origin, ...)
record_research(origin, ...)
propose_decision(origin, ...)
transition_decision(origin, ...)
```

### Internal

```text
create_internal_operation
mark_operation_started
mark_operation_completed
mark_operation_failed
mark_operation_cancelled
mark_operation_interrupted

begin_workflow_dispatch_internal
complete_workflow_dispatch
fail_workflow_dispatch

create_agent_invocation
attach_native_session_id
record_verification_run
record_verdict
register_runtime_instance
```

### Reads

```text
get_project
load_planning_thread
list_threads_for_project

list_thread_entries
load_thread_snapshot

get_workflow
list_workflows_for_thread

search_research
list_research_for_project

get_operation
list_operations_for_thread

list_invocations_for_operation
get_verdict
get_runtime_instance

find_orphaned_operations

read_events_after
current_cursor
```

The exact Rust method list may be refined during implementation, but the semantic boundaries above are fixed.

## 5.6 No public append_event

Durable events are appended only inside use-case transaction bodies.

Public journal API is read-oriented:

```text
read_events_after
current_cursor
subscribe_after
```

A raw public `append_event` would allow event/state divergence.

## 5.7 Thread snapshot vs agent context

Not built: no `ThreadSnapshot` exists, and entries are read unpaged (§2.10).

`ThreadSnapshot` is authoritative resync state, not the prompt sent directly to an agent.

Conceptually:

```rust
struct ThreadSnapshot {
    thread: PlanningThread,
    as_of_cursor: EventCursor, // project-scoped, same read TX

    recent_entries: Page<ThreadEntry>,
    relevant_decisions: Page<DecisionSummary>,
    current_workflows: Vec<WorkflowSummary>,
    relevant_research: Page<ResearchSummary>,
    recent_operations: Page<OperationSummary>,
    active_invocations: Vec<AgentInvocationSummary>,
    verification_summary: VerificationSummary,
}
```

The snapshot is a bounded authoritative resync view, not a dump of project
history. Every collection has an explicit maximum size, and all included rows
plus the **project-scoped `as_of_cursor`** come from one consistent read
transaction.

Historical detail is loaded through separate paginated APIs. Continuation
tokens use stable ordering keys and are bound to an `as_of_cursor`/revision
when repeatable historical paging is promised; otherwise the API explicitly
documents that it reads current state and may drift.

The Context Compiler derives role-specific `AgentContext` from durable truth under token/scope/budget constraints.

## 5.8 Versions

A protocol is the contract between two parts. Its version is a whole number that rises only
when the contract breaks; an addition old readers ignore keeps the number. Core serves `api`
(every `/api/…` route, its bodies and errors), `events` (the per-key streams and their frames),
`streams` (the multiplexed stream), `entry_pages` (paged conversation reads) and
`external_wait` (`POST /api/external/task-wait`). The hook ↔ sidecar (`hook`, the
line's `v`) and desktop ↔ sidecar (`sidecar`, the `hello` method) protocols are checked by
their own pairs, not announced by Core. MCP, the database's migrations and the CLIs'
transcripts are not ours to number. (Mohammed, 2026-12-16; plan
`docs/backend/plans/2026-12-16-versions-and-releases.md` at `1e566ff`.)

1. Each protocol's number is one constant in its owner's code; Core's live in `shadows-http`
   (`version.rs`). The web never types them: its `gen:api` writes the numbers it was built
   against from `api/openapi.json` `info.x-shadows-protocols`.
2. Core announces them at `GET /api/version`, in every mode:
   `{"product":"shadows","core":"<version>","protocols":{"api":[1],"events":[1],"streams":[2],"entry_pages":[1],"external_wait":[1]}}`.
3. One version at a time, for now: each list holds only the current version. A part keeps
   serving the previous one only once parts update separately; a list then holds two numbers
   and the tests run both. A number is never announced without code that serves it.
4. A client reads `GET /api/version` once per daemon origin and again whenever its
   connection to Core comes back:

   | What it finds | What it does |
   |---|---|
   | `/api/version` answers 404 (a Core from before versions) | says plainly that the service is older than this window, and to update or restart; makes no other call |
   | `api` and `entry_pages` shared | starts normally |
   | `streams` not shared | uses the per-key streams |
   | `entry_pages` not shared | says plainly that the service is older than this window, and to update or restart; makes no other call (the web reads every conversation in pages and keeps no array-route fallback: web and Core ship together. Mohammed, 2026-12-19) |
   | `api` not shared | says plainly that the service is older or newer than this window, and to update or restart; makes no other call |
   | Core unreachable | the existing reconnect, then reads the versions again |

5. A breaking change cannot slip by: CI compares the generated `api/openapi.json` with `main`
   with `oasdiff`; a breaking diff without a raised `api` number fails the build. Frame
   fixtures in `stream_frames` hold `events` the same way. The checker finds breaks; only
   tests prove a version is served.
6. The multiplexed stream's first `ready` frame repeats its version, so a client confirms the
   protocol on the connection it uses.

A request that names a version Core does not serve (today: a task-wait body's `protocol`) is
400 `PROTOCOL_UNSUPPORTED` with the versions it does serve in `supported`; an absent
`protocol` is version 1.

## Bounded history

Protocol `entry_pages` 1 adds GET /api/threads/{id}/entries/page with limit 1–200
(default 200) and one optional exclusive before or after cursor or inclusive around
target. Items are ascending. The two edge flags and nullable head_ordinal refer to the
same read snapshot. Invalid windows return 400. Missing targets return 404.
GET /api/threads/{id}/entries/{entry_id} returns the same projection scoped to that thread.
The original array route remains complete, including retained history after removal.

## Multiplexed subscriptions

Protocol `streams` 2 requires `view`; 1 had none. GET /api/streams returns a ready event with version
and connection_id. PUT /api/streams/subscriptions supplies connection_id, revision
and subscriptions (kind, id, view, generation, after). Exact retries return the same revision.
Unknown connections return 404, invalid sets 400 and revision conflicts 409. Frames
carry kind, id, view, generation, event and the legacy data string. Ping every 15 seconds.
The output queue holds 128 events. A blocked send releases the lease after 10 seconds.

Events owns a random, origin-bound lease per client connection. Revisioned replacement
validates up to 256 subscriptions, each a unique (key, view) of a thread, project or
recheck, before changing the set. `view` is a client-chosen safe integer
(0..=2^53-1), so one connection can follow one key from two positions.
Readers retain their original cursor until their generation changes. Each buffers at
most 64 deliveries and gets one turn per round. Disconnect releases readers only.
The original durable replay and caught-up contract applies separately to each key.

## 5.9 Request deadlines

Every `/api` request has a deadline, set once per route by method and matched template in
`shadows-http` (`deadline.rs`). The streams, `POST /api/external/task-wait` and `/mcp` are
bounded by their own protocols. A `Read` may be dropped at its deadline; a `Finish` keeps its
work under its owner and only gives up the answer. Defaults are `Read(30)` for `GET` and
`Finish(30)` otherwise; every route that may open a session is `Finish(60)`; the native
extension reads `Read(130)`, native changes `Finish(100)`, native reconcile and code refresh
`Finish(130)`. The OpenAPI document gives each bounded operation `x-shadows-timeout-ms`, the
client's deadline (server deadline + 5 s), and a 504 `ErrorBody` (`REQUEST_TIMEOUT`, "The
request timed out."); a `Finish` operation also a 503 `ErrorBody` (`REQUEST_BUSY`) with
`Retry-After`, which CORS exposes. (Request:
`docs/shared/requests/2026-12-16-performance-deadlines.md` at `1e566ff`; plan
`docs/frontend/plans/2026-12-16-performance.md` at `1e566ff`, P2a and P2b.)

---

# Section 7 — Migrations


Use SQLx official migration machinery.

The first Windows profiles database applied migration 0029 with CRLF bytes
before Git normalized the file to LF. When its recorded checksum exactly matches
the CRLF variant of the embedded canonical 0029 SQL, supply that source to SQLx
for validation. Do not rewrite the applied checksum or rerun the migration.
Fresh databases use canonical LF. All other source/checksum differences still
fail SQLx validation. `crates/core-db/src/embedded_migrations.rs` owns this source selection;
`crates/core-db/tests/profile_migration.rs` covers preservation and strict refusal.

Migrations are numbered per feature, `0001_milestone0.sql` onward; a table arrives
with the feature that writes it, and there are no placeholder migrations (§16.9).

Do not create a custom migration runner.

Before the first migration a database has not had, `Storage::open` copies the database beside
itself (`<its name>.at-<the migration it stood at>`, the three latest kept): a migration has
no way back, and an older program refuses the database it leaves. Without the copy the upgrade
does not begin. To go back, the person stops the program, and puts the copy in the database's
place, without the `-wal` and `-shm` files beside it.

Required migration tests:

```text
fresh -> latest
supported old fixture -> latest
failed migration safety
concurrent startup
```

Built: fresh to latest, old fixture to latest and refusal. Not built: concurrent
startup.
---
