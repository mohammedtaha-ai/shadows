# Section 12 — Harness Controls over ACP (Milestone 1)

> Part of the [Shadows design specification](./README.md). Section numbers are
> stable across files, and every `§x.y` reference resolves through the ownership
> map there.

- **Date:** 2026-09-24
- **Status:** Redesigned with Mohammed on 2026-09-24 around the Agent Client Protocol. The first draft (`2cc7930`) talked to `claude --print` directly and kept a hand-written catalogue; both are replaced here. Amended the same day after the Phase B run on the real harness, with Mohammed's rulings: what Accept edits allows (§12.5), a fork is locked to its harness from creation (§12.6, §12.9), and the model is set when it is chosen (§12.7).
- **Builds on:** Milestone 0 (§11.1), merged at `58fb30e`.
- **Built:** Phases A and B are on `main`.

Milestone 1 runs the Planner's harness over the **Agent Client Protocol (ACP)**
through a maintained adapter instead of reading Claude Code's stream ourselves.
On that connection the person chooses, per conversation, which agent CLI runs it
and, per message, which model, mode and effort; sees how full the context is and
how much of the account's limits are left; and can copy any message and fork
from the last one. Model and effort lists come from the harness, so a new model
appears without a Shadows release. Claude Code runs over ACP; Codex runs over its
own app-server when the daemon is configured for it (§12.14).

## 12.1 Scope

In, in two phases:

- **Phase A — the connection.** Milestone 0's Planner turn, unchanged in what a
  person sees, now runs over ACP (§12.2, §12.3). Milestone 0's stream-json path
  is deleted, not kept beside it. A session opens in `acceptEdits` (§12.4's
  default) and otherwise at the harness's own model and effort; choosing them
  is Phase B.
- **Phase B — the controls,** on that connection:
  1. **CLI choice** in the conversation header, locked once the conversation has run a turn (§12.6).
  2. **Composer bar** under the message box: mode, folder, model, effort, context ring (§12.11).
  3. **Choices from the harness** (§12.4) filtered by Shadows' mode policy and the project's allowed modes (§12.5).
  4. **Turn start as one command** with its settings recorded (§12.7).
  5. **Context and account limits** (§12.8).
  6. **Copy** on every message; **fork** from the last message, designed to widen to any message later (§12.9).
  7. **A refused permission is shown** in the conversation (§12.3).

Out:

| Not in this milestone | Why |
|---|---|
| Running Codex in Milestone 1 | The direct app-server integration that runs it is owned by §12.14. |
| Claude's `plan`, `default`, `dontAsk`, `bypassPermissions` modes | Not in Shadows' policy for Claude (§12.4); decided 2026-09-24. Planning is the Planner's own job (§11.6 slice 1). |
| Asking the person to approve a permission | Still refused for the Planner (§12.2). Built for AYLUL threads: [AYLUL agents and panel §7.8](../../aylul/specs/2026-11-01-aylul-agents-and-panel-design.md). |
| Fork, edit, or retry from a message before the last | Needs the Context Compiler (§2.11). The fork request already names the entry (§12.9). |
| Packaging the adapter as one executable | Node runs it (§12.2). **OPEN** there. |

## 12.2 The harness connection

**The protocol.** Shadows is an ACP *client*. It uses the official Rust crate
`agent-client-protocol`, pinned to one version; it does not implement JSON-RPC
or the ACP message shapes itself (library-first, CLAUDE.md).

**The adapter.** Claude Code does not speak ACP. The adapter
`@agentclientprotocol/claude-agent-acp` (Apache-2.0, maintained by the ACP
project, built on the Claude Agent SDK) does. It is **installed, not copied**:

- `harness/claude/package.json` pins the exact adapter version, and
  `harness/claude/package-lock.json` is committed. `harness/` belongs to the
  daemon; it is not part of `web/` and no client imports it. A later desktop
  client talks to the daemon the same way the browser does.
- Updating the adapter is a commit that changes the pinned version, after its
  tests and a run. An upstream release never reaches Shadows on its own.
- Shadows does not patch the adapter. What it dislikes it fixes on its own side
  (§12.8 is the first case). A defect that can only be fixed inside the adapter
  is reported upstream; a local patch is a decision taken case by case and
  recorded where it applies.

**Running it.** The daemon starts `node <adapter entry>` through `process/`
(stdin and stdout piped, Job Object containment as every managed child, §1.5).
Configuration names three absolute paths, never resolved through `PATH` (§1.4):
Node, the adapter entry (`harness/claude/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js`),
and the Claude Code executable. The last is passed to the adapter as
`CLAUDE_CODE_EXECUTABLE`, so the Claude that runs is the one configured and not
the copy the Agent SDK can carry. Every invocation records the adapter's version
and Claude's (§12.7).

> **OPEN — the adapter needs Node at run time.** A person running the daemon from
> source has Node already (the web client needs it). A packaged desktop client
> cannot assume it. **Trigger that closes this:** the first packaged desktop
> build. The candidate is compiling the adapter to one executable (the Codex
> adapter already ships that way); only how the process is started changes, not
> the connection.

**One adapter per open conversation.**

