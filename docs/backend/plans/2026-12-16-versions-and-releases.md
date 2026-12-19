# Versions, Protocols and Releases

**Status:** approved by Mohammed, 2026-12-18, after two reviews and written to execution detail (files, interfaces, RED/GREEN, commit subjects). Stages: R0 B-304, R1 B-305, R2 B-306, R3 B-307, R5 B-308 (`docs/backend/stages.md`); R4 F-191 (`docs/frontend/stages.md`).
the desktop app is named **Shadows**, with AYLUL inside it; every part carries its own version;
no version is typed by hand; what exists today is version 1 of every protocol.

**Goal:** each part of Shadows can be released and updated on its own, each part knows which
other parts it can talk to, and every version number comes from a tool or a single constant.

**Owners:** the release tooling and Core protocol constants are backend; the web's reading of
them is frontend; the rename and the desktop version are the AYLUL desktop's. Each task names
its owner. Tasks enter the stages of their owner after approval.

---

## 1. The parts

| Part | What it is | Manifests that carry its version | Today |
|---|---|---|---|
| `core` | `shadows.exe`: the services, the HTTP API and MCP | root `Cargo.toml` (`[workspace.package] version`) | 0.1.0 |
| `web` | the client bundle: everything under `web/`, including its desktop-mode code (`web/src/desktop/`, `web/src/app/desktop/`), which ships inside this bundle | `web/package.json` | 0.0.0 |
| `desktop` | what only the desktop has: its Rust (`apps/desktop/src-tauri/`), its own UI (`apps/desktop/src/`: companion, studio), and later the built-in browser | `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` | 0.1.0 in three places, by hand |
| `aylul` | AYLUL's Node sidecar inside Shadows | `apps/desktop/sidecar/package.json` | 0.1.0 |
| `hook` | AYLUL's hook binary, which agents run and which talks to the sidecar over a named pipe | `apps/desktop/hook/Cargo.toml` | 0.1.0 |
| `runtime` | our agent runtime, later | its own workspace | not built |

NYLRA stays the name of the companion character (the activity mark). It is no longer the app's
name.

**How a change moves the numbers (Mohammed, 2026-12-16):**

| What changed | Part that rises | Product `Shadows` |
|---|---|---|
| Core only (a service, a route) | `core` | rises; a later updater replaces only the daemon |
| The browser client (shared screens in `web/`) | `web` | rises; the desktop package carries the new build |
| Something only the desktop has (its Rust, companion, studio, the built-in browser) | `desktop` | rises |
| The main window's desktop-mode code (`web/src/desktop/`, `web/src/app/desktop/`) | `web` | rises: it ships in the web bundle, so a partial update replaces that bundle, not the desktop binary |
| AYLUL's sidecar or the hook | `aylul` or `hook` | rises |
| Docs, tests or CI only | none | does not rise |

The main window packages the shared client from `web/` (built with `--mode desktop`), so a
desktop can hold features the browser client lacks, and a `web` change still reaches the desktop
through its package.

## 2. Three layers

```text
                 Shadows 0.3.0            the release a person installs
                      │  release manifest: which version of each part
   ┌──────────────┬───┴──────────┬─────────────┬──────────────┐
 desktop 0.3.0   core 0.5.2     web 0.4.1    aylul 0.2.0    hook 0.1.4      part versions (semver)
      └──── they talk through protocols: api 1, events 1, external_wait 1, hook 1, sidecar 1 ────┘
```

### Layer 1 · Part versions, computed from commits

- Every part has a semver version, its own `CHANGELOG.md` beside its manifest, and its own tag
  `<part>-v<version>` (`core-v0.5.2`, `desktop-v0.3.0`).
- **No version is typed by hand.** `release-please` in manifest mode (a library for
  infrastructure) reads the Conventional Commits already used here (`feat(web): …`,
  `fix: …`), attributes each commit to a part by the paths it touched, and opens one release
  pull request that raises the versions, writes the changelogs and, when merged, tags the parts.
  - `feat` raises the minor version, `fix` the patch, `!` or `BREAKING CHANGE` the major
    (minor while below 1.0).
  - The desktop's three manifests move together through `extra-files` (`tauri.conf.json` by
    JSONPath `$.version`).
  - `aylul` and `hook` live under `apps/desktop/`, so the `desktop` part excludes their paths.
  - `web/src/desktop/` and `web/src/app/desktop/` belong to `web`: they are built into the web
    bundle. release-please roots a part at one folder and cannot give a second folder to
    `desktop` (R0, `docs/evidence/2026-12-18-release-please-trial.md`); Mohammed chose this
    over our own attribution step (2026-12-18).
  - Core's crates share the workspace version; the `core` part covers `crates/` and the root
    manifests.
