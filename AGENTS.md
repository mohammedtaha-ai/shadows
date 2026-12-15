# Shadows

Local-first AI orchestration: planning, workflow, context, execution and
verification, run by one local binary (`shadows serve`) with a React client.
Rust 1.94+, SQLx 0.9, SQLite.

## Start here

| Read | For |
|---|---|
| [docs/README.md](./docs/README.md) | Which folder holds which product's docs: Core, AYLUL, code intelligence |
| [docs/codebase/README.md](./docs/codebase/README.md) | **The code map.** What each crate and module owns. Read before writing code. |
| [docs/frontend/codebase/README.md](./docs/frontend/codebase/README.md) | The `web/src` code map |
| `<module>/contract.yaml` | What one module does, as the code behaves. Shape: [TEMPLATE.yaml](./docs/codebase/contracts/TEMPLATE.yaml) |
| [docs/core/specs/README.md](docs/core/specs/README.md) | Which spec owns which decision |
| `docs/<side>/stages.md` | What is left on the current branch. A plan's tasks enter it only after Mohammed approves the plan; until then they stay in the plan |
| [docs/core/future.md](docs/core/future.md) · [docs/aylul/future.md](./docs/aylul/future.md) | Meant, not built. Decides nothing. |
| [docs/backend/AGENTS.md](./docs/backend/AGENTS.md) · [docs/frontend/AGENTS.md](./docs/frontend/AGENTS.md) | The two sides, their builders and fixers |

Where this file and an owner spec disagree, the spec is right and this file is the defect.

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
         └────────────────►┘                 └─► codebase ───► shadows-lsp ─────────┘
```

Dependencies point one way. An adapter (`shadows-http`, `shadows-mcp`, the binary)
depends on `shadows-core` only. `codebase`, the code service, reaches the language
servers through `shadows-lsp`: code intelligence is `codebase` asking the
project's language servers.

| Crate | Sole owner of |
|---|---|
| `shadows` | The binary: configuration, tracing, binding, signals. Builds `AppCore` once. |
| `shadows-http` | The HTTP API and SSE (`/api/…`), and mounting `/mcp` |
| `shadows-mcp` | Shadows' MCP server at `/mcp` |
| `shadows-core` | The application. SQLite lives here only, in `db/` and the stores. |
| `shadows-agent` | The AI subprocess harness (the ACP `Connection`) |
| `codebase` | The code service: a project's file list and language servers |
| `shadows-lsp` | One language server's process and its requests (through `shadows-process`) |
| `shadows-process` | `tokio::process` / `process-wrap` |

## Code structure

Shadows Core is a **modular monolith**: one binary, built from service crates
with hard boundaries. The compiler holds the boundaries, not good intentions.

```text
   adapters      shadows-http · shadows-mcp · shadows (cli)     translate only
                                  │
   composition   shadows-core = AppCore                          builds and wires
                                  │
   services      core-<service> crates, and a new or renamed service crate named without
                 `core-`, such as `codebase`: turns, harness, threads, plans, design, ...
                 each one: its service, its model, its store (private)
                                  │
   foundation    core-db: the pool, the transaction, the journal
