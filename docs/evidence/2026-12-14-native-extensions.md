# Native extensions: project and provider matrix

**Date:** 2026-12-14. **Base commit:** `d99736b9`. **Task:** B9 of
[the native extensions plan](../backend/plans/2026-12-13-native-extensions.md#task-b9-exercise-the-full-project-and-provider-matrix).

This file records what ran. A row marked "not run" is not evidence of anything,
and no fixture row is provider acceptance.

## Automated, fake CLI and fake ACP

`cargo test -p shadows -p fake-acp --features fake-acp/test-support --test native_extension_flow`
(`crossed_sessions_never_share_authority`): 1 passed.

Each pairing runs on a fresh project, served over HTTP and `/mcp`, with a
Planner, a linked designer (from a design offer) and a standalone designer.
The designer's CLI installs a fixture package `layout` with two skills
(`layout`, `sibling`) through the change routes, then enables `layout` for
`ui_ux` through project access.

| Planner | Designer | Result |
|---|---|---|
| Claude Code | Claude Code | pass |
| Claude Code | Codex | pass |
| Codex | Claude Code | pass |
| Codex | Codex | pass |

What each pairing asserts:

- The designer opening carries `layout:layout` only; the unselected sibling is absent.
- The Planner role, the Planner's own CLI and another project get no native item.
- Over `/mcp` with each thread's own grant: the Planner lacks `mockup_save`; the
  linked designer has `design_session_report` and lacks `design_target_suggest`;
  the standalone designer has `design_target_suggest` and lacks
  `design_session_report`; neither designer has `plan_edit`. Calling the missing
  tool through the MCP entry point answers "tool not found".
- An overbroad inventory (the standalone designer given `design_session_report`)
  is rejected by the same check, so the test detects leakage.
- After the installed `SKILL.md` changes, the next opening leaves the item out
  with one reason. After the item is revoked, nothing is left out. Removing the package
  through the change route succeeds.
- The standalone designer's history, the AYLUL library listing, a library file
  and the project's `CLAUDE.md` are unchanged at the end.

The related targets also pass: `native_catalog`, `native_inventory`,
`native_changes`, `native_codex_changes`, `native_access`, `mcp_tools`,
`design_sessions`, `independent_design` (package `shadows`), and `native_claude`,
`native_codex` (package `shadows-core`).

## Real providers

Not run. Each row needs a disposable, signed-in profile per CLI; the plan
forbids changing the developer's own plugin inventory during tests, and none was
available to this run.

| Provider | Role | Entry path | Item kind | Status |
|---|---|---|---|---|
| Claude Code | Planner, designer | open, resume, fork | skill, plugin, MCP | not run |
| Codex | Planner, designer | open, resume, fork | skill, plugin, MCP | not run |

The Codex loading mechanism (one per-session `plugins={...}` table plus
`skills.config`) has its own probe without a model turn:
[2026-12-14 Codex native plugin probe](2026-12-14-codex-native-plugin-probe.md).
The native capability matrix in the
[owner spec](../backend/specs/2026-12-13-native-extensions.md#revocation-independent-of-discovery)
stays OPEN, and every real row stays blocked, until a signed-in run (paired
with F7) records its positive and negative traces.
