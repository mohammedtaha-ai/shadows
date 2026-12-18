# Contributing to Shadows

## Before you write code

1. Read [CLAUDE.md](./CLAUDE.md): the structure and the rules every change follows.
2. Find the owner of what you change. Start at `crates/shadows-core/src/app.rs`:
   `AppCore` names every service and its crate. Read that crate's `contract.yaml`.
   The [code map](./docs/codebase/README.md) covers the rest, and
   [web/src's map](./docs/frontend/codebase/README.md) covers the client.
3. Change only the owning service. If nothing owns what you need, open an issue
   first: a new owner is a design decision.

You need Rust 1.94+ and Node 24. `cargo run -p shadows -- serve` starts the
daemon; `npm run dev` in `web/` starts the client.

## How much paperwork a change needs

| Size | Example | What it needs |
|---|---|---|
| Small | A bug fix, a wording change, a test | A commit with the tests it touches |
| Medium | New behaviour inside an existing service | The same commit also amends that service's `contract.yaml` and owner spec |
| Large | A new service, a new route family, a design decision | An issue first, then a plan that a maintainer approves |

## Checks on your pull request

- **Required** (they block the merge): *Required — Linux* and *Required — Web*.
  Run them locally before you push:
  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --features fake-acp/test-support -- -D warnings
  cargo test -p <each crate you touched>
  ```
  and in `web/`: `npm run typecheck && npm run lint && npm test`.
- **Acceptance** (Windows, the whole suite): runs after merge. If your change
  touches Windows-only behaviour (process trees, paths, the desktop), ask a
  maintainer to add the `windows` label so it runs on your pull request.
- **Flaky tests:** a test that fails at random, unrelated to your change, goes
  to `.github/flaky-tests.txt` with its reason, in its own pull request. Never
  lengthen a timeout or delete an assertion to make a test pass.

## Commits and pull requests

- One commit, one reason. The message says what changed and why:
  `fix(core-threads): keep a thread's title when it is moved`.
- A change to a module updates its `contract.yaml` in the same commit.
- Keep pull requests short-lived: one change, merged, branch deleted.

## Versions

Shadows is released in parts, each with its own version, changelog and tag
`<part>-v<version>`. Nobody types a version: release-please reads the commits
on `main` and raises each part whose files changed (`release-please-config.json`).

| Scope in the commit | Part | Its files |
|---|---|---|
| `core` (or a crate's name) | `core` | `crates/`, the root `Cargo.toml` and everything else outside the folders below |
| `web` | `web` | `web/`, including `web/src/desktop/` and `web/src/app/desktop/` |
| `desktop` | `desktop` | `apps/desktop/` without the two folders below |
| `aylul` | `aylul` | `apps/desktop/sidecar/` |
| `hook` | `hook` | `apps/desktop/hook/` |

- **The files a commit touches choose the part, not its scope.** A
  `fix(desktop)` that changes only `web/src/desktop/` raises `web`: that code
  ships in the web bundle.
- `feat` raises the minor version, `fix` the patch. `!` after the type
  (`feat(web)!:`) or a `BREAKING CHANGE:` footer marks a break, which raises the
  major (the minor while a part is below 1.0). `docs`, `test`, `ci` and `chore`
  raise nothing.
- **Never edit a version by hand**, in any manifest or lockfile. CI compares
  every manifest of a part with `.release-please-manifest.json` and fails on a
  difference.
