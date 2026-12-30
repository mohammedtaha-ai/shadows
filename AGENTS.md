# Shadows

Local-first AI orchestration: planning, workflow, context, execution and
verification, run by one local binary (`shadows serve`) with a React client.
Rust 1.94+, SQLx 0.9, SQLite.

## Start here

| Read | For |
|---|---|
| [README_FOR_AGENTS.md](./README_FOR_AGENTS.md) | One page for agents: what is next, what needs fixing, how work moves |
| [docs/README.md](./docs/README.md) | Which folder holds which product's docs: Core, AYLUL, code intelligence |
| [docs/codebase/README.md](./docs/codebase/README.md) | The code map: what each crate and module owns |
| [docs/frontend/codebase/README.md](./docs/frontend/codebase/README.md) | The `web/src` code map |
| `<module>/contract.yaml` | Background on one module: its rules and known gaps |
| [docs/core/specs/README.md](docs/core/specs/README.md) | Which spec owns which decision |
| `docs/<side>/stages.md` | What is left on the current branch |
| [docs/core/future.md](docs/core/future.md) · [docs/aylul/future.md](./docs/aylul/future.md) | Meant, not built. Decides nothing. |
| [docs/backend/AGENTS.md](./docs/backend/AGENTS.md) · [docs/frontend/AGENTS.md](./docs/frontend/AGENTS.md) | The two sides, their builders and fixers |

The code is the truth. Where a document disagrees with it, fix the document.

## Workspaces

| Workspace | Root | Holds |
|---|---|---|
| Core | `Cargo.toml` (`members = ["crates/*"]`) | Every `shadows*` crate and `fake-acp` |
| AYLUL desktop | `apps/desktop/src-tauri/` | The Tauri app ([its instructions](apps/desktop/AGENTS.md)) |
| AYLUL hook | `apps/desktop/hook/` | The desktop hook |
| Runtime (deferred) | `runtime/` | Our own agent runtime, which replaces ACP step by step. Core calls it as a library. |
| Code intelligence (deferred) | `code-intelligence/` | Nothing yet; a code-intelligence package would start anew |

The two deferred workspaces wait for the first new crate of our own runtime (Phase 6), or a new code-intelligence package ([docs/core/future.md](docs/core/future.md),
"Housekeeping"). Until then their crates stay in Core's workspace under `crates/`, with one
build cache.

Each workspace has its own lockfile, `target/` and gate. A crate in one workspace
never reaches into another's source; it depends on it as a library.

```text
shadows ─┬─► shadows-http ─┐                 ┌─► shadows-agent ─────────────► shadows-process
         ├─► shadows-mcp  ─┼─► shadows-core ─┤                                     ▲
         └────────────────►┘                 └─► codebase ─┬─► shadows-lsp ─────────┘
                                                              └─► shadows-index
```

Dependencies point one way. An adapter (`shadows-http`, `shadows-mcp`, the binary)
depends on `shadows-core` only. `codebase`, the code service, reaches the language
servers through `shadows-lsp`, and what each file defines through `shadows-index`
(tree-sitter): the index finds a thing in any language, the servers say who uses it.

| Crate | Sole owner of |
|---|---|
| `shadows` | The binary: configuration, tracing, binding, signals. Builds `AppCore` once. |
| `shadows-http` | The HTTP API and SSE (`/api/…`), and mounting `/mcp` |
| `shadows-mcp` | Shadows' MCP server at `/mcp` |
| `shadows-core` | The application. SQLite lives here only, in `db/` and the stores. |
| `shadows-agent` | The AI subprocess harness (the ACP `Connection`) |
| `shadows-assistant` | AYLUL's own engine: an ACP agent the daemon starts as `shadows assistant` |
| `codebase` | The code service: a project's file list, symbol index and language servers |
| `shadows-index` | What one source file defines, by grammar. No database, no project. |
| `shadows-lsp` | One language server's process and its requests (through `shadows-process`) |
| `shadows-process` | `tokio::process` / `process-wrap` |
| `shadows-setup` | Finding Node, Claude Code, Codex and the adapter on this machine; the desktop uses it too |

## Code structure

Shadows Core is a **modular monolith**: one binary, built from service crates.

