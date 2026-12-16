# Versions, Protocols and Releases

**Status:** draft for Mohammed's approval, 2026-12-16. Decided in discussion the same day:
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
| `web` | the React client | `web/package.json` | 0.0.0 |
| `desktop` | the Shadows window (Tauri) | `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` | 0.1.0 in three places, by hand |
| `aylul` | AYLUL's Node sidecar inside Shadows | `apps/desktop/sidecar/package.json` | 0.1.0 |
| `hook` | the hook that connects agents | `apps/desktop/hook/Cargo.toml` | 0.1.0 |
| `runtime` | our agent runtime, later | its own workspace | not built |

NYLRA stays the name of the companion character (the activity mark). It is no longer the app's
name.

## 2. Three layers

```text
                 Shadows 0.3.0            the release a person installs
                      │  release manifest: which version of each part
   ┌──────────────┬───┴──────────┬─────────────┬──────────────┐
 desktop 0.3.0   core 0.5.2     web 0.4.1    aylul 0.2.0    hook 0.1.4      part versions (semver)
      └──────── they talk through protocols: api 1, events 1, hook 1, sidecar 1 ────────┘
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
| `hook` | hook ↔ core | `POST /api/external/task-wait` and the hook's calls | 1 |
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
   { "core": "0.5.2", "protocols": { "api": [1], "events": [1], "hook": [1] } }
   ```
   Each list holds the versions Core still serves: the current one and the one before it.
3. A client picks the highest version both sides know. With none in common it says so plainly
   ("Shadows' service is older/newer than this window; update or restart") instead of failing
   in odd ways.
4. A breaking change cannot slip by: CI compares the generated `api/openapi.json` with `main`
   using a breaking-change checker (`oasdiff`, a library for infrastructure); a breaking diff
   without a raised `api` number fails the build. Frame fixtures in `stream_frames` hold the
   `events` contract the same way.
5. The multiplexed stream's first `ready` frame repeats its version, so a client confirms the
   protocol on the connection it uses.

### Layer 3 · Release manifest and partial updates (later)

A release of Shadows carries a signed manifest naming each part's version and the protocols it
needs. The updater compares it with what is installed, downloads only the changed parts, checks
their signatures, and updates parts together when a protocol requires it. This needs an
installer (today `bundle.active` is `false`), signing keys and an update server, so it waits for
the first MVP installer and goes to `docs/aylul/future.md` with this plan as its reference.

## 3. Tasks

Order: R1 → R2 → R3; R4 and R5 after R1. R1 and R4 touch different files and can run side by
side.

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
  `shadows-backend/api/nylra-v1.d.ts`). OPEN: rename them with that backend's owner; closes when
  Mohammed decides whether the backend keeps its name.
- The new identifier means a new data folder. Nothing is installed yet, so nothing is migrated.
- Tests: the desktop gate (`aylul.yml`), the bootstrap Playwright test, a search that finds no
  `NYLRA` as the app's name outside the character and the backend API.

### R2 · Release tooling computes every part's version (backend, medium)

- Add `release-please-config.json` and `.release-please-manifest.json` with the five parts,
  their paths, exclusions and the desktop `extra-files`; set `web` to 0.1.0 in the manifest so
  every part starts at 0.1.0.
- Add `.github/workflows/release.yml`: release-please on `main`, opening the release pull
  request; tags and GitHub releases per part when it merges. No installer is built yet.
- Add the CI check that every manifest of a part equals `.release-please-manifest.json`.
- Commit style: `CONTRIBUTING.md` names the Conventional Commit types and scopes and which part
  each scope reaches.
- Tests: a dry run (`release-please release-pr --dry-run`) on the branch lists the five parts
  with their next versions; the manifest check fails when one manifest is edited by hand.

### R3 · Protocol versions announced by Core (backend, medium)

- `shadows-http`: one constant per protocol (`api`, `events`, `hook`), `GET /api/version`
  answering Core's version (from the crate) and the protocol lists. Its line in the
  `shadows-http` contract, its schema in `api/openapi.json`, and the decision in the Core API
  owner spec (`docs/core/specs/2026-09-21-persistence-api-and-migrations-design.md`), amended
  in place.
- `hook`: sends its `hook` version with `task-wait`; Core refuses an unknown one with a clear
  error.
- `sidecar`: the desktop sends its `sidecar` version in its first message; the sidecar refuses
  an unknown one.
- CI: the `oasdiff` breaking-change check against `main`.
- Tests: the route answers outside the desktop; the hook and sidecar refusals; a removed field
  in a fixture schema fails the breaking-change check unless `api` rises.

### R4 · The web reads the versions (frontend, small)

- `gen:api` writes the protocol numbers the web was built against; the client reads
  `GET /api/version` once per daemon origin and shows the plain mismatch message when no
  version is shared.
- Tests: matching versions start normally; a Core that serves only `api` 2 shows the message
  and makes no other call.

### R5 · Record Layer 3 (docs, small)

- `docs/aylul/future.md`: the release manifest and partial updates, with this plan as reference
  and the trigger that starts it (the first MVP installer).
