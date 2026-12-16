# Versions, Protocols and Releases

**Status:** draft for Mohammed's approval, 2026-12-16, amended after a second review the same day (hook and external wait separated, R0 trial, compatibility rules, release manifest, late-work and data-folder decisions). Decided in discussion the same day:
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
| `web` | the client a person opens in a browser: everything under `web/` except `web/src/desktop/` | `web/package.json` | 0.0.0 |
| `desktop` | what only the desktop has: its Rust (`apps/desktop/src-tauri/`), its own UI (`apps/desktop/src/`: companion, studio) and the desktop-only parts of the main window (`web/src/desktop/`, and later the built-in browser) | `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` | 0.1.0 in three places, by hand |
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
| Something only the desktop has (its Rust, companion, studio, `web/src/desktop/`, the built-in browser) | `desktop` | rises |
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
  - `web/src/desktop/` belongs to `desktop`, not `web`. release-please roots a part at one folder,
    so R0 proves how a commit there reaches `desktop` (a second path for the part, or our own
    small attribution step); `web` excludes that folder either way.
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
   | `/api/version` answers 404 (a Core from before this plan) | treats it as `api` 1 and `events` 1, without streams or pages |
   | `api` shared | starts normally |
   | `streams` not shared | uses the per-key streams |
   | `entry_pages` not shared | reads the whole conversation as today |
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

## 3. Tasks

Order across both plans: R0 and the performance plan's P0 first (they check assumptions), then R1 and P1, then R2 → R3 → R4 before the performance plan's P5 and P7. Here: R0 → R2. R1 and R3 do not depend on R0. R4 after R3. R5 any time. R1 and R3 touch
different files and can run side by side.

### R0 · Trial release-please on this repository (backend, small)

- On a throwaway branch, configure the five parts and run `release-please release-pr --dry-run --trace`
  against commits made for the trial. A dry run only prints the proposed changes, so then apply
  them on that branch (`release-please release-pr` against a throwaway fork or a local
  repository copy) and build and test the result. Each row must hold:

  | Commit | Expected |
  |---|---|
  | `feat(web): …` | only `web` rises |
  | `fix(core): …` in `crates/` | only `core` rises; every crate inheriting `version.workspace` and `Cargo.lock` follow |
  | `fix(hook): …` in `apps/desktop/hook/` | only `hook` rises, not `desktop` |
  | `feat(aylul): …` in `apps/desktop/sidecar/` | only `aylul` rises, not `desktop` |
  | a change in `apps/desktop/src-tauri/` | `desktop` rises in all three manifests together |
  | a change in `web/src/desktop/` | `desktop` rises, `web` does not |
  | one commit touching web and core | both rise |
  | `docs: …` only | nothing rises |

- Check every lockfile after the applied run: the root `Cargo.lock`, `apps/desktop/src-tauri/Cargo.lock`,
  `apps/desktop/hook/Cargo.lock` and the three `package-lock.json`; then build each part and run
  its gate.
- Check the product step: a web-only rise and a core-only rise each give a new product version
  while `desktop` keeps its number. Record the results as dated evidence. If the Rust strategy cannot carry
  `crates/*` with the inherited version, stop and report before R2: the fallback is a small
  script of ours that release-please calls through `extra-files`, decided then.
- Delete the trial branch once the evidence is written.

### R1 · Rename the desktop app to Shadows (desktop, medium)

- `tauri.conf.json`: `productName` `Shadows`, `identifier` `app.shadows.desktop`.
- `apps/desktop/src-tauri/Cargo.toml` and `apps/desktop/package.json`: `nylra-desktop` →
  `shadows-desktop`; `main.rs` calls `shadows_desktop::run()`.
- `windows/mod.rs`: tray id, tooltip, "Open Shadows" and "Quit Shadows". `lib.rs`: the
  startup failure text.
- Test temp names in `native_login/protected_store.rs`; `tests/desktop-bootstrap.spec.ts`;
  `apps/desktop` docs and `docs/aylul` mentions of the app's name.