- A check refuses a version edited by hand: CI compares every manifest of a part against
  `.release-please-manifest.json`, the only file the tool writes.

### Layer 2 · Protocol versions, one constant each

A protocol is the contract between two parts. Its version is a whole number that rises only when
the contract breaks; an addition that old readers ignore keeps the number.

| Protocol | Between | Covers | Version |
|---|---|---|---|
| `api` | core ↔ web, desktop, agents | every `/api/…` route, its bodies and its errors | 1 |
| `events` | core ↔ web | the per-key streams (`/api/subscribe`, project events, check output) and their frames | 1 |
| `streams` | core ↔ web | the multiplexed stream (performance plan P5) | 1 when built |
| `entry_pages` | core ↔ web | paged conversation reads (performance plan P7) | 1 when built |
| `external_wait` | external agents (through MCP) ↔ core | `POST /api/external/task-wait`: its body, its waits and its answers | 1 |
| `hook` | hook ↔ aylul | the named-pipe line `{"v":1,"token","project_dir"?,"event"}` and its answer (`hook/contract.yaml`); the field `v` already carries the version | 1 |
| `sidecar` | desktop ↔ aylul | the stdio methods in `sidecar/mod.rs` (`METHODS`) | 1 |

Not ours to number: MCP negotiates its own protocol version; the database has numbered
migrations; Claude and Codex transcripts are read defensively.

**Rules:**
1. Each protocol's number is **one constant in its owner's code**. Core's live in `shadows-http`
   (the adapter that speaks them). The web never types them: `gen:api` writes the numbers it was
   built against from `api/openapi.json`, as it writes the schema today.
2. Core announces them at `GET /api/version`, which answers in every mode (the existing
   `/api/runtime` answers only inside the desktop):
   ```json
   {
     "product": "shadows",
     "core": "0.5.2",
     "protocols": { "api": [1], "events": [1], "external_wait": [1], "streams": [1], "entry_pages": [1] }
   }
   ```
   `streams` and `entry_pages` appear once the performance plan builds them. The protocols
   between desktop, sidecar and hook are not Core's to announce; each pair checks its own.
3. **One version at a time, for now.** The web is built into the desktop and ships with it, so
   each list holds only the current version. A part keeps serving the previous version only once
   parts are updated separately (Layer 3); a list then holds two numbers **and** the tests run
   both. A number is never announced without code that serves it.
4. A client reads `GET /api/version` once per daemon origin and again whenever the connection
   to Core comes back (a restart on the same port can change it):

   | What it finds | What it does |
   |---|---|
   | `/api/version` answers 404 (a Core from before this plan) | says plainly that the service is older than this window, and to update or restart (amended 2026-12-19) |
   | `api` and `entry_pages` shared | starts normally |
   | `streams` not shared | uses the per-key streams |
   | `entry_pages` not shared | says plainly that the service is older than this window, and to update or restart: the web reads conversations only in pages (amended 2026-12-19) |
   | `api` not shared | says plainly that the service is older or newer than this window, and to update or restart; makes no other call |
   | Core unreachable | the existing reconnect, then reads the versions again |
5. A breaking change cannot slip by: CI compares the generated `api/openapi.json` with `main`
   using a breaking-change checker (`oasdiff`, a library for infrastructure); a breaking diff
   without a raised `api` number fails the build. Frame fixtures in `stream_frames` hold the
   `events` contract the same way. The checker finds breaks; only tests prove a version is served.
6. The multiplexed stream's first `ready` frame repeats its version, so a client confirms the
   protocol on the connection it uses.

### Layer 3 · Release manifest and partial updates (later)

A release of Shadows carries a signed manifest naming each part's version and the protocols it
needs. The updater compares it with what is installed, downloads only the changed parts, checks
their signatures, and updates parts together when a protocol requires it. This needs an
installer (today `bundle.active` is `false`), signing keys and an update server, so it waits for
the first MVP installer and goes to `docs/aylul/future.md` with this plan as its reference.

## 3. Execution rules

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax. Every value below is decided; where a step says "stop and report", stop: do not choose an alternative yourself.