1. **Opening.** A client opens a conversation's harness session with
   `POST /api/threads/{id}/session` (§12.10) when it shows the conversation, so
   the menus are ready before the first message; a turn start on a thread whose
   session is not open opens it first (§12.7). The daemon starts that thread's
   adapter if none is live, sends `initialize`, then `session/new` (a thread
   with no harness session), `session/resume` (a thread with one), or
   `session/fork` (a fork's first opening, §12.9), with the project directory
   as `cwd`. The answer carries the choices the harness offers (§12.4).
2. **Idle.** An adapter with no turn running for **15 minutes** is closed. The
   next opening starts a new one and resumes the same harness session if its id
   was recorded by a finished turn (§12.3). Before the first turn finishes,
   closing the adapter discards its unrecorded session id; the next opening
   starts a new session.
3. **Switching harness** before the first turn (§12.6) closes the thread's
   adapter.
4. **Shutdown** (§8.5) stops every running turn, then closes every adapter.
   Closing is terminating the tree through its containment handle and reaping it.
5. **Restart.** Adapters do not outlive the daemon. Recovery (§8.6) is
   unchanged: a turn a previous runtime left non-terminal becomes `Interrupted`,
   and the conversation continues by resuming its harness session.
6. **An expired session.** Claude Code deletes a session's transcript after
   `cleanupPeriodDays` (30 by default), and the adapter then answers
   `session/resume` with `-32002` "Resource not found" (found on testing4's
   threads, 2026-12-19). The opening does not fail: it sends `session/new` on the
   same connection, records the new session as the thread's in place of the
   expired one at once (the one exception to "recorded when its first turn
   ends"), and forgets what the thread's session heard as a compaction does
   (`PlannerContextForgotten`, reason `session_expired`; the planner context
   spec §4.3), so the next turn carries the planning context and every
   instructions and standards change since the new session opened. The old
   conversation's messages are not replayed to the harness; the thread's entries
   stay. Any other resume failure is still `HARNESS_START_FAILED`. Codex's
   `thread/resume` failures are not classified this way.

What `session/new` is given in this milestone: the project directory, no MCP
servers, and no `_meta.claudeCode.options`. Milestone 0 ran Claude with its
default setting sources and tool set, and so does this one.

**Every opening sets the mode.** A session starts in the mode of the person's
own Claude settings, and a resumed one comes back at those defaults rather than
at the settings it last ran with (`docs/evidence/harness/ACP_PROBE.md` at `92e6dae` §1, §4).
So after `session/new`, `session/resume` or a fork's opening, Shadows sets the
mode to the policy's default before anything else, and a turn sets model,
effort and mode again whenever they differ from what the session reports
(§12.7).

The adapter writes diagnostics to stderr; the daemon forwards each line to its
debug log (target `harness.stderr`, which `--debug` enables).

**An adapter has 20 s to open its session** (`setup_wait`): starting, ACP
`initialize`, `session/new`, `session/resume` or the fork, and the opening
settings. Past that the opening fails and its tree is terminated. Claude Code
reads the person's own configuration when it starts, so its startup has no
fixed cost: on Windows an opening took 2.6–5.7 s, nearly all of it the SDK's
`sdk-initialize` phase (4.2 s in one), and the first bound of 5 s refused
openings in Milestone 1's and Milestone 2's runs
(`docs/evidence/milestone2/WINDOWS_RUN.md` at `92e6dae`).
Codex's `thread/start` waits on Codex's own model-list refresh (about 5 s a try,
more than one try when the cached list is stale), which Shadows cannot skip; on a
slow network it passes `setup_wait` and answers nothing. The failure then ends
with the last error Codex logged on stderr ("harness setup timed out; the harness
logged: failed to refresh available models: request timed out"; `docs/backend/stages.md` at `e7b9332`,
found in `testing8`, 2026-11-23).

**Permission requests are refused.** The adapter asks the client before a tool
runs that the mode does not already allow (`session/request_permission`). In
this milestone Shadows answers every such request with the harness's reject
option, and writes a durable `PermissionRefused` entry to the thread naming
what was asked ("run `npm install`"), so the person sees why the turn went the
way it did and that `auto` is the mode that would have allowed it. `auto` itself
does not ask. This keeps Milestone 0's behaviour, where
`--permission-prompts none` denied the same requests without a trace.

**AYLUL threads ask instead.** The refusal above holds for
the Planner. In an AYLUL thread the request is held and put to the person, who
answers with one of the adapter's options; who owns the waiting request, how it
is recorded and answered, and how an unanswered one ends is owned by
[AYLUL agents and panel §7.8](../../aylul/specs/2026-11-01-aylul-agents-and-panel-design.md).

## 12.3 A turn over the connection

This section replaces what Milestone 0's stream-json reader decided about a
turn. What a tool call and the task list add to a turn's entries is owned by the
[tool activity spec](../../backend/specs/2026-10-31-tool-activity-design.md). §2.3, §2.7 and §8.3–§8.5 still hold; where they say "process", read the
table below.

| Milestone 0 (a process per turn) | Milestone 1 (a prompt on a live connection) |
|---|---|
| spawn `claude --print` | the thread's adapter is open (§12.2), then `session/prompt` is sent |
| handle registered, then `Running` | the prompt is registered in `LiveHandles`, then `Running` |
| `stream_event` text deltas | `session/update` chunks: transient, rendered, never stored |
| `assistant` / `user` lines → entries | one durable entry per agent message, keyed by the update's `messageId` and written when that message is complete (the next message begins, or the turn ends); a tool call is its own entry (kind `ToolCall`, its body the last title it was given — the first is generic ("Terminal") and the command arrives later — and its `card` a `ToolCallCard`; §23.8). It is written after its `tool_call_update` reports `completed` or `failed`, before the turn's next entry of another kind, or at the turn's end as `stopped`; the card, the live `tool` frame and the agent's task list (`TodoList`) are owned by [the tool activity spec](../../backend/specs/2026-10-31-tool-activity-design.md) |
| `result` line + exit status | the `session/prompt` response: `stopReason` `end_turn` is success; `max_tokens`, `max_turn_requests` and `refusal` are recorded as failures naming the reason; a JSON-RPC error is a failure carrying its message |
| session recorded at turn-end | unchanged: the harness session id is recorded on the thread when its first turn ends, never earlier |
| the adapter exits mid-turn | `Failed { stage: Run }`, "the harness exited during the turn" |

**Stop.** `PlannerTurn::stop` keeps §2.3's rule that `Cancelled` means confirmed:

1. Record the cancellation request (TX #1), as today.
2. Send `session/cancel`.
3. **The harness confirms:** the prompt answers `stopReason: cancelled` within
   **10 seconds**. The adapter owns the Claude process and has ended the turn;
   write `Cancelled`, with the harness's answer as the confirmation.
4. **The harness does not confirm** in time: terminate the adapter's tree
   through its containment handle, reap it, then write `Cancelled` — Milestone
   0's path. The thread's next opening starts a new adapter.
5. **Termination fails:** §8.4 case 6 unchanged; nothing terminal is written.

§8.4 case 4 (the turn ended on its own first) keeps its meaning: a prompt that
answered before the cancel took ownership keeps the ending it answered with.

**What is deleted.** `agent/claude.rs`'s stream-json `classify`, the
`--print` argument builder, `StreamItem`'s line classes that only stream-json
produced, and `src/bin/fake_claude.rs`. Tests run against a fake ACP agent
(the `fake-acp` crate since Milestone 2.5, built on `agent-client-protocol`'s agent side) instead.

**Measured on 2026-09-24** against adapter 0.81.1 and Claude Code 2.1.281
(`docs/evidence/harness/ACP_PROBE.md` at `92e6dae`): chunks carry `messageId`; a cancel
answers `cancelled` in about 60 ms; `session/resume` after the adapter was
killed continues the conversation; a rejected permission ends the tool call
`failed` and the turn `end_turn`. This section rests on those findings.

**The session's title.** At a turn's end the adapter asks Claude Code to
generate a title for the session (`generate_session_title`, at most once per
session, in the background) and sends it as a `session/update` of kind
`session_info_update` carrying `title` (and `updatedAt`). When it cannot
generate one yet, it may send the stored summary, which is the raw first prompt.
The same kind also arrives with only `_meta` (a goal, a file-change report);
Shadows reads the `title` and nothing else. Because the title is generated
after `session/prompt` has answered, it arrives when no turn reads the thread's
events: the connection's own dispatch hands it to Threads, which applies §4.2's
title rule and journals `ThreadRetitled`. Titles from one adapter are written in
the order it sent them.

## 12.4 Choices come from the harness

The model, mode and effort lists are the harness's, read from the ACP session:
`configOptions` on `session/new`, `session/resume` and `session/fork`, on every
`session/set_config_option` answer, and on every `config_option_update`
notification. Each answer is the complete set, so choosing a model also
replaces the effort levels on offer. Shadows keeps no list of Claude's models,
nor of their efforts.

**No `default`.** Unasked, the adapter offers an effort `default` and a model
`default`. The effort `default` is no level: Claude Code picks one per model
(medium for some, high or xhigh for others) and the session goes on reporting
`default`, so a person could not see what a turn ran at
(`docs/evidence/harness/EFFORT_DEFAULT_PROBE.md` at `92e6dae` §1). So at `initialize`
Shadows advertises the adapter's `recommendedValue` extension in the client
capabilities' `_meta`:
`{"jetbrains":{"air":{"version":1,"capabilities":["recommendedValue"]}}}`.
With it the adapter offers neither `default`, and a session's effort starts at
a real level the adapter chooses and reports (`medium` when the model offers
it, measured in §2 of the same file). Shadows removes nothing from the menus
itself: they stay exactly what the harness reports.

| ACP option | Shadows reads it as |
|---|---|
| `category: model` | the model menu, in the harness's order |
| `category: thought_level` | the effort menu for the current model; **absent** for a model that offers no effort (Haiku 4.5 on 2026-09-24), and then the turn's effort is none |
| `category: mode` | the mode menu, **after** the filter below |
| anything else (`fast`, a `model_config`) | ignored in this milestone |

**Listed is not usable.** The harness lists models the account may not run:
when this section was written, Fable 5.1 was listed and selecting it was refused
with "Usage credits are required for this model". Access belongs to the account
and changes: in the Phase B run the same model was accepted and answered a turn
(`docs/evidence/milestone1/PHASE_B_RUN.md` at `92e6dae`). Shadows shows the list as the harness gives it and
reports the harness's refusal, in its own words, when a model is chosen
(`SettingNotOffered` carrying the message, §12.7).

**Shadows' mode policy** is per harness, because modes are:

| Harness | Modes Shadows allows | Default of a new conversation |
|---|---|---|
| Claude Code | `acceptEdits`, `auto` | `acceptEdits` |
| Codex | `read-only` (§12.14) | `read-only` |

A mode reaches the menu only if it is in that policy, the harness lists it, and
the project allows it (§12.5).

**`auto` per model.** The harness keeps `auto` listed for every model, but a
model without auto mode moves the session to `acceptEdits` when it is chosen
(Haiku 4.5, measured). So after a model change Shadows reads the mode the
session reports: if it is not the mode the person had, the menu shows the
session's mode and the client says the model moved it. A turn that still asks
for `auto` on such a model fails at `Prepare` with the harness's message.

**Remembered settings.** Efforts belong to a model, so they are remembered per
model. The daemon keeps, per harness, the model of the last turn it started
(`harness_preference`), and per harness and model the effort of the last turn
started on that model (`harness_model_effort`, migration 0011, which carried
each harness's earlier remembered effort over to its remembered model, except
an effort `default`, which was no level, and any effort of the model
`default`). Both
are written by the turn start's own transaction; choosing a model or an effort
without sending records nothing. They are applied:

- when a session opens: it is set to the remembered model, then to the
  remembered effort of the model it then holds;
- when a person picks a model (§12.7) and the session moves to it: to that
  model's remembered effort.

A remembered value the harness no longer offers (a model `default` remembered
before `recommendedValue`, say) or refuses is dropped, and the harness's
current value stands; so a model never used starts at the effort the adapter
reports for it: `medium` in a new session, and inside a session the effort it
last had, which the adapter carries over to a model that offers it (same
evidence file, §3). `GET /api/harnesses` answers the remembered model and that
model's remembered effort.

**The mode is remembered per conversation** (amended 2026-10-22, Mohammed: picking Auto
and then reloading or leaving the conversation must not bring Accept edits back). A
mode is a permission decision for one conversation, so it is not carried across
conversations like the model and effort above:

- A new conversation, the draft included, starts at the policy's default (§12.4); a fork
  starts at its source conversation's remembered mode.
- Picking a mode is a command of its own on the conversation's harness
  (`PUT /api/threads/{id}/session/mode` with a `CommandId` and the mode id). Core checks
  the mode against the harness's policy and the project's allowed modes (§12.5) before it
  writes, records it for that conversation, and sets it on the open session when no turn
  is running; during a running turn it is recorded and set before the next turn. It
  answers the session's choices, so the client shows Core's value, not its own guess.
- A turn start that carries a mode records it in its own transaction, as it does for the
  model and effort.
- When a conversation's session opens or reopens, its remembered mode is set after the
  model and effort. A remembered mode the policy no longer has, or the project no longer
  allows, is dropped and the policy's default stands; the client is told which mode the
  session holds.
- The record belongs to `Harness` (the conversation's harness, §12.6), one row per
  conversation, removed with the conversation.

**The harness list** itself — which CLIs exist, which run — is Shadows': Claude
Code (available when its three paths are configured), Codex (available when
`--codex` and `--codex-home` are given; otherwise unavailable with a reason naming
them, §12.14).

## 12.5 Allowed modes per project

A mode is a permission decision, not a display preference: `auto` lets the
harness act on its own judgement where `acceptEdits` does not. Each project
states which modes its turns may use:

- `project_mode(project_id, harness_kind, mode_id)`, primary key over all three. A project is created with every mode of its harness's policy (§12.4); the migration gives existing projects the same. An empty set for a harness means no turn can start on it, and the client says so.
- The daemon checks the requested mode against the project's set at turn start, before anything durable is written (`ModeNotAllowed`). What the client offered or disabled is not the check.
- Changing the set is its own command (`PATCH /api/projects/{id}` with a `CommandId`), and only modes in the harness's policy are accepted.
- The set is a list of named modes per harness, not an ordering, so it claims nothing about how one mode's authority compares with another's or with a second harness's.

> **OPEN — Shadows imposes no boundary of its own.** §8.2 freezes "effective
> read / write / network permissions" with every invocation. In this milestone
> those are exactly the harness's mode: Shadows does not confine the Planner to
> the project directory, the network, or a tool set beyond what the harness
> enforces, and must not claim it does. The invocation records the mode as the
> whole of it. The place to enforce more already exists — every
> `session/request_permission` reaches the daemon (§12.2) — and so do the
> options to narrow the tool set at `session/new`. **Trigger that closes this:**
> the first role or mode whose limits Shadows must enforce itself — at the
> latest §11.6 slice 2, where an Executor runs against a declared write scope.
> It does not block this milestone: the Planner is a person's own agent, run in
> the directory that person chose, in one of two modes that person allowed.

**What Accept edits allows is Claude Code's, and the client says so.** Measured
in the Phase B run (`docs/evidence/milestone1/PHASE_B_RUN.md` at `92e6dae`): in `acceptEdits`,
Claude Code runs file commands inside the project directory without a
permission request — `rm -rf ./README.md` deleted a file that was never
committed, and Shadows never saw a request. A command outside that, such as
`curl` to the network, is asked, and the request waits for the person to allow
or refuse it. Decided with
Mohammed on 2026-09-24: Shadows keeps the harness's behaviour and does not add
a boundary of its own here (the OPEN block above still names when it must).
The mode menu states, on the mode itself, what each mode lets the harness do
(§12.11), so the choice is made knowing it.

## 12.6 A conversation's harness

`PlanningThread.harness` is chosen when the thread is created, defaults to
`claude-code`, may be changed while the thread has no Operation, and is fixed
from its first Operation on (`HarnessLocked`). A fork is fixed from creation
(§12.9): it continues its source's harness session, which only that harness
can continue. A harness session belongs to one
harness; a thread whose turns alternated harnesses would have no session to
continue. Moving a conversation between harnesses is §2.11's continuity, not a
setting. A trigger enforces the lock in storage, below the application.

### Project conversation roles

**Direction agreed with Mohammed on 2026-12-12. Implementation pending.**
In a regular project, the person chooses a supported CLI, then a role, then a model
offered by that CLI. Start with **Planner** as the default and **UI/UX Designer**
as the other project role. Keep the role fixed after creation. A permitted CLI change
before the first turn must still support the selected role. Existing AYLUL profiles
and task-bound executors keep their own entry paths.

A task-bound executor thread opens only for its attempt. That ownership is checked before
any adapter work (a cached reuse, a replacement, a CLI probe or a spawn), and again when
the grant is built, so a thread whose attempt has ended is refused with
`HARNESS_START_FAILED` without starting a process or issuing a grant.

Core defines each role once. The definition refers to the owners of its settings
and permissions so each can evolve independently.

| Part of a role | What a new role must specify |
|---|---|
| Identity | Stable ID and display name. Threads persists the ID independently of the CLI, model and parent link. |
| Appearance | Icon key and theme color token. The web client supplies the artwork and accessible label in the picker, header, cards and sidebar, including linked children. Keep the same symbol across CLIs. |
| Instructions and skills | Base instructions, project additions, bundled skills and enabled extensions. Specify what each supported CLI receives on open and resume. |
| Tools and permissions | MCP tool set, allowed operations and approval boundaries. Grants derives access from the authenticated role and session origin. Harness setup, tool discovery and calls use that same decision. Native CLI permissions remain a separate control. |
| Compatibility | Supported CLIs, setup requirements and a reason when unavailable. A new provider cannot expand the role's authority. |
| Session types | Standalone, linked or both. Define who can start each type, its prerequisites, allowed parent relationships and what happens if a parent disappears. |

**Native extension inputs (approved by Mohammed, 2026-12-14).** Every open, resume
and fork of a Claude Planner or Claude designer resolves the project's current
native selection for the thread's role and passes it as that session's inputs. An
access change never refuses a resume or a fork, and no record of earlier inputs is
kept or compared. A selected skill arrives as a verified copy of its `SKILL.md`
alone, in a plugin folder of the provider's package name; its siblings, hooks and
servers never come with it. An item that fails verification is left out with its
reason. The Planner keeps reading no user settings, so ambient plugins stay absent;
the Claude designer reads the user, project and local settings, so plugins the
person enabled in Claude Code stay provider-wide there. No real-adapter launch has
yet proved hooks, siblings and disabled skills absent for a role, so outside the
isolated test fixture every native row stays blocked
([native extensions](../../backend/specs/2026-12-13-native-extensions.md#access-changes-and-existing-conversations)).

**Codex native inputs (approved by Mohammed, 2026-12-14).** Every open, resume and
fork of a Codex Planner or designer resolves the role's current native selection,
as for Claude. Apps and hooks stay off and the project untrusted. A selected skill
loads from the profile's own installation: the session turns `features.plugins`
on and passes one `-c plugins={...}` inline table naming every installed plugin
of the profile, the selected skill's package `enabled=true` with
`mcp_servers={<server>={enabled=false}}` for each of its servers, every other
plugin `enabled=false`, and `-c skills.config=[{name="<plugin>:<skill>",enabled=false}]`
for each unselected skill of an enabled package. `plugins._default` and dotted
quoted `-c plugins."x".enabled` keys are never used: neither closes an installed
plugin ([probe](../../evidence/2026-12-14-codex-native-plugin-probe.md)). An empty
selection, or an installed inventory that cannot be read completely, keeps
`features.plugins=false` with no native item. Plugin and server rows stay
blocked, as does every row outside the isolated test fixture. A failed
verification never broadens access, and resume or fork is never refused.

Threads keeps the session origin even when the parent disappears. Grants uses
one common tool set for a role plus the capabilities specific to its origin.
The picker cannot grant permissions. See [designer eligibility and scope](2026-10-03-project-planning-workspace-design.md#designer-eligibility-and-scope)
and the [web identity rules](../../frontend/specs/2026-11-01-visual-direction.md#project-role-icons).

**Adding a role.** Start from a concrete workflow. Register its definition in Core
and test creation, resume, visible tools and refusal of unauthorized calls for
each supported pairing. The picker consumes the catalog. Unknown roles cannot
start or inherit Planner permissions. Historical entries remain recognizable
with a fallback icon. The first release has no custom role editor in Settings.

**OPEN — Future roles.** Candidates include Reviewer for checking delivered work,
Researcher for gathering evidence, Architect for design trade-offs, and dedicated
testing or documentation roles. These examples do not block the first two roles. Revisit
each when a real task needs distinct instructions, tools or authority. Revisit
[user-configured profiles](2026-10-03-agent-profiles-and-extensions-design.md#191-distinct-concepts)
when repeated use shows which fields people need to configure and how Core can
validate their permissions.

## 12.7 Starting a turn as one command

`POST /api/threads/{id}/turns` carries `{ command_id, prompt, model, mode, effort }`;
`effort` is `null` exactly when the chosen model offers none (§12.4).

**Validation, all before any write:** the thread's harness is available
(`HarnessUnavailable`); its project's directory exists (`PathNotFound`, 409,
whose message is the reason — it is about a directory the user chose, so it is
public-safe, §3.2); its session is open, and is opened here if it is not
(`HarnessStartFailed` when that fails — opening starts a process and issues
the thread's MCP grant, §13.7, but writes nothing of the turn's, §12.2); model, mode and effort are among the choices the session
offers now, the effort is one the chosen model offers, and the mode passes §12.4's
policy (`SettingNotOffered`); the mode is in the project's allowed set
(`ModeNotAllowed`); no turn is running on the thread (`ThreadBusy`).
Efforts belong to a model, so a turn naming another model than the session
holds sets it before these checks; when a later check or the transaction
refuses the turn, the session's model is set back, so a refused turn leaves the
session as it found it.

**One transaction** then commits, together or not at all (§2.1, §6.20):

```text
TX
  user ThreadEntry (the prompt)
  + Operation(Pending)
  + agent_invocation (frozen, below)
  + durable events
  + CommandRecord(command_id, kind, fingerprint, result = operation id + entry id)
COMMIT
```

This replaces Milestone 0's two writes (the entry in `protocol/conversation.rs`,
then `Pending` in `planner/spawn.rs`), which a retried request could turn into a
second message and a second run.

**The model is set during validation.** Efforts belong to a model, so a turn
that names another model than the session holds sets it with
`session/set_config_option` before the checks, and checks the effort against
the answer. The harness refusing the model (an account without access to it)
is `SettingNotOffered` with the harness's message. That changes the session, not the durable record; a later refusal
leaves the session on the new model, and clients see it as an `options` frame.

**Choosing a model sets it at once.** Efforts belong to a model, and the
session only reports a model's efforts once it holds that model. So the client
does not wait for Send: `PUT /api/threads/{id}/session/model` with `{ model }`
opens the session if needed, sets the model when it differs, and answers the
choices as `POST /session` does, the new model's efforts included. The change
writes nothing durable and carries no `CommandId`: setting the same model twice is
the same state, and a turn records its model in its own invocation. An opening
it causes issues the thread's grant, as any opening does (§13.7). It is
`SettingNotOffered` for a model not on offer or refused by the harness (with
the harness's message), and `ThreadBusy` while a turn runs, since a running
turn's session is not changed under it. It does not write the remembered
settings, which follow turns started (§12.4); when the session moves to the
model, that model's remembered effort is set, if it is still offered. Turn
start keeps setting the model during validation, for any client that did not.

**Choosing an effort sets it at once,** for the same reason: the session then
reports the effort a turn will run at. `PUT /api/threads/{id}/session/effort`
with `{ effort }` mirrors the model route: it opens the session if needed, sets
the effort with `session/set_config_option` when it differs, and answers the
choices as `POST /session` does. It writes nothing durable and carries no
`CommandId`. It is `SettingNotOffered` for an effort the current model does not
offer (a model with no effort offers none) or one the harness refuses (with its
message), and `ThreadBusy` while a turn runs. Measured: a chosen effort reaches
Claude Code (`docs/evidence/harness/EFFORT_DEFAULT_PROBE.md` at `92e6dae` §2).

**Then, before the prompt is sent,** the session is set to the turn's effort
and mode, one call per value that differs from what the session holds — for
any client that did not set the effort at once. A
refusal there fails the turn at `Prepare`, naming the setting; nothing was sent
to the model.

**Replay.** A request whose `command_id` has a record and whose fingerprint
matches returns the recorded result and starts nothing — answered before any
other check, including the daemon stopping, and without opening a session,
because the command already happened. A matching `command_id` with a different
fingerprint is `CommandConflict`. The fingerprint covers the thread id, prompt,
model, mode and effort, and from Milestone 2 the turn's `focus` (§13.10).

**`agent_invocation`** is created in that transaction, before anything is sent
(§2.7, §8.2). It answers §6.15's OPEN block with the explicit columns §6.15
already preferred:

```text
agent_invocation
id                  TEXT PRIMARY KEY
operation_id        TEXT NOT NULL UNIQUE FK operation(id) ON DELETE RESTRICT
role                TEXT NOT NULL
harness_kind        TEXT NOT NULL
harness_path        TEXT NOT NULL      -- the adapter entry
harness_version     TEXT NOT NULL      -- the adapter's package version
agent_path          TEXT NOT NULL      -- the CLI the adapter runs (CLAUDE_CODE_EXECUTABLE)
agent_version       TEXT NOT NULL      -- that CLI's --version
requested_model     TEXT NOT NULL
requested_mode      TEXT NOT NULL      -- the permission mode requested of the harness
requested_effort    TEXT NULL          -- NULL when the model offers no effort
profile_json        TEXT NOT NULL      -- '{}' until profiles exist
native_session_id   TEXT NULL
observed_model      TEXT NULL
context_used        INTEGER NULL
context_window      INTEGER NULL
created_at          TEXT NOT NULL
```

`requested_mode` is what Shadows asked the harness for, not a record of the
rules and settings the harness then applied. §8.2's "effective read / write /
network permissions" stay unrecorded and are §12.5's OPEN block.

The `requested_*`, path and version columns never change. The rest is written
once, in the transaction that records the turn's terminal transition, from what
the harness reported during the turn. Nothing it did not report is estimated;
it stays NULL and a client shows it as unavailable.

- `observed_model` is the model the harness names in `_meta["_claude/model"]` on the turn's last usage report — a model id such as `claude-sonnet-5`, where `requested_model` holds the option value the person chose (`sonnet`). It can name another model than the one asked for: on 2026-09-24 a turn that asked for `haiku` through `claude --print` was answered by `claude-sonnet-5`.

**Every entry names the turn it belongs to.** `thread_entry` gains
`operation_id TEXT NULL FK operation(id) ON DELETE RESTRICT`: the user entry the
turn command writes, and every entry the turn produces, carry that turn's
operation id. Milestone 0's entries carry none (NULL), since which turn wrote
them can only be inferred from timing, and an inference is not recorded as
fact. This is the durable link §12.9's fork rule reads.

## 12.8 Context and account limits

**Context.** The adapter reports `usage_update { used, size }` during and after a
turn. Shadows keeps the latest for the session and writes the turn's last one
into its invocation (`context_used`, `context_window`). Only the last one of a
turn is trusted: the adapter first reports its guess of the window (200k) and
corrects it after the turn's result (1M, measured). A report with no usable
`size` is not shown as a percentage.

**What `used` is, and why it stays the figure** (context-meter probe,
`docs/evidence/2026-10-21-context-meter-probe.md` at `f1459dcc`). `used` is the token total
of the turn's last model call: its input, its cache reads and writes, and its
output. The provider counts it with the current model's tokenizer. In the
recorded turns it rose on one model (15407, then 16572), then was 21248 after
the switch, with no cache reads. The run does not isolate why it rose. It can fall when the next
model counts the same conversation as fewer tokens, or when a provider leaves
out its cache fields. Mohammed asked (2026-10-21) for the conversation's size
instead, as Claude's own Context panel shows it. This probe does not establish
`/context` as a reliable source for it. Its Messages row was absent, 417, absent and 1 over three
OpenRouter turns. Its other rows change with the process, and its total is the
forced 200000-token window by construction, not a measured model limit. See
the dated correction in the evidence for the inspected commits and limits of
these conclusions. Shadows estimates nothing (above), so the ring keeps
`used` and names it as the last request's size.

**No live turn figure in the probe.** On T1-T3 the adapter sent `used=0` near
the first chunk, the final figure after the last chunk, then a cost-bearing
copy. Nothing arrived while
the reply streams (380 chunks over 2.4 s, no report between). A running token
count under a streaming reply ("3s · 507 tokens") was not measured on this path.
This establishes no live relay behavior. The
ring and the turn show the figures only once the turn has ended.

**Account limits.** The adapter forwards Claude's rate-limit report in
`_meta["_claude/rateLimit"]` on a `usage_update`: five-hour and seven-day
utilisation, each with its reset time. The limits belong to an account, so the
daemon keeps the latest for each account of a CLI with the time it was observed
(`harness_limit`, one row per harness and account, latest wins; not journal data).
The adapter drops a report that arrives before the session's first answer; the
kept row is what covers that gap.

**Which account (2026-12-23).** A login changes in a terminal, outside Shadows, so the CLI is
asked: `claude auth status --json` and Codex's `account/read`. Shadows keeps a hash as the
account's key, never its email: of `email` and `orgId` for a claude.ai login, of `userId` and
`chatgptAccountId` for Codex. An API key, a cloud provider or a missing part is an unknown
account, never guessed, with a row of its own. An AYLUL thread's account is its provider.

- When a turn starts, the account is read beside opening the session. A session opened under
  another known account is closed and resumed, so the CLI reads the new login; the turn records
  the account it ran on (`agent_invocation.account`).
- Asking Codex takes a new process about 2.5 s, so an open Codex session is asked on its own
  connection. A Codex login changed in a terminal is therefore noticed when the session next opens.
- `harness_account` keeps the account each CLI last opened a session or ran a turn on: the list and the conversation
  show that account's limits. `GET /api/harnesses/{kind}/account` asks now, for 5 s at most,
  and writes nothing.

**A turn cut by a limit (2026-12-23).** It is told by the CLI's code only, never by its words:
`errorKind` `rate_limit`, or Codex's `usageLimitExceeded`. The operation stays `Failed`, with a
`limit` beside it: when the account resets, whether the provider gave that time for this cut
(`reported`) or Shadows estimates it from the account's own windows, and which account. The
session is kept even when it was the turn's first.

The account then waits (`account_wait`) until a turn **the person began after the cut** completes on
it. Who began a turn is recorded with it (`agent_invocation.begun_by`), and "after" is when it was
recorded, not when it ran: a notice's turn can be `Pending` before the cut and run after it. The
reset time passing frees nothing by itself: Shadows never resumes work on its own.

**The ring shows the summary only and never waits.** It shows the last figures
Core holds and the time they were observed, opens at any moment, and says
"no figures yet" when it has none. There is no loading state. The summary is
context `used / size (percent)`, five-hour and weekly bars with reset times,
and "updated <time>". No credit balance: that belongs to the claude.ai account
and does not reach the CLI.

**The breakdown is an ordinary conversation message.** The person types
`/context` in the composer, and its answer arrives through the slash-command
turn path as one message. The ring makes no breakdown request, and Core
exposes no breakdown-read route or parsing surface.

**CLOSED - does `/context` enter the conversation the model is sent?** Yes.
The 2026-10-22 control run (`docs/evidence/2026-10-22-slash-context-probe.md` at `f1459dcc`)
compares the same turns on one model in sessions with and without readings.
Each reading enters what the model is sent: two readings added 892 input
tokens to the next OpenRouter request (13,548 versus 12,656). This meets the
control-run trigger. The summary-only ring and the person's explicit
`/context` turn are the agreed behavior.

Delivery: the thread snapshot carries each operation's invocation; the
operation's terminal event carries the observed values; `GET /api/harnesses`
carries the latest limits; a transient `usage` SSE frame pushes a new context
or limits report as it arrives.

## 12.9 Fork

`POST /api/threads/{id}/fork` with `{ command_id, at_entry_id }` creates, as one
command, a new thread in the same project on the same harness, titled after the
source with "(fork)":

- It copies the source's entries up to and including `at_entry_id` under new ids and ordinals. It copies no Operation: an Operation belongs to the thread that ran it.
- **Copied entries keep their `operation_id` and `refs` unchanged.** Both still name the source thread's operation; that is provenance, read-only history, and is shown as such. Nothing in the fork can stop, retry, or otherwise act on it.
- It records `forked_from_thread`, `forked_from_entry`, and `fork_session_id` (the source's harness session at that moment). The three are all NULL or all set, and are written only by the creating insert. The source is not changed.
- **The fork is locked to the source's harness from creation** (§12.6): `fork_session_id` is a session of that harness, and no other can continue it. Changing it is `HarnessLocked`, and storage refuses it as it refuses a thread with an Operation.
- The fork's first opening (§12.2) calls `session/fork` on `fork_session_id`, then `session/resume` on the id it returns: the adapter answers a fork's id without making it live, and a prompt to it before the resume is "Session not found" (ACP_PROBE §6). The fork remembers the source's messages and the source is unaffected. The session is recorded as the fork's own `harness_session_id` when the fork's first turn ends, by the rule of §12.3.
- **Valid fork point in this milestone**, decided only from durable rows: `at_entry_id` is the source's highest-ordinal entry; its `operation_id` is set; that operation is `Completed`; and the source's `harness_session_id` is set. A turn running on the source is `ThreadBusy`; anything else is `ForkPointNotSupported`, including an entry with no `operation_id` and a turn that was stopped or failed. Widening it to any entry is a server change only, once the Context Compiler exists.

## 12.10 Protocol changes

| Route | Change |
|---|---|
| `GET /api/harnesses` | new: each harness's kind, label, availability with a reason, remembered model and effort, latest limits; also the modes Shadows allows, each with its label and plain description, and the `initial_mode` and `unattended_mode` (2026-10-29), so a client copies no mode policy |
| `POST /api/threads/{id}/session` | new: open the thread's harness session (§12.2); answers the choices on offer — models, efforts of the current model, modes after §12.4's filter, current values. Idempotent: an open session answers what it holds. No `CommandId`; an opening issues the thread's MCP grant, a durable event (§13.7) |
| `POST /api/threads/{id}/turns` | body `StartTurn`: `{ command_id, prompt, model, mode, effort }` (§12.7), later also `attachments` (§4.2), `client_tab`, `focus` and `plan` (§13.9) |
| `PUT /api/threads/{id}/session/model` | new: `{ model }`; sets the open session's model when it is chosen and answers the choices as `POST /session` does (§12.7). The change is not durable and has no `CommandId`; an opening it causes issues the grant (§13.7) |
| `PUT /api/threads/{id}/session/mode` | new (2026-10-22): `{ mode }`; the conversation keeps its mode (`harness_thread_mode`), and Core reopens the session at it (§12.4) |
| `PUT /api/threads/{id}/session/effort` | new: `{ effort }`; sets the open session's effort when it is chosen and answers the choices as `POST /session` does (§12.7). Not durable, no `CommandId`, as the model route |
| `PATCH /api/threads/{id}` | new: `{ command_id, harness }`; `HarnessLocked` for a new command once an Operation exists, or at once for a fork (§12.6); a replay answers the thread as it stands |
| create thread | gains optional `harness` (default `claude-code`) |
| `GET /api/projects` | each project carries its allowed modes per harness |
| `PATCH /api/projects/{id}` | new: `{ command_id, allowed_modes }` |
| `POST /api/threads/{id}/fork` | new, §12.9 |
| thread snapshot, operation events | carry the invocation's requested and observed values |
| operations read and operation events (2026-10-30) | each carries its journal `seq`, a `status_kind` (waiting, running, ended) and `cancel_requested`; a client keeps the value with the higher `seq`, whichever source arrives first, and copies no state machine |
| entries | a new kind, `PermissionRefused`; `PermissionAsked` and `PermissionAnswered` for AYLUL threads ([AYLUL agents and panel §7.8](../../aylul/specs/2026-11-01-aylul-agents-and-panel-design.md)) |
| entries, SSE (2026-10-31) | a `ToolCall` entry's `card`, a new kind `TodoList`, transient frames `tool` and `todos`: [tool activity spec](../../backend/specs/2026-10-31-tool-activity-design.md) |
| SSE | new transient frames: `usage` (context and limits), `options` (the session's choices changed) |
| thread stream | a durable `ThreadRetitled` { title, source } when §4.2's rule changes the title; the web client reads the project's threads again on it. The harness's title usually lands after the person has left the conversation, so the web client also polls each open project's threads every 10 s, as it does its plans |

New stable error codes (§3.4):

```text
HarnessUnavailable     422  the thread's harness is listed but not runnable
HarnessStartFailed     502  the adapter did not start or did not answer initialize / session setup
SettingNotOffered      422  a model, mode or effort the session does not offer, or a mode outside the policy
ModeNotAllowed         403  the project does not allow this mode
HarnessLocked          409  the thread already ran a turn on its harness
ThreadBusy             409  the thread has a turn running
ForkPointNotSupported  422  fork from anything but the last completed entry
```

## 12.11 Web client

Matches the mockup agreed on 2026-09-24:

- **Opening a conversation** opens its session. Until the answer arrives the bar reads "Connecting to Claude Code…"; a failure shows the daemon's message and a retry. Never a spinner without words.
- **Header:** CLI picker (`cli-picker.tsx`). Unavailable harnesses shown disabled as "coming". Changeable until the first turn, then shown with a lock.
- **Under the message box**, flat, no border (`composer-bar.tsx`): left `+`, mode, folder; right model, effort, context ring. Every menu is built from the session's answer. Modes the project does not allow are shown disabled with the reason. Each mode carries one line saying what it lets the harness do; for Accept edits, that it edits, creates and deletes files in the project folder without asking and other commands are refused (§12.5). Choosing a model sets it at once (§12.7): the effort menu waits for the answer and then shows that model's efforts, at the effort the model route's answer reports (its remembered one, else the one the adapter carried over, §12.4) — an `options` frame streamed during the move may still carry the previous effort and does not settle it; a refusal puts the session's model back and shows the harness's message. Choosing an effort sets it at once too; a refusal puts the session's effort back and shows the message on the error line. When the observed model differs from the requested one, the reply shows both.
- **The `+` menu** (amended 2026-10-22): it opens a menu with **Add photos** (also
  Ctrl+U), **Slash commands** and **Plugins**. Add photos opens the file picker for
  images; pasting an image into the message box or dropping one on it does the same.
  Each image uploads at once (§4.2 Attachment) and shows as a thumbnail above the text
  with a remove button and its upload state; Send waits for uploads and sends their ids
  in order; a failed upload keeps the text and the other images and says why. Slash
  commands opens the same `/` menu (§21), with the same list. Plugins opens the Plugins &
  Skills settings of the conversation's AYLUL agent; in a project conversation it is
  absent until Shadows has its own plugins. Add folder and Connectors are not shown until
  they are designed.
- **Context ring** (`context-ring.tsx`): §12.8's summary; hover or click opens it at any time.
- **Message actions** (`message-actions.tsx`): copy on every message, fork on the last one when the thread is idle; fork opens the new thread.
- **A refused permission** renders as a quiet line: what was asked, that `acceptEdits` refused it, and that `auto` would allow it.
- **Allowed modes:** a per-harness checklist in Project settings (§13.11).
- New UI pieces are shadcn's `DropdownMenu` and `Tooltip` on the existing Base UI. No new library.

## 12.12 How the work is split

Done: Phases A and B were built and merged. How they were split is in Git at
`f1459dcc`.

## 12.13 Acceptance

```text
Phase A
[ ] §12.3's measurements are recorded in docs/evidence/harness/ACP_PROBE.md at 92e6dae
[ ] a Planner turn runs over ACP on the pinned adapter; its reply streams live and its
    messages are durable, one entry per message
[ ] Stop ends a running turn: Cancelled after the harness confirms, or after the tree is
    reaped when it does not; never before either
[ ] a daemon restart leaves the conversation readable, and its next turn remembers it
[ ] a permission request is refused and shows as a PermissionRefused entry
[ ] the stream-json path and fake_claude are gone; tests run on fake_acp
[ ] Mohammed runs a conversation, a Stop and a restart on the real adapter

Phase B
[ ] GET /api/harnesses lists Claude Code (runnable) and Codex (not)
[ ] opening a session lists the models Claude offers today, with each model's efforts,
    and only the modes §12.4 lets through
[ ] a turn runs with the chosen model, mode and effort; its entry, operation, invocation and
    command record commit in one transaction; the invocation holds both paths and versions,
    requested and observed values
[ ] a replayed turn start with the same CommandId returns the first result and starts nothing,
    even after the project's allowed modes changed; a changed body is CommandConflict
[ ] a mode the project does not allow is refused by the daemon, not only hidden by the client
[ ] the harness can be changed before the first turn and not after, enforced in storage;
    a fork's cannot be changed at all
[ ] a new conversation starts at Accept edits and at the last model and effort used
[ ] the ring shows figures or "no figures yet" and never spins; limits show their observed time
[ ] the ring shows only the summary and makes no request; `/context` typed in the
    conversation answers the breakdown as a message
[ ] a model the account cannot use is refused with the harness's message;
    a model with no effort (Haiku 4.5) runs with none
[ ] copy works on every message; fork from the last message opens a thread whose next turn
    remembers the conversation, and the source is unchanged
[ ] one whole-branch review before the PR
[ ] Mohammed runs the real daemon with the real client and exercises every item above
```

## 12.14 Codex over app-server

**Status: built, 2026-11-09; accepted in the browser on `main`, 2026-11-15.**
Mohammed chose direct Codex app-server integration and a separate harness choice
for each conversation. This section owns that extension; the ACP-specific
sections describe Claude. The
implementation plan (`docs/backend/plans/2026-11-07-codex-app-server.md` at `7846c2d9`) names
the work and its acceptance gates. A daemon started with `--codex` and
`--codex-home` lists Codex as available, with its catalog choices, usage,
account limits, fork and Send now; without them it reports the configuration it
needs.

### Scope and ownership

The first delivery adds Codex to project Planner conversations: text streaming,
Shadows MCP tools, model and reasoning effort choices, cancellation, persistent
sessions, and reported context/account limits. The existing conversation, turn,
grant, and planning authorities remain the authorities for Codex too.

`AppCore` constructs the configured programs. `core-harness` selects and owns
each thread's live session. `shadows-agent` translates the two wire protocols:
the current `acp/` path for Claude and a new `codex/` path for app-server.
`shadows-process` continues to own spawning, containment and termination.
Neither the HTTP adapter nor the frontend owns provider rules or live processes.

There is no Codex ACP adapter, new application composition root, or direct
frontend connection to Codex. A finite internal connection enum is sufficient;
no runtime plugin registry or generic provider framework is needed. The shared
boundary carries normalized choices and existing harness events, not ACP JSON
masquerading as a second protocol.

The existing harness lock (§12.6) applies. Claude-to-Codex conversation transfer
and Codex as an AYLUL brain are outside this delivery. New images, background
tasks, and provider-specific slash commands are not prerequisites; unavailable
capabilities are reported honestly. Existing visible actions such as fork and
Send now must either work through Codex's matching methods before release or be
explicitly disabled through the agreed API, never accepted and silently ignored.

### Configuration and session lifecycle

Use the installed native Codex executable through an explicit absolute optional
`--codex` configuration path, paired with the absolute `--codex-home` for the
dedicated Shadows Codex profile. A person signs in once there with their
existing ChatGPT account through the standard Codex login flow. Absent
configuration leaves Claude usable and Codex unavailable with an actionable
reason. A configured missing executable,
missing login, rejected model, or failed handshake is a visible failure, never
a fallback to Claude or a fresh conversation.

**Codex versions.**
- The tested protocol is `crates/shadows-agent/src/codex/tested_protocol.json`. It is the extract of
  the app-server schema that Shadows uses: the methods it calls, the requests it answers, the
  notifications it reads, and every definition they reach.
- Its `version` is the floor. A CLI below it is refused.
- A CLI at or above it is checked once per daemon run, with `codex app-server generate-json-schema`.
  Additions pass. A removed or changed part of the extract refuses, and the harness list's reason
  names each change.
- A new version is adopted by running `adopt_the_installed_codex_protocol` and then the signed-in
  live Codex tests. The new snapshot is committed only if those tests pass.
- The first snapshot is 0.169.0. The 0.167.0 baseline's evidence stays in
  `docs/evidence/2026-11-07-codex-app-server-probe.md`.

Use one managed app-server per open conversation over `--listen stdio://`.
Initialize once, then create or resume the stored native thread ID. Reuse the
existing setup timeout, idle reaper, generation fencing and cancellation timeout.
`turn/start` acknowledges a start; only the matching `turn/completed` decides the
terminal result. An interrupt acknowledgment alone is not a stopped turn.
Unknown notifications do not terminate the dispatcher; malformed relevant
messages, EOF and RPC errors settle pending work with a failure.

### First permission and tool gate

Before shipping source or enabling the menu, B-85 must prove actual HTTP MCP
authentication, permitted tool use, denied authority and cancellation during a
tool call on 0.167.0. Start that proof with `read-only` and `approvalPolicy: never`.
A model's promise not to write is not permission enforcement.

Only the intended Shadows MCP server and its permitted tools may be inherited
by a Planner session. The existing grant policy remains authoritative for tool
writes and person-only approvals. Filesystem read-only does not prohibit an
authorized planning write through Shadows MCP; test those two boundaries apart.

Pass a thread grant in the child environment and reference its variable with
`bearer_token_env_var`. Do not put the bearer in process arguments, thread config
values, saved settings, prompts, invocation records, logs or rollout files.
Issue the grant through Harness/Grants before constructing the authenticated
child; revoke it on setup failure, close and replacement. Never expose unrelated
provider secrets to the Codex child.

The first Codex mode is `read-only`, also the default. App-server opens and
resumes with `sandbox: "read-only"` and `approvalPolicy: "never"`. Windows
uses explicit `windows.sandbox="mxc"`, measured with a real command that
started and was refused a write. Workspace write modes require their own
policy and enforcement proof before they can be offered.

The Planner reads and searches the project's files in this mode through
read-only shell commands (Mohammed, 2026-11-11): reading before planning is
required on every harness, and on Codex the shell is its only reader. Its
instructions say so and forbid commands that write, install, build, start a
server or reach the network; the sandbox refuses the writes. Nothing restricts
reads to the project folder; the instructions do.

Use the dedicated `CODEX_HOME` in the child environment. Keep user MCP
settings in the regular Codex home and the dedicated profile reserved for
Shadows. Refuse a dedicated home with unexpected MCP configuration before
opening a thread. Force the canonical project root untrusted with a
process-level `projects.<root>.trust_level="untrusted"` override, even if
an existing config trusts it. Disable `features.apps`, `features.plugins`,
`features.hooks`, `features.multi_agent`, and `web_search` for the child.
The Windows probe verified that even a project MCP server added after
preflight did not start. The earlier probe with an editable shared home
could start a new server in that interval. Checking inventory after open
remains a verification step and cannot replace isolation before open.

Configure the one Shadows HTTP MCP server as required. Set its
`enabled_tools` from the thread grant's tool policy, with
`default_tools_approval_mode="prompt"` and explicit
`approval_mode="approve"` for the supported non-approval tools. The
initial Codex path leaves `vision_approve`, `map_approve`, `roadmap_approve`
and `plan_approve` unapproved. The person's approval actions continue
through Shadows. Exclude the bearer variable from the shell environment.
The authenticated Windows evidence, including the tool inventory and
refusals, is recorded in the linked probe (`docs/evidence/2026-11-07-codex-app-server-probe.md` at `4031168f`).

Permission requests that still reach the Planner are refused and shown as
refusals. Interactive approval support for AYLUL is not extended in this work.
A revoked grant cannot authorize a later tool write, including after resume;
a fresh opening uses its freshly issued grant.

### Choices, events and usage

Populate models and per-model efforts from `model/list`; do not hard-code the
current catalog or treat a listed model as an account entitlement. Apply selected
settings to the next `turn/start` and preserve the existing remembering and busy
rules. Report requested values separately from whatever Codex actually reports.
An idle selection acknowledged locally is not proof of successful inference.

Translate Codex item IDs, text deltas, tool starts/completions, refusals and turn
endings into the existing event vocabulary in dispatch order. Preserve item
identity to avoid duplicated final text. A resumed transcript is not emitted as
new live messages. Replayed usage snapshots must not charge the same turn again.

For the existing last-request context figure, use Codex's reported
`tokenUsage.last.totalTokens` and `modelContextWindow`, when valid. Cached input
is already represented in input usage; do not add it again. Never use the
cumulative `tokenUsage.total` as occupancy or infer a 1M window. Account limits
come from Codex's reported windows and reset times. Missing values stay unknown;
token counts do not imply a monetary cost.

### Acceptance

The first runnable path must create/read a planning draft with Codex through
Shadows' real MCP authority, reject a forbidden write/approval, confirm Stop,
and continue after a process restart. The browser must show the actual selected
harness, its offered model/effort, streamed reply, tool results, refusals, and
reported usage. Claude's existing session and permission behavior must still
pass its focused regressions. Acceptance is a real daemon/browser/log run in
addition to protocol fixtures; this section is not marked built from the earlier
standalone transport probe.

Protocol references: [App-server](https://learn.chatgpt.com/docs/app-server),
[MCP configuration](https://learn.chatgpt.com/docs/extend/mcp?surface=cli), and
[configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference).
The installed CLI's generated schemas and B-85's measurements settle version-specific
payloads and enforcement; an online example alone does not prove either.