```text
   adapters      shadows-http · shadows-mcp · shadows (cli)     translate only
                                  │
   composition   shadows-core = AppCore                          builds and wires
                                  │
   services      core-<service> crates, codebase, ...
                 each one: its service, its model, its store (private)
                                  │
   foundation    core-db: the pool, the transaction, the journal
```

- **Start at `crates/shadows-core/src/app.rs`.** `AppCore` names every service and
  its crate. It is built once and is the only way in for the adapters.
- **A service owns its tables and its live state.** Others reach them through its
  methods, and its store stays private. A write that shares a transaction goes through
  the owner's `*_in(&mut Tx, …)` method.
- **One rule lives in one place.** An HTTP route and an MCP tool that do the same
  thing call the same method; the adapter only translates.
- **The web reaches Core only through `web/src/api/`** and shows Core's answer
  instead of copying its rules.
- A change that needs a new service or a new route family is a design decision:
  raise it with Mohammed first. Anything smaller, use your judgment.

## Rules

These protect the person's data and work. They hold for every change.

- **Order by an explicit key:** an event sequence or an entry ordinal, never
  `rowid` or an unordered `SELECT`.
- **A mutating command is safe to repeat:** it carries a `CommandId` and a
  fingerprint, and the same id with another request is `CommandConflict`.
- **A shipped migration never changes.** Add a new one.
- **Secrets never reach a log, an answer or a commit.**
- **Approvals belong to the person.** An agent approves only what the person asked it to.
- **Libraries for infrastructure** (SQLx, axum, tokio, crypto); no home-made ORM or crypto.

## Tests

A test earns its place by catching a break a person would notice.

- Test one behaviour once, at the level where it lives. Do not repeat a Core test
  through HTTP and again through MCP; a route needs its own test only for what the
  route itself decides.
- Do not test: the wording of a prompt or a description, a constant or a list
  against its own copy, a document, a query key, an old migration, or a test fake.
- A bug fix comes with the test that would have caught it. New behaviour gets a test
  for its main path and for the failure that would cost the person something.
- A fake (`fake-acp`, `fake-codex`) stands in for a provider, not for our own code.
  Running the program is worth more than another fake scenario.
- Delete a test that no longer earns its place.
- `shadows` and `shadows-core` each keep their integration tests in one program: a new file in
  `tests/` is named in `tests/all.rs`. One file runs with `cargo test -p shadows --test all <file>::`.

## Checks

- While working, run the tests your change touches.
- Before a PR, from the root: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --features fake-acp/test-support -- -D warnings`,
  `cargo clippy --workspace -- -D warnings` and `cargo test --workspace`; in `web/`:
  `npm run typecheck`, `npm run lint` and `npm test`.
- A changed route or served type changes `api/openapi.json`:
  `UPDATE_OPENAPI=1 cargo test -p shadows --test all openapi::`, then `npm run gen:api` in `web/`.
- CI runs Linux and Web on every pull request. Windows (`acceptance.yml`) runs on main,
  by hand, or on a pull request labelled `windows`. `.github/flaky-tests.txt` holds
  tests that fail at random, with the reason.
- Use each workspace's own `target/`. A second copy (`CARGO_TARGET_DIR`, `--release`,
  a worktree build) fills the disk.
- **Done means it ran:** start `shadows serve` and use the change in a browser when it is
  something a person can see.

## Documentation

Write only what the next reader needs.

- A small or medium change needs its commit and nothing else. Update a contract, a spec or
  the code map when the change makes it wrong, not as a ritual.
- A large change (a new service, a design decision) gets a short plan that Mohammed
  approves before it is built. Its tasks enter `stages.md` after his approval.
- A decision has one owner spec; others link to it. New specs and plans go to the
  product's folder: `docs/backend/`, `docs/frontend/`, `docs/aylul/`.
- `docs/evidence/` is dated fact, never authority.

## How agents work here

Codex's project roles are in `.codex/agents/`, described in [`.codex/README.md`](.codex/README.md).

- Use whatever tool finds the answer fastest: LSP, search or reading the file.
- Fix what you find on the way when it is small and near; report the rest.
- Say plainly what ran, what failed and what was not checked.
- **Never use an Astra-family model for review.** This prohibition applies to
  every reviewer role and review task, including future Astra variants. Select
  a non-Astra model before dispatching a reviewer.