**Global constraints**

- Start Core work at `crates/shadows-core/src/app.rs`; the protocol constants are the HTTP adapter's own facts (`shadows-http` speaks the wire), so no Core service changes in this plan.
- No version number is typed in two places. A protocol number is one `const` in its owner; a part version is written only by release-please; the web reads both from generated files.
- Every new route, field and error is in `api/openapi.json` through utoipa, regenerated, never hand-edited.
- Commit subjects are given per packet; each commit ends with the repository's attribution trailer. No push.

**File aliases**

| Alias | Path |
|---|---|
| R | `crates/shadows-http/src` |
| K | `crates/shadows-core/src` |
| I | `crates/shadows/tests` |
| D | `apps/desktop/src-tauri` |
| DS | `apps/desktop/sidecar/src` |
| DH | `apps/desktop/hook/src` |
| W | `web/src` |
| A | `web/src/api` |
| CI | `.github/workflows` |
| MAP-B / MAP-F | `docs/codebase/README.md` / `docs/frontend/codebase/README.md` |

A changed module updates its `contract.yaml` in the same commit (R, D, DS, DH and the web modules each have one).

**Check commands**

- **Rust (Core)** from root: `cargo fmt --all --check`, the named tests, `cargo test -p shadows --test codemap` when a file is added.
- **Wire** after Core tests: in PowerShell `$env:UPDATE_OPENAPI='1'; cargo test -p shadows --test openapi; Remove-Item Env:UPDATE_OPENAPI`, then the same test without the variable; inspect the `api/openapi.json` diff; then `npm --prefix web run gen:api`.
- **Desktop** from `apps/desktop`: `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings`, `npx tsc --noEmit -p tsconfig.json`, `npm run typecheck:tests`, `npm test`, `npm --prefix sidecar test`, `cargo test --manifest-path hook/Cargo.toml`. There is no `npm run typecheck` in `apps/desktop`. The native bootstrap check is separate: `npm run build:desktop`, then `$env:AYLUL_RUN_NATIVE='1'; node --test tests/desktop-bootstrap.spec.ts; Remove-Item Env:AYLUL_RUN_NATIVE` (Windows only; it is `node:test` driving Playwright, not `playwright test`, whose config covers `tests/companion` only).
- **Web** from `web/`: `npm run typecheck`, `npm run lint`, `npm run build`, `npx vitest run src/codemap.test.ts src/architecture` plus the named tests.
- Run every RED command first and see it fail for the stated reason; GREEN repeats it.

**Order:** R0 and the performance plan's P0 first. R1 and R3 are independent of R0 and of each other. R2 after R0. R4 after R3. R5 any time. R3 and R4 land before the performance plan's P5 and P7.

## 4. Tasks

### R0 · Prove release-please on this repository (backend, small)

**Why:** release-please roots each part at one folder and its Rust strategy expects one crate per package; our Core shares one workspace version over `crates/*`, and `web/src/desktop/` belongs to another part. Prove the configuration before R2 depends on it.

**Files:** Create `docs/evidence/2026-12-16-release-please-trial.md`. Everything else lives on a throwaway branch `trial/release-please` that is deleted after the evidence is written.

- [ ] On `trial/release-please`, add `release-please-config.json` and `.release-please-manifest.json` exactly as in R2's reference below.
- [ ] **Where:** a private scratch repository on GitHub that Mohammed creates for the trial (`shadows-release-trial`); the builder never creates repositories and never pushes to the product repository. Push `main` of this branch to it as `base`.
- [ ] **One scenario at a time, each from the same base:** for each row, create a branch `trial/<row number>` from `base`, make that one commit, push the branch, and run `npx release-please@16 release-pr --dry-run --trace --repo-url=<owner>/shadows-release-trial --target-branch=trial/<row number> --token=$env:GH_TOKEN`. Record the proposed version of every part for that row alone, so one scenario's rise can never hide another's. Finally run one branch with all rows' commits together. Expected per row:

  | Commit subject | Path touched | Expected |
  |---|---|---|
  | `feat(web): trial` | `web/src/app/home.tsx` (a comment) | only `web` rises (minor) |
  | `fix(core): trial` | `crates/core-threads/src/lib.rs` (a comment) | only `core` rises (patch); `Cargo.toml` `[workspace.package] version` changes |
  | `fix(hook): trial` | `apps/desktop/hook/src/lib.rs` | only `hook` rises |
  | `feat(aylul): trial` | `apps/desktop/sidecar/src/app.ts` | only `aylul` rises |
  | `fix(desktop): trial` | `apps/desktop/src-tauri/src/lib.rs` | only `desktop` rises, in all three manifests |
  | `fix(desktop): trial` | `web/src/desktop/auth.ts` | only `desktop` rises; `web` does not |
  | `fix(desktop): trial` | `web/src/app/desktop/activity.tsx` | only `desktop` rises; `web` does not |
  | `feat(web,core): trial` | one file in each of `web/` and `crates/` | `web` and `core` rise |
  | `docs: trial` | `docs/README.md` | nothing rises |