```

Dependencies point down only, and Cargo refuses a cycle.

> **STRICT RULE: AppCore is the map and the owner. Start there, every time.**
> Every task in Core begins at `crates/shadows-core/src/app.rs`. `AppCore` names
> every service, the one job it owns, its crate and its contract. Find the
> service that owns what you are changing, go to its crate, read its
> `contract.yaml`, and change only there. You may not:
> - search the tree to find where something is done, instead of asking `AppCore`;
> - reach a service, a store, or live state (sessions, running turns) except
>   through `AppCore` and the service that owns it;
> - add a second way in: a second composition root, a second HTTP surface, or a
>   helper another service calls directly;
> - put a rule in a second place because the owner was hard to find.
>
> If no service in `AppCore` owns what you need, **stop and report**. A new owner
> is a design decision for the controller, never something to improvise. A change
> that breaks this rule is refused in review, whatever else it gets right.

1. **One object at runtime.** `AppCore` is built once in `AppCore::start` and is
   the only way in: `app.turns().send(…)`, `app.harness().open(…)`. Every
   service is a struct with private fields, built only inside `AppCore::start`.
   An adapter sees `AppCore` and nothing else. `shadows-core` holds `AppCore`
   and its wiring only in the target structure, so `app.rs` is large by design.
   Adapters receive `Arc<AppCore>`; services receive only their declared
   dependencies, never `AppCore`, a global registry, or a back-reference to it.
2. **A service crate owns its tables and its live state.**
   - Its store is private to the service. Rust privacy prevents callers from
     accessing that store; it does not understand SQL table ownership on a
     shared database connection. The architecture ratchet and review also
     check direct SQL and cross-service queries, before and after extraction.
   - Its constructor receives the other services it calls. Its `Cargo.toml`
     lists them, which makes its dependencies visible at a glance.
   - A write that must share a transaction with another service goes through
     that service's `*_in(&mut Tx, …)` method. `Tx` comes from `core-db`.
   - Live state (sessions, running turns) belongs to one service, and others
     reach it through that service's methods.
3. **One rule, one method, one owner.** A rule such as "what a turn sends to the
   model" is one method on one service. Others supply facts to it and never
   assemble part of the answer. When two paths must give the same answer (open
   and switch, single and batch, Core and web), they are listed in `agreements`
   with the test that holds them.
4. **A fixed shape per service crate.**
   ```text
   core-<service>/
     Cargo.toml     the services it depends on, and core-db
     src/lib.rs     the service struct, its constructor, its public types
     src/model.rs   its types; no persistence imports
     src/store/     its SQL, private to the crate
     src/<job>.rs   one job's methods (`impl <Service>`) or private parts
     contract.yaml  the service contract, with sections for its modules
     tests/         its tests, through its public API
   ```
   - A type such as `ThreadId` is owned by its service's crate, and others
     import it from there. There is no shared grab-bag crate.
   - No free `pub fn`. A helper is a private function or a method.
5. **Comments say why, never history.** No "used to", no "before the routes did",
   no spec section numbers in code. The contract and the owner spec carry those.
   A comment that disagrees with the code is a defect in the comment.
6. **Products are workspaces.** `runtime/` and `code-intelligence/` follow the
   same shape: one top object (`Runtime`), crates with private internals, and
   Core depending on them as libraries.

**A new operation is a new method on one service**, with its line in that
service's contract, in the same commit. An HTTP route and an MCP tool that do the
same thing call the same method. **An adapter translates and holds no rule:** it
reads a request, calls one method, and shapes the answer.

## Rules

- **The full gate runs once per branch, before its PR opens,** from the root. Each
  commit runs only the tests its change touches. CI (`.github/workflows/ci.yml`)
  runs steps 1–5:
  1. `cargo fmt --all --check`
  2. `cargo clippy --workspace --all-targets --features fake-acp/test-support -- -D warnings`
  3. `cargo test --workspace`
  4. `cargo clippy --workspace -- -D warnings` (the build without `test-support`)
  5. `cargo tree -e features,no-dev --workspace | grep test-support` prints nothing
  6. `git diff --exit-code api/`: `api/openapi.json` changes only with a route

  The AYLUL desktop has its own gate (`.github/workflows/aylul.yml`), clippy included.
- **CI has three tiers.** *Required* (`ci.yml`, Linux and Web) runs on every pull
  request and is what a merge waits for. *Acceptance* (`acceptance.yml`, the
  whole suite on Windows) runs on main, by hand, or on a pull request labelled
  `windows`, and blocks a release. *Quarantine* is `.github/flaky-tests.txt`:
  tests that fail at random, skipped by every tier and run alone as a warning.
  A test enters it with its reason and leaves it when fixed; never quarantine a
  test that fails for a real cause.
- **One build cache per workspace, built over in place.** Never a second copy: no
  `CARGO_TARGET_DIR`, no worktree build, no `cargo clean`, no `--release`,
  `--profile`, `--target` or changed `RUSTFLAGS`. Keep `rust-lld.exe` in
  `.cargo/config.toml`, `[lib] doctest = false`, `debug = "line-tables-only"` and
  dependencies at `debug = false`. When `target/debug/deps` holds old copies of a
  test binary, delete the older ones (`.exe`, `.pdb`, `.d`); never the dependency cache.
- **Libraries for infrastructure, our code for product logic.** SQLx, axum, tokio,
  aes-gcm, hkdf, hmac, keyring; no custom ORM, migration engine or crypto. Parsing,
  validation and domain rules are written here (`parse_dotenv` is ours, not
  `dotenvy`). A new dependency's commit says which of the two it is.
- **A file earns its size by having one job, not by its line count.** A file of
  1000 lines that does one clear thing stays whole. A file that mixes jobs
  splits, however short it is: name each part's job without "and". No
  `helpers.rs` or `utils.rs`, and no file that collects unrelated things, such as
  every service's tests in one file: tests live with the thing they test. The
  same holds at every level: a service with two jobs becomes two services, and
  likewise a crate or a workspace.
- **Watch the accretion points:** `shadows-core/src/db/mod.rs`, `shadows-http`, and
  `shadows-core/tests/storage_contract/`. They split by domain, never into a second facade.
- **Domain stays pure:** `model.rs` has no persistence imports (`sqlx`, `Row`, `Sqlite*`, `Pg*`).
- **Ordering is explicit:** an event sequence, an entry ordinal or another stable
  key. Never `rowid`, insertion order or an unordered `SELECT`.
- **Database-specific SQL** (FTS5, `PRAGMA`, `rowid`, `strftime`) stays in a store or `db/`.
- **Idempotency:** a mutating command carries `CommandId`, kind, schema version and
  a normalized fingerprint. A replay needs an equal fingerprint; a mismatch is `CommandConflict`.
- **`PLAN_BLOCKED` is an operation outcome,** not an HTTP error.
- **Run it before you document it.** A slice is done when a person has started
  `shadows serve`, used it in a browser and read its logs.
- **No layer before its first user,** and one path end to end before any abstraction.

## Documentation

- Every decision has one owner spec, amended in place. Others link to it. New specs
  and plans follow their product: `docs/backend/`, `docs/frontend/`, `docs/aylul/`,
  `docs/code-intelligence/`. `docs/core/specs/` (the earlier Core decisions, §0–§24) is read and amended, never added to.
- **The size of a change sets its paperwork:**
  - *Small* (a bug fix, a wording change, a test): a commit with the tests it
    touches. No plan, no stages entry.
  - *Medium* (new behaviour inside an existing service): amend that service's
    contract and owner spec in the same commit. No plan.
  - *Large* (a new service, a new route family, a design decision): a plan,
    Mohammed's approval, then stages.
- No ADR, design note or plan for a struct shape, a library call or a test fix: amend the owner spec.
- An open question is an **OPEN** block in its owner spec, with the trigger that closes it.
- Evidence (`docs/evidence/`) is dated fact, never authority. A spike's code is
  deleted once its evidence is written; the evidence names the commit.
- The code map is written by hand and checked: `cargo test -p shadows --test codemap`
  refuses a module with no owner row, a missing path, or a job stated with "and".

## How agents work here

Codex's project roles are in `.codex/agents/`; their dispatch and verification
protocol is in [`.codex/README.md`](.codex/README.md). Read it before using a role.

- **Start from `AppCore`** (the strict rule above): `app.rs` names the owning
  service, then its `contract.yaml`, then the files it names.
  `docs/codebase/README.md` maps the crates outside Core. Find symbols with the LSP tool (Rust, and TypeScript
  through the typescript-lsp plugin), never with text search. Grep is for docs, config and log text.
- **A change to a module updates its contract in the same commit.**
- **Compose a dispatch once.** Task, interfaces, rulings and constraints go in the
  first message. Only fix rounds get follow-ups.
- **Never use an Astra-family model for review.** This prohibition applies to
  every reviewer role and review task, including future Astra variants. Select
  a non-Astra model before dispatching a reviewer.
- **A reviewer fixes what it finds,** runs the gate, commits, and reports everything,
  including what it left. It never silently contradicts a plan or spec.
- **The controller checks a report is true** (commits, diff, gate, counts) and does
  not repeat the review. One whole-branch review runs before the PR.
- **Branches are short-lived:** finish, open the PR, merge, delete the branch.
