# Extensions in the web: fixture journeys and layout check

**Date:** 2026-12-14. **Base commit:** `7cb9990c` (branch `codex/codex-cli-0.175`). **Task:** F7 of
the native extensions plan `docs/frontend/plans/2026-12-13-native-extensions.md` at `ec9a1dbe`.
Backend evidence: [2026-12-14-native-extensions.md](2026-12-14-native-extensions.md).

A fixture row is not provider acceptance. A row marked "not run" proves nothing.

## Automated (fake daemon, happy-dom)

`npx vitest run src/app/extensions/extension-flow.test.tsx`: 7 passed. With the
related suites (`src/app/extensions`, `sidebar.test.tsx`, `plugins.test.tsx`,
`agent-setup.test.tsx`, code map, architecture): 132 passed. Typecheck, lint and build pass.

| Test | What it proves | Result |
|---|---|---|
| `agent_marketplace_keyboard_round_trip` for claude-code/planner, codex/planner, claude-code/ui_ux, codex/ui_ux | Agent access, Browse marketplace, Load more, open a second-page item, Back returns focus to the same row with the loaded window kept, Back to agent keeps role, CLI and panel; no change POST and no access PUT | pass x4 |
| removed project | "Project unavailable", no Back to agent, no write to project p2 | pass |
| Escape in an installation review | Review closes, Review installation returns, no POST | pass |
| unavailable Codex, long Arabic name, failed detail | Claude Code stays usable, name wraps with `dir=auto`, "Extension unavailable" with Retry, Settings reachable | pass |

The red step could not be shown: focus restoration by item key was already built
in F6, so the new tests passed on first run once a fixture key without spaces was used.

## Layout check against the approved reference

Chromium 156 (Playwright) against `vite` dev, API answered from the fake daemon table, synthetic
project p1 and eight catalog rows (one long Arabic name). Widths 390, 736, 945 and 1440 for the
catalog (sidebar shown); detail at 390, 736, 945 and 1440 (light screenshot path, app theme dark).
Only the app's own dark theme was captured; a light theme, reduced motion and the sidebar-hidden
state at each width were not captured. Observed: no clipping, the Arabic name wraps, one column
below 640 px and two above, the detail stacks without overflow. No layout correction was made.

Differences from `shadows-extensions.html` (not restyled, awaiting a ruling):

- Letter icons instead of the reference pictograms.
- `surface-panel` cards instead of divider tiles.
- Provider switch is a left pill pair under the title, not a segmented control at top right with CLI icons.
- Tabs use a neutral underline and no Installed count; the reference uses violet and a count badge.
- No "Popular" heading and no "Agent access" link on the catalog.
- Search placeholder is "Search by name or description", not "Search Codex marketplace".
- Install is a bare plus, and Installed is a text label with a check, not a boxed button and a ringed check.
- The featured banner is hidden unless Core names a valid featured item (by design); none was shown.
- The sidebar here lists no project tree in the capture because the fixture table is empty of threads.

## Real providers

Not run. Live CLI acceptance is pending Mohammed's human run with disposable, signed-in profiles.
No installation, removal or account change was made.

| Provider | Role | Path | Status |
|---|---|---|---|
| Claude Code | Planner, designer | browse, install, grant, reopen | not run |
| Codex | Planner, designer | browse, install, grant, reopen | not run |
