# release-please trial on Shadows (R0, B-304)

Date: 2026-12-18. Plan: [versions and releases](../backend/plans/2026-12-16-versions-and-releases.md), R0.

## Setup

- Private scratch repository `mohammedtaha-ai/shadows-release-trial`: one snapshot commit of
  `c7a66515`'s tree (no history), then one commit adding R2's `release-please-config.json`
  (exactly as in the plan, plus `bootstrap-sha` set to the snapshot) and
  `.release-please-manifest.json` with all five parts at 0.1.0.
- `release-please@16` CLI, `release-pr --dry-run --trace --target-branch=trial/<n>`.
- One branch per scenario, each made from the same `main`, holding one commit that appends a
  comment line to the named file. A tenth branch `trial/all` holds all nine commits.

## Results per scenario

| # | Commit | Path | Expected | Proposed | Files it would change |
|---|---|---|---|---|---|
| 1 | `feat(web)` | `web/src/app/home.tsx` | only web | web 0.2.0 | `web/package.json`, `web/package-lock.json`, `web/CHANGELOG.md`, manifest |
| 2 | `fix(core)` | `crates/core-threads/src/lib.rs` | only core | core 0.1.1 | `Cargo.toml` (`[workspace.package] version`), `CHANGELOG.md`, manifest |
| 3 | `fix(hook)` | `apps/desktop/hook/src/lib.rs` | only hook | hook 0.1.1 | `hook/Cargo.toml`, `hook/Cargo.lock`, `hook/CHANGELOG.md`, manifest |
| 4 | `feat(aylul)` | `apps/desktop/sidecar/src/app.ts` | only aylul | aylul 0.2.0 | `sidecar/package.json`, `sidecar/package-lock.json`, `sidecar/CHANGELOG.md`, manifest |
| 5 | `fix(desktop)` | `apps/desktop/src-tauri/src/lib.rs` | only desktop | desktop 0.1.1 | `apps/desktop/package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `CHANGELOG.md`, manifest |
| 6 | `fix(desktop)` | `web/src/desktop/auth.ts` | only desktop | **nothing** | none |
| 7 | `fix(desktop)` | `web/src/app/desktop/activity.tsx` | only desktop | **nothing** | none |
| 8 | `feat(web,core)` | one file in `web/`, one in `crates/` | web and core | core 0.2.0, web 0.2.0 | rows 1 and 2 together |
| 9 | `docs` | `docs/README.md` | nothing | nothing | none |
| all | the nine above | | each part once | core 0.2.0, web 0.2.0, desktop 0.1.1, aylul 0.2.0, hook 0.1.1 | the union, one pull request |

## Findings

1. **`exclude-paths` works for the root package.** Rows 1, 3, 4, 5 and 9 leave core untouched;
   row 2 raises core alone. The parts stay independent.
2. **Code under `web/` cannot raise desktop.** release-please assigns a commit to a package only
   by the package's one folder; `exclude-paths` removes rows 6 and 7 from web, and nothing gives
   them to desktop. There is no option to add a second folder to a package. The commit scope
   (`desktop`) is not used for assignment.
3. **Two lockfiles are left stale.** Core (`simple`) and desktop (`node` with `extra-files`)
   change their `Cargo.toml` version, but not `Cargo.lock` (root) or
   `apps/desktop/src-tauri/Cargo.lock`, which both record the workspace crates' versions
   (`shadows-core 0.1.0`, `nylra-desktop 0.1.0`). `cargo build --locked` would then refuse the
   release branch. The hook (`rust`) updates its own `Cargo.lock`. The three `package-lock.json`
   files are updated.
4. `web/package.json` is at 0.0.0 today, so row 1 rewrote 0.0.0 to 0.2.0; R2 sets it to 0.1.0 first.
5. The root `CHANGELOG.md` becomes Core's changelog.

The non-dry-run application was not needed: the dry run lists every file each release changes,
and finding 3 follows from the lockfile contents above. No part was built (one build cache).
