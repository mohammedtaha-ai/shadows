# Native access probe: what each real agent sees with a granted plugin

**Date:** 2026-12-15. **Base commit:** `a2a7d6f3`. **Task:** B11 of
[the native extensions plan](../backend/plans/2026-12-13-native-extensions.md#task-b11-probe-what-each-real-agent-sees-with-a-granted-plugin).
**CLIs:** Claude Code 2.1.347 through `@anthropic-ai/claude-agent-sdk` 0.3.318
(the SDK the pinned ACP adapter uses), model `sonnet`; Codex CLI 0.177.3
(`codex-win32-x64`), `codex app-server`, and the Codex rows rerun on 0.177.4
(finding 7). Both signed in on the subscription.

## Setup

- A scratch marketplace `probe-market` with two plugins, deleted after the run:
  - `probe`: skills `probe-a` (code word `ALPHA-7731`) and `probe-b`
    (`BRAVO-4419`), an MCP server `probedocs` and a `SessionStart` /
    `UserPromptSubmit` hook. The server and the hook each append to a marker file.
  - `other`: skill `probe-other` (`OTHER-9902`).
- Installed with the CLIs into the Claude user profile
  (`claude plugin marketplace add`, `claude plugin install`) and into the
  dedicated Shadows Codex home `%LOCALAPPDATA%\shadows\codex-home`
  (`codex plugin marketplace add`, `codex plugin add`), and removed the same way
  at the end. `~/.claude/settings.json` and the Codex `config.toml` were
  byte-equal to their backups afterwards.
- A scratch git project as `cwd`. No Shadows daemon and no `shadows` MCP server
  were involved: the probe measures what the CLI loads from the launch options.

## Launch options

**Claude Planner** (as `Setups::for_opening` and `SessionSetup::meta` build it):
`tools: [Read, Grep, Glob, WebSearch, WebFetch, ToolSearch, Agent, TodoWrite, Bash, Skill]`,
`settingSources: []`, `strictMcpConfig: true`, `allowedTools: [mcp__shadows__*]`,
`plugins: [{type: local, path: <copied folder>}]`, where the folder is a plugin
`shadows-skills` holding copies of `probe-a` and `probe-b`, and
`skills: [shadows-skills:probe-a, shadows-skills:probe-b]`. Every tool call allowed.

**Claude designer:** a copy of the managed `crates/core-projects/assets/ui-ux.md`
at `.claude/agents/ui-ux.md` with `skills: [probe:probe-a, probe:probe-b]` added
to its front matter; `agent: ui-ux`, `settingSources: [user, project, local]`,
`strictMcpConfig: true`, `tools: [Read, Grep, Glob]` (no `Skill`). Confirmed once
more with `claude -p --agent ui-ux --setting-sources user,project,local --strict-mcp-config --tools Read`.

**Codex Planner and designer:** `codex app-server --listen stdio://` with
`CODEX_HOME` the dedicated home and `-c` `features.apps=false`,
`features.plugins=true`, `features.hooks=false`, `features.multi_agent=false`,
`web_search="disabled"`, the project untrusted, and
`plugins={"probe@probe-market"={enabled=true,mcp_servers={"probedocs"={enabled=false}}},"other@probe-market"={enabled=false}}`.
The two roles differ only in their developer instructions; the launch is the
same. Not reproduced: Shadows' `ask` permission profile and `windows.sandbox`;
the probe used `approvalPolicy: never`, `sandbox: read-only`.

## Results

| Run | Skills the agent was given | Called or used | Absent | Hook ran | `probedocs` started |
|---|---|---|---|---|---|
| Claude Planner | `shadows-skills:probe-a`, `shadows-skills:probe-b` | both launched through `Skill` | `probe-other`, `other:probe-other`, `probe:probe-a`: "Unknown skill" | no | no |
| Claude Planner, `probe-b` left out | `shadows-skills:probe-a` | `probe-a` launched, answered `ALPHA-7731` | `shadows-skills:probe-b` "Unknown skill"; `simplify` (a builtin skill): "not in this session's skills allowlist" | no | no |
| Claude designer | none preloaded (no code word in context) | none | n/a | **yes**, both events | no |
| Codex Planner | `probe:probe-a`, `probe:probe-b` in `skills/list` and named by the model | listed; reading `SKILL.md` was blocked by the probe's sandbox, so no code word | `other:probe-other` | no | no |
| Codex designer | same as the Planner | same | `other:probe-other` | no | no |
| Codex Planner, `skills.config=[{name="probe:probe-b",enabled=false}]` | `probe:probe-a` | listed | `probe:probe-b` (listed as disabled, model reports it unavailable), `other:probe-other` | no | no |

## Findings

1. **Claude Planner: isolated.** Its init lists Claude Code's builtin skills
   (`design`, `simplify`, `plugin-authoring`, …) and the five `@builtin`
   plugins, but the session `skills` list is an allowlist: the model saw only
   the listed skills and a builtin skill call was refused. No user plugin, its
   hook or its server loaded (`settingSources: []`). Leaving a skill out of the
   copied folder and the list removes it.
2. **Claude designer: the agent file's `skills:` is not preloaded when the agent
   runs as the main thread.** With `agent: ui-ux` the model had no probe skill
   text in its context, by the SDK and by `claude -p --agent`. Per the plan this
   stops step 2: **B12's designer route (write `skills:` into `ui-ux.md`) needs
   another design.** The `probe-b`-left-out variant was not run on this route.
3. **Claude designer: user plugins leak.** With user settings read, every enabled
   user plugin loads: its init listed 69 skills, among them `probe:probe-a`,
   `probe:probe-b`, `other:probe-other` and the person's `superpowers:*`,
   `codex:*`, `frontend-design:*`. The `probe` hook ran on `SessionStart` and
   `UserPromptSubmit`, and the person's own `superpowers` and `i-have-adhd`
   hooks injected text. Without the `Skill` tool the model could not invoke a
   skill, but hook-injected text reached it. `strictMcpConfig` held: no user
   plugin MCP server started and no `mcp__` tool was present.
4. **Codex Planner and designer: isolated, apart from `HOME`.** The inline
   `plugins` table exposes exactly the enabled plugin's two skills; the other
   installed plugin is absent; the plugin's server stays off with
   `mcp_servers.<name>.enabled=false`; hooks stay off. `skills.config` with
   `enabled=false` hides a single skill from the model (`skills/list` still
   reports it, marked disabled). The 38 further skills come from the person's
   own `HOME` folders, recorded and not counted (Mohammed's ruling,
   [future.md](../core/future.md) "Codex sessions see the person's own skills").
   The `openai-curated-remote` plugins in the cache were not loaded.

5. **Claude designer on the Planner route: isolated, with its agent file in
   effect.** A follow-up run on the same date, approved by Mohammed:
   `agent: ui-ux`, `settingSources: ["project"]`, `strictMcpConfig: true`,
   `tools: [Read, Grep, Glob, Skill]`, the copied `shadows-skills` folder holding
   `probe-a` and `probe-b`, and `skills: [shadows-skills:probe-a]`. The project
   `.claude/agents/ui-ux.md` was the unmodified managed asset.
   - The agent loaded (`ui-ux` among the init agents); the model quoted the
     asset's first sentence, "You are this project's UI/UX designer."
   - Only `shadows-skills:probe-a` was listed to the model; it launched and the
     model answered `ALPHA-7731`. `shadows-skills:probe-b` (copied into the folder
     but not listed) and the builtin `simplify` were refused as "not in this
     session's skills allowlist"; `probe-other`, `other:probe-other` and the
     person's `superpowers:brainstorming` were "Unknown skill".
   - No user plugin loaded: the init's plugins were `shadows-skills@inline` and
     the five `@builtin` ones only. No hook text reached the model (the person's
     `superpowers` and `i-have-adhd` hooks, which fired under user sources, did
     not). No MCP server and no `mcp__` tool.
   - Caveat: the probe plugins had already been removed from the user profile
     before this run, so the absence of user plugins is shown by the person's
     own installed plugins (`superpowers`, `codex`, `frontend-design`,
     `i-have-adhd`, …), not by `probe`/`other`.
6. **Codex, plugins installed from OpenAI's remote catalog: isolated.** A
   follow-up run on the same date, approved by Mohammed; nothing was installed
   or removed. The dedicated home holds four remote installs under
   `plugins/cache/openai-curated-remote/<name>/<version>/`, each with a
   `.codex-remote-plugin-install.json` naming its `remote_plugin_id`, and no
   entry in `config.toml`: `superpowers` 7.1.0 (15 skills, no servers, hooks or
   apps), `plugin-management` 0.1.0, `work-pets` 0.1.6 and `visualize` 1.0.131
   (each declares an app in `.app.json`).
   - **Key.** The CLI names a remote install `<name>@openai-curated-remote`;
     that key in the inline `plugins` table switches it.
   - **Controls.** `features.plugins=true` with an empty table: no remote
     plugin skill (38 skills, the `HOME` ones). All four keys `enabled=true`:
     58 skills, including `plugin-management:plugin-management`,
     `visualize:visualize` and `work-pets:{create-pet,pets,update-pet}`. Unlike
     marketplace installs (finding 2 of the
     [Codex probe](2026-12-14-codex-native-plugin-probe.md)), a remote install
     is off unless its key is enabled.
   - **The grant.** `plugins={"superpowers@openai-curated-remote"={enabled=true},`
     the other three `={enabled=false}}` and
     `skills.config=[{name="superpowers:brainstorming",enabled=false}]`, the
     rest of the launch as above. `skills/list`: the 15 `superpowers:*` skills,
     `superpowers:brainstorming` marked disabled, 53 in all. In a live turn the
     Planner and the designer each named the other 14 `superpowers:*` skills as
     available and `superpowers:brainstorming`, `visualize:visualize`,
     `work-pets:pets` and `plugin-management:plugin-management` as unavailable.
     Neither turn invoked a skill (the prompt said to run nothing), so "can use"
     is shown by the model's list, not by a skill body.
   - **Servers, hooks, apps.** No MCP tool call, no MCP startup event and no
     approval request in either turn; the designer reported no MCP tool and no
     app or connector. `features.apps=false` and `features.hooks=false` held.
   - **Network.** With `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY` set to a dead
     address, `skills/list` returned the same 53 skills (15 `superpowers:*`,
     `brainstorming` disabled), while a model turn under the same proxy never
     completed. Listing a remote plugin's skills needs only the local cache;
     the turn needs the network for the model, as any turn does.
7. **Codex 0.177.4 rerun (same date): both Codex cases match 0.177.3.** The
   same launch and driver, the `codex.exe` of `codex-win32-x64` 0.177.4.
   - **Marketplace plugins (finding 4): matches.** The scratch `probe` and
     `other` plugins were installed in the dedicated home with
     `codex plugin marketplace add` and `codex plugin add`, and removed the same
     way afterwards; `config.toml` was byte-equal to its backup at the end.
     Planner and designer: `skills/list` gave `probe:probe-a`, `probe:probe-b`
     (40 in all with the `HOME` ones); each model named those two and called
     `other:probe-other` unavailable. With `probe:probe-b` off in
     `skills.config`: `probe:probe-b (disabled)` in `skills/list`, and the model
     reported it unavailable. No server or hook marker was written in any run;
     no `mcp__` tool from a plugin server. Reading a `SKILL.md` was again
     refused by the probe's sandbox.
   - **One unexplained answer.** In the `probe-b`-off run the model also named
     `plugin-management:plugin-management`, `visualize:visualize` and
     `work-pets:{create-pet,pets,update-pet}` (the remote installs, not in the
     `plugins` table) as available, although `skills/list` in that same run did
     not list them. Three reruns of that launch did not repeat it: asked to
     copy its skills list verbatim, the model gave only `probe:probe-a`, from
     `## Skills` in its developer instructions; asked whether `visualize`,
     `work-pets` or `plugin-management` appear in its context, it answered
     absent twice, once quoting a "Visualizations" paragraph of Codex's own
     instructions. Recorded as unexplained, not as a leak; the run did not try
     to use those skills.
   - **Remote-catalog plugins (finding 6): matches.** Nothing installed or
     removed. Empty `plugins` table: 38 skills, none from a remote plugin. All
     four enabled: 58 (20 plugin skills). Superpowers only, `brainstorming` off:
     53, 15 `superpowers:*` with `brainstorming` disabled; the same 53 with
     every proxy pointed at a dead address. In live turns the Planner and the
     designer each named the 14 other `superpowers:*` skills as available and
     `superpowers:brainstorming`, `visualize:visualize`, `work-pets:pets`,
     `plugin-management:plugin-management` as unavailable, with no app or
     connector and no plugin MCP tool (only Codex's own built-in tools).

## Verdicts

| Row | Verdict |
|---|---|
| Claude Planner | isolated |
| Claude designer, as launched today (user, project, local sources) | leaks: every enabled user plugin's skills are loaded and its hooks run; the `skills:` preload does not apply to the main-thread agent |
| Claude designer on the Planner route (finding 5) | isolated |
| Codex Planner (0.177.3, 0.177.4) | isolated (the person's `HOME` skills recorded, not counted) |
| Codex designer (0.177.3, 0.177.4) | isolated (the person's `HOME` skills recorded, not counted) |
| Codex Planner and designer, a plugin from OpenAI's remote catalog (findings 6, 7; 0.177.3, 0.177.4) | isolated: only the enabled remote plugin's skills, minus the one turned off; no server, hook or app; the opening reads the local cache only |

## Not shown

- A Codex model turn reading a probe `SKILL.md`: the probe's read-only sandbox
  refused the read outside the workspace. Visibility is shown by `skills/list`
  and by the model's own list, not by a code word.
- Whether a listed-but-disabled Codex skill can be invoked by reading its file
  by path.
- The Claude designer run as a subagent, where `skills:` preload is documented.