- [ ] On the all-rows branch in the scratch repository, run the same command without `--dry-run`, check out the release branch it opens, then: `cargo metadata --format-version 1 --no-deps` reports the new Core version for every crate; `cargo build --locked` passes or reports `Cargo.lock` must change; the three `package-lock.json` (`web/`, `apps/desktop/`, `apps/desktop/sidecar/`) carry the new versions; `apps/desktop/src-tauri/Cargo.lock` and `apps/desktop/hook/Cargo.lock` carry the new desktop and hook versions; each part builds.
- [ ] Write the evidence: the table with actual results per row and combined, the lockfile findings, the release-please version used. Delete the local trial branches; Mohammed deletes the scratch repository.
- [x] Done 2026-12-18 by the controller in `mohammedtaha-ai/shadows-release-trial`; evidence `docs/evidence/2026-12-18-release-please-trial.md` (`ae972ac4`). Rows 6 and 7 raised nothing; the two `Cargo.lock` files stayed stale; both fixes below are now in R2.
- [ ] **Stop and report** instead of continuing to R2 if any row differs from Expected. The known risks and their decided fixes, to be confirmed by the evidence and written into R2 only by the controller:
  - `exclude-paths` not honoured for the root `core` package → `core` gets the path `crates` and the root `Cargo.toml` is an `extra-files` entry.
  - `web/src/desktop/` cannot reach `desktop` → confirmed; that code counts as `web` (decided 2026-12-18).
  - `Cargo.lock` not updated → confirmed for the root and `apps/desktop/src-tauri/` lockfiles; R2's `release.yml` refreshes them on the release branch.
- [ ] Commit (on the work branch, the evidence only) `git commit -m "docs: release-please trial evidence"`.

### R1 · Rename the desktop app to Shadows (desktop, medium)

**Why:** the product a person installs is Shadows; NYLRA is the companion character only.

**Files:** Modify `D/tauri.conf.json`, `D/Cargo.toml`, `D/Cargo.lock`, `D/src/main.rs`, `D/src/lib.rs`, `D/src/windows/mod.rs`, `D/src/native_login/protected_store.rs`, `D/examples/auth_state.rs`, `D/examples/native_fixture.rs`, `apps/desktop/package.json`, `apps/desktop/package-lock.json`, `apps/desktop/tests/desktop-bootstrap.spec.ts`, `apps/desktop/README.md`, create `apps/desktop/tests/app-name.test.ts`, `apps/desktop/AGENTS.md`, `apps/desktop/CLAUDE.md`, `D/src/contract.yaml`, `docs/aylul/` pages that name the app; and (amended 2026-12-18) `D/src/native_login/mod.rs` (its doc comment), `D/src/auth/policy_tests.rs` (temp names), and the Windows test scripts `apps/desktop/tests/desktop-preferences.mjs`, `tray-menu.ps1`, `windows-companion.ps1`, `windows-shell.ps1`, `windows-support.ps1` (`Find-NylraTrayIcon` becomes `Find-ShadowsTrayIcon`), `desktop-web-companion.ps1`: their exe path, process name, data folder, tray button and menu items follow the new names.

**Not changed:** `apps/desktop/src/api/generated/nylra-v1.d.ts`, `provenance.json`, `NYLRA_BACKEND_URL`, `NYLRA_DEV_CA` (the account backend, OPEN below); the companion character's name NYLRA anywhere.