- **Not renamed in this task:** the generated `nylra-v1.d.ts` and `NYLRA_BACKEND_URL` /
  `NYLRA_DEV_CA`, which name the separate account backend's API (owner
  `shadows-backend/api/nylra-v1.d.ts`). OPEN: the account backend is to be rebuilt from scratch
  (Mohammed, 2026-12-16); its name, its API file and these two variables are decided with that
  rebuild. Closes when the rebuilt backend's plan names its API.
- The new identifier means a new data folder (`%APPDATA%\app.shadows.desktop`). Mohammed decided
  2026-12-16 that the data under `app.nylra.desktop` (sign-in and local settings) is not carried
  over: the first start of Shadows signs in afresh. The old folder is left untouched for him to
  delete.
- Tests: the desktop gate (`aylul.yml`), the bootstrap Playwright test, a search that finds no
  `NYLRA` as the app's name outside the character and the backend API.

### R2 · Release tooling computes every part's version (backend, medium)

- Add `release-please-config.json` and `.release-please-manifest.json` with the five parts,
  their paths, exclusions and the desktop `extra-files`, as proven in R0. In the same commit set
  `web/package.json` to 0.1.0, so every part starts at 0.1.0 and the manifest check passes from
  the first run.
- Add `.github/workflows/release.yml`: release-please on `main`, opening the release pull
  request; tags and GitHub releases per part when it merges. No installer is built yet.
- Add the CI check that every manifest of a part equals `.release-please-manifest.json`.
- The release workflow also writes `release/shadows.json`, the product manifest, from the
  manifest file: `{"product":"Shadows","version":…,"components":{"desktop","core","web","aylul","hook"}}`.
  The product has **its own version**, not the desktop's: it rises whenever any part it contains
  rises, by the largest step among them (a part's minor rise makes a product minor rise, only
  patches make a product patch). This rule is ours, a small step in the release workflow that
  reads the parts' new versions; it is generated, never edited. So a web-only or core-only change
  still gives a new Shadows version, while `desktop` keeps its number.
- Commit style: `CONTRIBUTING.md` names the Conventional Commit types and scopes and which part
  each scope reaches.
- Tests: a dry run (`release-please release-pr --dry-run --trace`) on the branch lists the five parts
  with their next versions; the manifest check fails when one manifest is edited by hand.

### R3 · Protocol versions announced by Core (backend, medium)

- `shadows-http`: one constant per protocol (`api`, `events`, `external_wait`), `GET /api/version`
  answering the product name, Core's version (from the crate) and the protocol lists. Its line in the
  `shadows-http` contract, its schema in `api/openapi.json`, and the decision in the Core API
  owner spec (`docs/core/specs/2026-09-21-persistence-api-and-migrations-design.md`), amended
  in place.
- `external_wait`: the request carries its version; Core refuses an unknown one with a clear
  error and its own version list.
- `hook`: the hook's `v` and the sidecar's accepted value become one constant on each side, and
  the sidecar refuses an unknown `v` with a plain answer the hook prints.
- `sidecar`: the desktop sends its `sidecar` version in its first message; the sidecar refuses
  an unknown one.
- CI: the `oasdiff` breaking-change check against `main`.
- Tests: the route answers outside the desktop; the external-wait, hook and sidecar refusals; a removed field
  in a fixture schema fails the breaking-change check unless `api` rises.

### R4 · The web reads the versions (frontend, small)

- `gen:api` writes the protocol numbers the web was built against; the client follows the table
  in Layer 2 rule 4.
- Tests: one per row of that table, including a 404 from an older Core and a re-read after a
  reconnect to a Core with a different version.

### R5 · Record Layer 3 (docs, small)

- `docs/aylul/future.md`: the release manifest and partial updates, and supporting the previous
  protocol version, with this plan as reference and the trigger that starts them (the first MVP
  installer).
- `docs/aylul/future.md`: an **About Shadows** page in Settings listing each part's version and
  whether their protocols agree, for diagnosis and support.
