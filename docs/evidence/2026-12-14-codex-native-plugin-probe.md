# Codex native plugin exposure probe

**Date:** 2026-12-14. **Codex CLI:** 0.177.3 (`codex-win32-x64`). **Base commit:** `cc40e66f` (B8, which pastes a selected `SKILL.md` into the instructions).

Question: can a Codex Planner or designer receive one selected plugin, and one selected skill of it, the way Codex loads plugins natively, with the rest of the profile closed?

## Setup

- A temporary `CODEX_HOME` and a local marketplace `probe-market` with two plugins, installed with `codex plugin marketplace add` and `codex plugin add`:
  - `kit`: skills `layout` and `color`, and an MCP server `docs` (a node process that writes a marker file when it starts).
  - `other`: skill `stray`.
- `codex app-server` launched as Shadows launches it (`features.apps=false`, `features.hooks=false`, untrusted project root, the env Shadows passes: `PATH`, `HOME`, `TMPDIR`, `LANG`, `LOCALAPPDATA`, `PROGRAMDATA`, `CODEX_HOME`), plus the overrides below. Each run: `initialize`, `skills/list` with `forceReload`, `thread/start`, wait 6 s, read the marker.
- No model turn ran: the temporary home has no login. Results are what Codex loads and starts, not what a model invoked.

## Results

| Run | Overrides | Probe skills listed | MCP `docs` started |
|---|---|---|---|
| A2 | `features.plugins=false` (today) | none | no |
| B | `features.plugins=true`, `plugins._default.enabled=false`, `plugins."kit@probe-market".enabled=true` | `kit:color`, `kit:layout`, `other:stray` | yes |
| D | `features.plugins=true`, `plugins."kit@probe-market".enabled=false` | `kit:color`, `kit:layout`, `other:stray` | yes |
| F | `features.plugins=true`, `plugins={"kit@probe-market"={enabled=true,mcp_servers={docs={enabled=false}}},"other@probe-market"={enabled=false}}` | `kit:color`, `kit:layout` | no |
| G | F plus `skills.config=[{name="kit:color",enabled=false}]` | `kit:layout`, `kit:color (disabled)` | no |

## Findings

1. **Narrow native exposure works (run G).** One `-c plugins={…}` inline table that names every installed plugin, the selected one `enabled=true` and the rest `enabled=false`, plus `mcp_servers.<name>.enabled=false` inside the selected plugin's entry for each unselected server, plus `skills.config` entries with `enabled=false` for each unselected skill of the selected plugin, leaves exactly the selected skill enabled and starts no unselected server. Hooks and apps stay off.
2. **`plugins._default.enabled=false` does not close installed plugins (run B).** `codex plugin add` writes an explicit `enabled = true` per plugin to `config.toml`, and an explicit entry overrides `_default`. Shadows must name every installed plugin.
3. **A dotted `-c` key with a quoted plugin name is ignored (run D).** `-c plugins."kit@probe-market".enabled=false` changed nothing. Only the whole `plugins` inline table applies.
4. **A plugin's MCP servers start with it.** Enabling `kit` started `docs` (runs B, D) unless the server is disabled inside the plugin's entry.
5. **Present today, separate from this change:** under today's launch (A2), Codex already lists 38 skills from the person's own user skill folders (for example `brainstorming`, `aws-cdk`, `mmx-cli`), because `HOME` is passed. The current isolation does not close user skills.

## Not shown

- A model turn invoking the selected skill, and the unselected one refused: needs a signed-in home.
- `skills/list` marks `kit:color` disabled but still lists it; whether a model can invoke a listed-but-disabled skill by name was not tested.