- [ ] Write the RED check in `apps/desktop/tests/desktop-bootstrap.spec.ts`: the tray tooltip reads `Shadows`. (The main window's title already reads `Shadows`: it comes from `web/index.html`; Tauri sets none.) Add a node test `apps/desktop/tests/app-name.test.ts` (picked up by `npm test`, `tests/*.test.*`) that reads `D/tauri.conf.json` and asserts `productName === 'Shadows'` and `identifier === 'app.shadows.desktop'`, and reads `apps/desktop/package.json` and `D/Cargo.toml` and asserts the name `shadows-desktop`.
- [ ] RED: from `apps/desktop`, `node --test tests/app-name.test.ts` fails on `NYLRA`.
- [ ] Change exactly:

  | File | From | To |
  |---|---|---|
  | `D/tauri.conf.json` | `"productName":"NYLRA"`, `"identifier":"app.nylra.desktop"` | `"productName":"Shadows"`, `"identifier":"app.shadows.desktop"` |
  | `D/Cargo.toml` | `name = "nylra-desktop"` | `shadows-desktop` (the library crate becomes `shadows_desktop`) |
  | `D/src/main.rs` | `nylra_desktop::run()` | `shadows_desktop::run()` |
  | `D/src/lib.rs` | `"NYLRA native runtime failed"` | `"Shadows native runtime failed"` |
  | `D/src/windows/mod.rs` | `"Open NYLRA"`, `"Quit NYLRA"`, tray id `"nylra"`, tooltip `"NYLRA"` | `"Open Shadows"`, `"Quit Shadows"`, `"shadows"`, `"Shadows"` |
  | `D/src/native_login/protected_store.rs` | test temp names `nylra-native-test-`, `nylra-replace-test-` | `shadows-native-test-`, `shadows-replace-test-` |
  | `apps/desktop/package.json` | `"name": "nylra-desktop"` | `"shadows-desktop"` |

  Then `cargo update --manifest-path D/Cargo.toml -p shadows-desktop --offline` and `npm --prefix apps/desktop install --package-lock-only` to refresh the two lockfiles. Search `rg -n "NYLRA|nylra" apps/desktop -g '!node_modules' -g '!dist' -g '!*.d.ts' -g '!provenance.json'`; every remaining hit must be the character, the account backend variables (including `NYLRA_ACCEPTANCE_*`, `NYLRA_ASSISTANT_ACCEPTANCE_GRANT` and `/v1/nylra/assistant`), `scripts/sync-backend-api.mjs`, or a recorded run under `apps/desktop/tests/.runs/` (left as recorded). Stop and report any other hit.
- [ ] The data folder becomes `%APPDATA%\app.shadows.desktop`. Do not migrate or delete `app.nylra.desktop` (Mohammed, 2026-12-16: sign in again on first start).
- [ ] GREEN: the RED test, the Desktop checks, and the native bootstrap check as written under Check commands.
- [ ] Commit `git commit -m "feat(desktop)!: the desktop app is named Shadows"`.

OPEN: the account backend (`nylra-v1.d.ts`, `NYLRA_BACKEND_URL`, `NYLRA_DEV_CA`) is to be rebuilt from scratch (Mohammed, 2026-12-16); its name is decided with that rebuild. Closes when the rebuilt backend's plan names its API.

### R2 · Release tooling computes every part's version (backend, medium)

**Why:** nobody types a version; each part rises only when its own files change, and the product version follows its parts.

**Files:** Create `release-please-config.json`, `.release-please-manifest.json`, `CI/release.yml`, `.github/scripts/versions-match.mjs`, `.github/scripts/versions-match.test.mjs`, `.github/scripts/product-manifest.mjs`, `.github/scripts/product-manifest.test.mjs`, `CHANGELOG.md` files are created by the tool, not by hand. Modify `web/package.json`, `web/package-lock.json`, `CI/ci.yml`, `CONTRIBUTING.md`. Apply any decided fix from R0's evidence.

**Interfaces:** `versions-match.mjs` exits 1 and prints each mismatch when any manifest of a part differs from `.release-please-manifest.json`. `product-manifest.mjs <previous release/shadows.json> <.release-please-manifest.json>` writes `release/shadows.json` and prints the product version.

- [ ] Write `versions-match.test.mjs` (node:test, fixtures in a temp folder): equal manifests pass; `apps/desktop/src-tauri/tauri.conf.json` at a different version fails naming that file; `web/package.json` at 0.0.0 against 0.1.0 fails. A root `Cargo.lock` whose `shadows-core` entry is behind the `core` part fails naming `Cargo.lock`. Write `product-manifest.test.mjs`: with no previous `release/shadows.json` the product is `0.1.0`; `{web 0.1.0→0.2.0}` raises the product minor; `{core 0.1.0→0.1.1}` alone raises the patch; `{core patch, web minor, desktop patch}` raises the product **once**, by a minor; running it again with the same part versions as the previous manifest changes nothing (a re-run workflow never rises twice); the output lists all five parts and the commit SHA (`GITHUB_SHA`, or `git rev-parse HEAD` locally).
- [ ] RED: `node --test .github/scripts/versions-match.test.mjs .github/scripts/product-manifest.test.mjs`.
- [ ] Set `web/package.json` `"version": "0.1.0"` and refresh its lockfile with `npm --prefix web install --package-lock-only`.
- [ ] Write the configuration (adjusted only by R0's evidence):

```json
// release-please-config.json
{
  "$schema": "https://raw.githubusercontent.com/googleapis/release-please/main/schemas/config.json",
  "bump-minor-pre-major": true,
  "separate-pull-requests": false,
  "include-component-in-tag": true,
  "tag-separator": "-",
  "packages": {
    ".": {
      "component": "core", "release-type": "simple",
      "exclude-paths": ["web", "apps", "docs", ".github", "runtime", "code-intelligence"],
      "extra-files": [{ "type": "toml", "path": "/Cargo.toml", "jsonpath": "$.workspace.package.version" }]
    },
    "web": { "component": "web", "release-type": "node" },
    "apps/desktop": {
      "component": "desktop", "release-type": "node",
      "exclude-paths": ["apps/desktop/sidecar", "apps/desktop/hook"],
      "extra-files": [
        { "type": "json", "path": "src-tauri/tauri.conf.json", "jsonpath": "$.version" },
        { "type": "toml", "path": "src-tauri/Cargo.toml", "jsonpath": "$.package.version" }
      ]
    },
    "apps/desktop/sidecar": { "component": "aylul", "release-type": "node" },
    "apps/desktop/hook": { "component": "hook", "release-type": "rust" }
  }
}
// .release-please-manifest.json
{ ".": "0.1.0", "web": "0.1.0", "apps/desktop": "0.1.0", "apps/desktop/sidecar": "0.1.0", "apps/desktop/hook": "0.1.0" }
```

- [ ] `CI/release.yml`: on push to `main` only, `googleapis/release-please-action@v5` (id `release`) with the two files, `permissions: contents: write, pull-requests: write`; when it reports releases created, run `node .github/scripts/product-manifest.mjs` and attach `release/shadows.json` to a GitHub release tagged `shadows-v<product version>`. No installer, no signing. When `steps.release.outputs.prs_created` is `true`, the same job checks out `fromJSON(steps.release.outputs.pr).headBranchName`, runs `cargo update --workspace` at the root and `cargo update --manifest-path apps/desktop/src-tauri/Cargo.toml --workspace` (release-please leaves both lockfiles at the old crate versions, R0 finding 3), commits any change as `chore: refresh lockfiles for the release` and pushes it to that branch, then runs `versions-match.mjs` there. `versions-match.mjs` also compares the root `Cargo.lock`'s `shadows-core` and the desktop `Cargo.lock`'s own package against their part's version.
- [ ] `CI/ci.yml` Required — Linux: a step `Versions — every manifest of a part agrees` running `node .github/scripts/versions-match.mjs` and the two node tests.
- [ ] `CONTRIBUTING.md`: a table of commit scopes → part (`core`, `web`, `desktop`, `aylul`, `hook`), the rule that a part is chosen by the files a commit touches, not by its scope (so `web/src/desktop/` is `web`), that `!` marks a break, and that versions are never edited by hand.
- [ ] GREEN: the RED tests; `node .github/scripts/versions-match.mjs` on the branch exits 0; `npx release-please@16 release-pr --dry-run --trace ...` lists the five parts at 0.1.0 with no proposed release for unchanged parts.
- [ ] Commit `git commit -m "ci: release-please computes every part's version and the product manifest"`.

### R3 · Protocol versions announced and checked (backend + desktop, medium)

**Why:** a part must know whether it can talk to the other before it tries.

**Files:** Create `R/version.rs`, `I/version_route.rs`. Modify `R/lib.rs`, `R/routes/core.rs`, `R/openapi.rs`, `R/external_wait.rs`, `R/failure/mod.rs`, `K/error.rs`, `R/contract.yaml`, `I/openapi.rs`, `I/grants.rs`, `api/openapi.json`, `docs/core/specs/2026-09-21-persistence-api-and-migrations-design.md`, MAP-B, `CI/ci.yml`; `DS/hooks/server.ts`, `DS/hooks/server.test.ts`, `DS/rpc.ts`, `DS/handlers.ts`, `DS/handlers.test.ts`, `DS/contract.yaml`; `DH/lib.rs`, `apps/desktop/hook/contract.yaml`; `D/src/sidecar/mod.rs`, `D/src/contract.yaml`.

**Interfaces:**

```rust
// R/version.rs — the only place these numbers are written.
pub(crate) const API: u32 = 1;
pub(crate) const EVENTS: u32 = 1;
pub(crate) const EXTERNAL_WAIT: u32 = 1;

#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Protocols { pub api: Vec<u32>, pub events: Vec<u32>, pub external_wait: Vec<u32> }
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Version { pub product: &'static str, pub core: &'static str, pub protocols: Protocols }

#[utoipa::path(get, path = "/api/version", tag = "meta",
    responses((status = 200, description = "Core's version and the protocol versions it serves", body = Version)))]
pub(super) async fn version() -> axum::Json<Version> {
    axum::Json(Version {
        product: "shadows",
        core: env!("CARGO_PKG_VERSION"),
        protocols: Protocols { api: vec![API], events: vec![EVENTS], external_wait: vec![EXTERNAL_WAIT] },
    })
}
```

The OpenAPI document's `info` gains `x-shadows-protocols: {"api":1,"events":1,"external_wait":1}`, written in `R/openapi.rs` from the same constants, so the web generator reads them without a second copy.

- [ ] Core tests in `I/version_route.rs`: `GET /api/version` answers 200 with `product: "shadows"`, `core` equal to `CARGO_PKG_VERSION`, each list `[1]`, with no desktop runtime configured (unlike `/api/runtime`); the OpenAPI `info.x-shadows-protocols` equals the route's numbers. In `I/grants.rs`: a `task-wait` body with `"protocol": 2` answers 400 `PROTOCOL_UNSUPPORTED` with `"supported":[1]` in its detail; a body without `protocol` behaves exactly as today.
- [ ] RED: `cargo test -p shadows --test version_route` and `cargo test -p shadows --test grants task_wait`.
- [ ] Register `crate::version::version` with `.routes(routes!(...))` in `R/routes/core.rs` beside `crate::openapi::serve`. Add `ErrorCode::ProtocolUnsupported` in `K/error.rs` and `Failure::protocol_unsupported(supported: &[u32])` (400) in `R/failure/mod.rs`. In `R/external_wait.rs` add `protocol: Option<u32>` to `TaskWait` (absent means 1); a value not equal to `EXTERNAL_WAIT` returns that failure before the bearer check.
- [ ] Amend the owner spec in place: a section "Versions" stating rules 1–6 of Layer 2 above and the 404 fallback table.
- [ ] Breaking-change check in `CI/ci.yml` Required — Linux, after the OpenAPI test: fetch `api/openapi.json` from `origin/main` to `$RUNNER_TEMP/base.json` and run `docker run --rm -v "$PWD:/w" -v "$RUNNER_TEMP:/b" tufin/oasdiff breaking /b/base.json /w/api/openapi.json --fail-on ERR`. When it fails and `R/version.rs` `API` did not rise in the same pull request, the step fails with "a breaking API change needs a new api protocol version". First run `oasdiff breaking --help` in the container; if the flags differ, stop and report.
- [ ] Hook ↔ sidecar: in `DH/lib.rs` replace the literal `"v": 1` with `const PROTOCOL: u32 = 1;`. In `DS/hooks/server.ts` add `export const HOOK_PROTOCOL = 1` and compare `value?.v !== HOOK_PROTOCOL`; on a mismatch only, reply `{}` (never block the agent) and write `aylul-sidecar: hook_protocol_unsupported\n` to stderr once per process. Test both in `DS/hooks/server.test.ts` and the hook's existing request test.
- [ ] Desktop ↔ sidecar: add the method `hello` to `METHODS` in `D/src/sidecar/mod.rs` and to `DS/handlers.ts`: params `{protocol: number}`, result `{protocol: 1}` when equal, error code `protocol_unsupported` (added to `ERROR_CODES` in `DS/rpc.ts`) otherwise. `Sidecar::start` calls `hello` with `SIDECAR_PROTOCOL = 1` before returning and fails start with that code. Tests: `DS/handlers.test.ts` for both answers; a Rust test in the sidecar module that a mismatched `hello` fails start.
- [ ] GREEN: the RED commands, `cargo test -p shadows --test openapi --test grants`, Wire, Desktop checks.
- [ ] Commit `git commit -m "feat(core): announce protocol versions and refuse unknown external-wait, hook and sidecar versions"`.

### R4 · The web reads the versions (frontend, small)

**Why:** the web must refuse plainly, or fall back, instead of failing in odd ways against a Core it does not match.

**Files:** Create `web/scripts/protocols.mjs`, `A/protocols.generated.ts`, `A/version.ts`, `A/version.test.ts`, `W/app/version-gate.tsx`, `W/app/version-gate.test.tsx`. Modify `web/package.json` (`gen:api`), `A/schema.d.ts`, `W/app-root.tsx`, `S/thread-registry.ts`, `S/thread-registry.test.tsx`, the api, app and stream contracts, MAP-F.

**Interfaces:** `protocols.generated.ts` exports `BUILT_FOR = {api:1, events:1, external_wait:1} as const`, written by `protocols.mjs` from `api/openapi.json` `info.x-shadows-protocols`. `A/version.ts` exports `versionQuery` (queryOptions, key `['version', DAEMON_URL]`, `staleTime: Infinity`, `retry: false`) and `type Compatibility = {kind:'ok'; streams:boolean; entryPages:boolean} | {kind:'older-core'} | {kind:'mismatch'; core:string}` with `compatibility(answer: Version | 'missing'): Compatibility`. `VersionGate({children})` sits in `W/app-root.tsx` **around `RouterProvider`**, inside `QueryClientProvider`, so no route, shell, sidebar or stream mounts before the check:

  ```text
  checking     → the existing PagePending skeleton; the router is not mounted
  ok           → children (per-key streams when `streams` is not shared)
  mismatch     → the plain message only; no other call. A 404 version answer, or no
                 shared `api` or `entry_pages` version, is a mismatch; the message says
                 "is older than" when Core is behind this web (amended 2026-12-19:
                 `older-core` and `entryPages` are gone, no array-route fallback)
  unreachable  → the existing DaemonProblem with Retry; Retry refetches the version
  ```

  `S/thread-registry.ts` exports `onReconnected(listener: () => void): () => void`, called when any stream of the client goes from `reconnecting` or `failed` to `live`; `VersionGate` subscribes and refetches `versionQuery` then, which covers a Core restarted on the same port. With no project open, the gate's own Retry and the `unreachable` → reachable transition refetch it.

- [ ] Tests in `A/version.test.ts`, one per row: a 404 answer gives an older `mismatch` (amended 2026-12-19, was `older-core`); `api:[1]` with `entry_pages:[1]` gives `ok`; `streams` absent gives `streams:false`; `entry_pages` absent gives an older `mismatch`; `api:[2]` gives `mismatch`. In `W/app/version-gate.test.tsx`: `mismatch` shows "Shadows' service (core <version>) does not match this window. Update or restart Shadows." and makes no other API call; while `checking` the router is not mounted and no other request is made; `reconnecting` → `live` and `failed` → `live` each refetch `versionQuery` once; `unreachable` shows Retry and recovers without a reload.
- [ ] RED: `npx vitest run src/api/version.test.ts src/app/version-gate.test.tsx`.
- [ ] Append `&& node scripts/protocols.mjs` to `gen:api`; run it; commit both generated files. In `W/app-root.tsx` wrap `RouterProvider` in `VersionGate`. Add `onReconnected` to the registry and test it in `S/thread-registry.test.tsx`. Export `useCompatibility()` from `A/version.ts` for the performance plan's P6 and P8.
- [ ] GREEN: the RED tests and the Web checks; CI's "API types match" step also covers `protocols.generated.ts`.
- [ ] Commit `git commit -m "feat(web): read Core's protocol versions and refuse a mismatched service plainly"`.

### R5 · Record what waits (docs, small)

**Files:** Modify `docs/aylul/future.md`.

- [ ] Add two rows, each naming this plan and its trigger (the first MVP installer): the release manifest with signed partial updates and serving the previous protocol version; an **About Shadows** page in Settings listing each part's version and whether their protocols agree.
- [ ] Commit `git commit -m "docs: partial updates and About Shadows wait for the first installer"`.
