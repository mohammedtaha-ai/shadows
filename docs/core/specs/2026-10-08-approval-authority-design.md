# Section 24 — Who Approved: Principal and Agent

- **Date:** 2026-10-08.
- **Status:** Accepted by Mohammed in conversation on 2026-10-08. The
  real-adapter probe ran on 2026-10-12 and §24.2–§24.3 were amended with
  Mohammed the same day. Enforcement is §23.9 PR 3b, before §23's structure
  write (PR 4).
- **Evidence:** the earlier `shadow` repository (outside this one): its actor
  crate (two fields per write), its core authority module (the core as the
  boundary) and its 2026-09-10 authentication design, whose threat table states
  that a process running as the user was not stopped. Read, not run.
- **Related owners:** §13.2 (approval is the person's; its OPEN), §13.6
  (Shadows' MCP server), §13.7 (grants), §13.8 (the Planner's session),
  §1 (the request guard), §17 (executors), §23 (proposals and the structure).

This section owns how Shadows records who approved something and enforces
that a person's approval cannot be forged. It closes §13.2's OPEN and §23.7's
for the Planner.

## 24.1 Two fields, not one

Every approval, and every write that §23 gates, records two things:

| Field | Answers | Values |
|---|---|---|
| **principal** | On whose behalf | The local person (`user:local`); one person until teams exist |
| **agent** | What performed it | `human` (the person in the web client), `planner:<harness>`, `external:<grant>`, later `executor:<harness>` |

One field cannot tell "the person decided this" from "a model did it during
the person's session", and that is a safety distinction. Today's `Writer`
(`Person`, `Planner`, `External`) is the agent; the principal is added beside
it, in the command record and on every approval.

The agent comes from the connection, never from a request's arguments: an
MCP call is the grant's holder, whatever its arguments say; an HTTP write is
`human` only on the web client's routes (§24.3).

## 24.2 Three kinds of approval

| Kind | Recorded as | Shown |
|---|---|---|
| The person clicks **Approve** | principal = person, agent = `human` | "Approved by you" |
| The person asks the Planner in the conversation, and it approves with a tool | principal = person, agent = `planner:<harness>`, with the person's message of that turn | "Approved by the Planner at your request", linked to the message |
| The Planner approves without being asked | the same record; the linked message shows no such request | The same line; the person reads the message and judges |
| The person answers an external agent's question, and it approves with a tool | principal = person, agent = `external:<grant>`, no linked message | "Approved through <connection name>" |

So the Planner gets approval tools — one per thing it proposes (§23.5) and
for plans (§13.2) — and every approval through them is recorded in its name.
The code cannot read whether the person truly asked; it links the approval to
the person's message in the same turn, so the person can see it.

**Two approvals stay the person's only**, by the button in the web client:

- **Create structure.** It writes to disk; no MCP tool calls it (§23.7).
- **A first map that carries a waiver** (§23.5). A waiver gives up a
  mandatory part of the person's project; the Planner's map approval tool
  refuses any proposal that carries one, and says the person must approve it.
  A map without waivers, and a later one-part change, the Planner may approve
  at the person's request.

Decided with Mohammed on 2026-10-12.

An external agent (`external:<grant>`) approves only its own proposals, after asking the person
with its own question tool; the two approvals above stay the button's. Shadows trusts its word,
and the distinct record is the safeguard
([guided MCP tools, "Elicitation is not this"](../../backend/specs/2026-11-28-guided-mcp-tools-design.md#elicitation-is-not-this), ruling of 2026-12-05).

## 24.3 What must be impossible: the Planner as `human`

The one forgery that matters is an approval recorded with agent = `human`
that the person did not click. The Planner could do it only by sending the web
client's own HTTP request from a shell (`curl`). The earlier `shadow` did not
stop this; this section does, by fixing the Planner's hands, having `auto`
review its one shell, and making the core check the agent itself:

1. **The Planner's tools are fixed by Shadows** when it opens the session.
   Its base tools are Read, Grep, Glob, WebSearch, WebFetch, ToolSearch, Agent,
   TodoWrite and Bash, plus Shadows' MCP tools. The project switches below may
   add `Skill` and the project's selected library MCP servers. ToolSearch is
   how Claude Code loads the deferred MCP tools; Agent starts the Planner's
   subagents (§22); TodoWrite keeps a list inside the session and writes no
   file. Bash is the Planner's shell on Claude Code, in `auto` mode, whose
   reviewer checks each command before it runs; it installs language servers and
   prepares the environment ([language servers design](../../backend/specs/2026-11-13-language-servers-design.md),
   Mohammed, 2026-11-13; `auto`'s review judged enough by Mohammed on 2026-11-25).
   Write, Edit and PowerShell stay unavailable. Shadows sends the built-in
   tool list as `_meta.claudeCode.options.tools` on every session opening; a
   tool not in the list does not exist in the session, so no mode can run it.
2. **The person's own Claude settings stay out**: `settingSources: []` and
   `strictMcpConfig: true`. That drops their MCP connectors, plugins, skills
   and hooks (a hook runs a shell command outside `auto`'s review), and also
   the project's `CLAUDE.md`; the project's instructions
   reach the Planner through Shadows' own (§13.8). Decided with Mohammed on
   2026-10-12.
3. **The Planner's subagents are advisers with the Planner's authority.**
   They inherit the same tools, Shadows' MCP tools included, over the same
   grant: what they propose or approve is recorded as `planner:<harness>`,
   with the same limits (no waiver map, no Create structure). They never run
   or write code. Executors are a different matter (the OPEN below). Decided
   with Mohammed on 2026-10-12.
4. **Claude Code's permission requests wait for the person.** Tools added by
   a project switch go through the conversation's mode. The switch grants no
   per-tool approval.
5. **A read never writes.** Every HTTP route that changes state is a `POST`,
   `PUT` or `DELETE`; a `GET` changes nothing, so a fetch tool cannot approve.
6. **The core is the boundary.** An approval method checks its agent itself;
   the tools and the client are defence in depth.

Items 1 and 2 describe a project whose `agent_tools` is `focused`. Since 2026-12-23
a project starts as `full`: its agents keep everything their CLI comes with. On
Claude Code the Planner, the designer and an ordinary conversation then read the
person's settings and the project's, and an executor the project's only.

**A repository's own settings wait for the person.** Claude Code runs the hooks,
MCP servers and helpers that a repository's `.claude/settings.json`,
`.claude/settings.local.json` and `.mcp.json` (its own or one in a folder above)
name as soon as a session opens, with the project's secrets and before any
message. It also runs what their `permissions` allow without a question. So in a
`full` project:

- Shadows reads those files and runs nothing of them. A key it does not know to be
  harmless counts, and so does a file it cannot judge: unreadable, not JSON, over
  1 MiB, or reached through a link that leads out of its folder. Of `permissions`,
  what only refuses or asks more (`deny`, `ask`, the keys that switch a mode off)
  does not count.
- `.claude/settings.local.json` is where Claude Code keeps what the person allowed for
  good. Its permissions count when git tracks the file, or cannot say: then the
  repository shipped them. So does each rule that was there before Shadows first opened
  a session in the folder: an unpacked archive can bring one, with or without a
  repository of its own. A rule added later in an untracked file is the person's, and
  asks nothing. A person who used Claude Code there before Shadows is asked once.
- When none of them starts or allows anything, sessions open as above.
- Otherwise every Claude Code session of the project opens without them:
  `settingSources` is `["user", "local"]`, or `["local"]` for an executor, and
  `CLAUDE.md` is appended as text. `local` is left out too when that file is one of
  those that count; otherwise it holds only what the person allowed for good, which
  Claude Code would write there and then ask again. The session's choices say
  `repository_settings: withheld`.
- The person accepts the exact content they were shown, in the project's settings.
  One changed byte asks again. Only the person's HTTP route accepts or withdraws; no
  MCP tool does. A conversation already open follows at its next message.

Codex needs none of this: Shadows opens every project as `untrusted`, and Codex then
loads neither the servers nor the hooks of its `.codex/` (probed on 0.142.0-alpha.6).

Two things of the same kind: Shadows' own Git calls start no hook, file watcher or
diff program a repository names, and a setup script an agent wrote runs before no
task until the person has run it once.

The Planner plans; writing code is the executors' (§17), and its instructions
keep its shell to reading the project and preparing the environment.

The probe (evidence: `docs/evidence/2026-10-12-planner-tool-lock-probe.md` at `0187365`,
code at `d8d3465`) showed on `claude-agent-acp` 0.81.1: without these options
the Planner's session held Bash, PowerShell, Write and Edit and the person's
claude.ai connectors (Google Drive, Claude Docs); with them, in both modes
Shadows offers (`acceptEdits`, `auto`) and in a subagent, none of those
existed, and a planted project hook, skill and `CLAUDE.md` that plain Claude
Code loaded did not reach the Planner. Bypass is not in Shadows' mode policy (§12.4) and was not run; the
tool list does not depend on the mode.

**The person may widen the Planner's reach, never its hands.** The project settings
switches in §23.9 PR 3c cover the MCP servers and skills of AYLUL's extension library (the
`Extensions` library AYLUL's agents switch; plugins are not offered, since a
plugin runs its own hooks), and the project's `CLAUDE.md`. Shadows never reads
the person's own Claude settings for them (Mohammed, 2026-11-25). Write, Edit
and PowerShell are never offered, and Bash stays as item 1 sets it: writing
code is the executors' (§17). Decided with Mohammed on 2026-10-12. Plan:
`docs/backend/plans/2026-11-25-planner-project-switches.md` at `3b17985f`.

In a `focused` project each switch is delivered without the settings it rides on, so
`settingSources: []` and `strictMcpConfig: true` stay and no hook runs
(probe: `docs/evidence/2026-11-25-planner-switches-probe.md`, Claude Code only):

- **`CLAUDE.md`:** Shadows reads the project's `CLAUDE.md` itself and appends it
  to the Planner's instructions. The `project` source is not sent for it: it
  brings the project's hooks with the file. A resumed or forked Claude session
  keeps the instructions it first opened with, so the switch reaches a new
  conversation (Mohammed, 2026-11-25).
- **MCP servers:** each chosen library server is passed in the session's
  `mcpServers` beside Shadows' own.
- **Skills:** Shadows builds a plugin folder holding only the chosen skills'
  folders (never a plugin's `hooks/`, commands, agents or MCP servers, since a
  plugin runs its own hooks), passes it in `plugins`, adds `Skill` to the tools,
  and names the chosen skills in `skills`, which also hides Claude Code's bundled
  ones.

> **OPEN — executors.** §17's executors need a shell, so §24.3's rule cannot
> protect them. **Closes when** §17 specifies their sandbox: a shell that
> cannot reach the daemon's port.

AYLUL agents have a shell too. That one never answers its own permission request is
decided in
[AYLUL agents and panel §7.8](../../aylul/specs/2026-11-01-aylul-agents-and-panel-design.md).

## 24.4 What this does not stop

Another program the person runs, or malware running as the same user, can
still send the web client's request. On a single-user machine that is inside
the trust boundary: it can read the database too. This section is about the
agents Shadows launches, which it controls.

## 24.5 Tests

1. An approval through an MCP tool records agent = `planner:<harness>` and
   the turn's person message, whatever its arguments claim.
2. In a `focused` project every Planner session opening (new, resume, fork) sends
   the fixed `tools` list, `settingSources: []` and `strictMcpConfig: true`. In a
   `full` one no session loads a repository's settings that the person has not
   accepted as they now stand.
3. No `GET` route changes state (one test walks the router).
4. Create structure has no MCP tool.
5. The Planner's map approval tool refuses a proposal carrying a waiver, and
   the same proposal approved by the person's button passes.

## 24.6 External human confirmation and assessment

Decided 2026-10-10 for a remote companion (then called NYLRA; AYLUL since
2026-10-19); not built.
§24.1's `user:local` is the current local identity, not a remote authentication
scheme. Before external commands, bind an authenticated account/device to an
authorized principal of the specific workspace. §1.7 owns workspace placement;
the cloud design in the separate `shadows-backend` repository (its architecture
§8) owns the confirmation delivery path. The runtime derives the actor from that
trusted path, never from a JSON field or forwarded model text.

There are two distinct effects:

- **Planner approval:** §24.2 continues to permit it and records the Planner as
  agent. It never satisfies an operation reserved for explicit human confirmation.
- **Human confirmation:** binds authenticated person/device, workspace, operation,
  exact proposal digest, source revisions, expiry and stable command identity.
  The owner validates both authority and current basis before accepting it, and
  records the intermediary/device separately without crediting the model as human.

Create structure remains human-only. AYLUL cannot turn a generic conversation,
preference, Planner approval or inferred "yes" into this authorization. The
trusted client shows the exact operation and proposal independently of model
output and requires a deliberate confirmation action. Voice may prepare a
proposal; voice-only approval remains unavailable until a separately reviewed
confirmation mechanism proves equivalent binding and origin. Optional future
delegated policies are explicit owner-enforced grants, never learned preferences.

**Delegation to AYLUL** (decided with Mohammed on 2026-10-13). The person may
let AYLUL approve on their behalf under an explicit grant the person creates
and can revoke. The approval is recorded with AYLUL as agent under that grant,
never as the person, the same way a Planner approval names the Planner. Shadows
stores and enforces grants over its own operations in the `grants` service;
matching is deterministic, and model output never decides. Create structure is
never grantable. This lands after the first AYLUL release, which delegates only
Claude Code and Codex requests on the laptop
(the NYLRA delivery spec, deleted 2026-10-19, Git `226d0a3`).

An assessment request through AYLUL runs with a capability set that cannot edit
or approve plans/agreements/proposals, create structure, or dispatch execution.
Durable assessment/conversation records are allowed; project adoption is not.
The core enforces these restrictions for each operation. A normal write-capable
Planner session with an "evaluate only" prompt does not satisfy this contract;
reject an assessment request when an enforced assessment context is unavailable.
Link the assessment to the intended work and source versions. Subsequent adoption
is a separate command and may require a fresh assessment if its basis changed.

An identical authenticated retry returns the original recorded outcome without
another effect; the same identity with different normalized content conflicts.
A stale first submission is refused. Replay does not bypass current authorization
to disclose a stored result, nor start new work after revocation.

> **OPEN — external authority proof.** Close before accepting remote mutations
> with a reviewed account/device binding protocol and executable checks for
> forged origins, stale proposals, revoked membership/devices, exact retries,
> cross-workspace misuse and assessment attempts to write. Existing loopback
> Origin checks and the §24.3 adapter probe are not proof of remote authority.
