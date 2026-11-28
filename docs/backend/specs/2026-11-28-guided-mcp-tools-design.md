# Guided MCP tools

Status: proposed by the controller on 2026-11-28 at Mohammed's request ("like a phone: pick a
tool, see its choices, pick one, see the fields to fill"); reviewed by Hamoud on 2026-11-28
against the code; not built. Tasks B-269 to B-275 in `docs/backend/stages.md`.
Evidence: [live run and elicitation probe](../../evidence/2026-11-28-external-agent-live-and-elicitation.md).
Related: [external connections](2026-11-18-external-agent-connections-design.md#an-external-agent-works-like-the-planner-mohammed-2026-11-28),
[§24.2](../../core/specs/2026-10-08-approval-authority-design.md) (who approves).

Shadows' MCP tools tell an agent what it may do now and what each step needs, before it
guesses. The same answers serve the Planner and an external agent: one method each, no second
path for either.

## Why

On `testing10` an external agent reached a done task, but only after a run of refusals that
each named one problem: a folder, a rule id, then one layer at a time. It also had to read the
part catalog from Shadows' source, link a plan to an outcome in the browser, and fetch a second
`draft_ref` for a plan's next version. A map it proposed was accepted and then could not be
approved. The Planner avoids some of this only because its instructions carry the standards.

## The rule

The menu is `project_state`: the agent reads it before each step, and it says three things in
data, not prose to parse:

1. **Where it is**: the project's stage and what waits on whom.
2. **What it may do now**: the steps open at this stage, each with the tool, who acts (the
   agent, or the person with a button), and what the step needs.
3. **What each step needs**: the fields, with the values this project allows, read from its
   effective standards, approved vision, map and roadmap, never from the agent's memory.

### 1. `project_state` answers `next`

The MCP tool `project_state` gains `next`: the stage's open steps, in order. A step names its
tool or the person's button, and `needs`:

| Stage | Steps | Needs carries |
|---|---|---|
| idea, vision | `vision_propose` per missing field | the fields still empty |
| map | `map_propose` `first`, or `add` for a missing kind | each required kind and each waivable kind, with its layers (id, role, required) and the standards' rule ids |
| roadmap | `roadmap_propose` `first` | the approved part ids and titles |
| plans | `draft_start`, `task_ready` / `task_start` | the roadmap's outcomes and the approved parts, the plans with tasks ready to start |
| any | the person's approval | each pending proposal and the page that approves it |

- A step names only tools both the Planner and an external connection hold, so the answer does
  not depend on the grant. An approval step is always `by: person` with its page; the
  Planner's approval at the person's request (§24.2) stays in its instructions.
- `ProjectState` builds `next` from the owners that hold each fact: Design (stage, vision,
  outcomes, pending proposals, and what a map proposal needs), Plans and Runs (plans and ready
  tasks). It writes nothing.
- What a map proposal needs (kinds, waivable kinds, layers, rule ids) is Design's: Design
  already applies those rules over the project's effective standards (`MapRules`), so it
  answers them too, and `ProjectState` does not read Standards itself.
- `next` is on the MCP answer only. The HTTP view the web reads
  (`GET /api/projects/{id}/state`) does not change, so the web needs no request.

### 2. A refusal names everything at once

A map proposal is checked whole and refused with the list of every finding, each with its code,
its path (`parts[0].layers`), what is wrong and, when the finding has them, the allowed values.
A roadmap proposal's shape checks answer the same list. One method per rule keeps doing the
check; it collects instead of returning at the first finding.

- The finding list is one type for map and roadmap. Over MCP it is data. Over HTTP the code
  stays `MAP_REFUSED` (422) and the message lists every finding, one per line, each still
  prefixed by its code, so the web's shape does not change.
- A plan edit already answers every problem at once (`PlanInvalid` carries a list); it is
  unchanged.

### 3. A proposal is checked as its approval will be

`map_propose` runs the checks approval runs on the whole map: missing kinds, waivers and, for a
first map, unserved goals and legacy parts needing adoption. `roadmap_propose` runs its
approval's one check that it lacks: a remove of an outcome that has children or plans. A
proposal approval would refuse is refused when proposed. Each check is one method that both
the proposal and the approval call.

- The proposal is checked against the records as they are when proposed; approval checks again
  against the records then.
- Checks about who approves or the proposal's own status stay in approval only: a first map
  with waivers is approved by the person's button, and a superseded or outdated proposal is
  refused.

### 4. Fewer steps

- `draft_start` takes `outcomes`: the roadmap outcome ids the plan serves, each checked by
  Design as an outcome of the project. Plans writes those links in the same write as the draft,
  as it already links `parts` there. The Roadmap page's own link goes through a design edit
  with an expected revision, which an agent starting a draft does not hold, so it is not used.
- An external agent's `draft_start` takes `command_id`, as its other writes do, and its
  idempotency anchors on it. `draft_prepare` and `draft_ref` go, with the table that held the
  refs. Starting a plan's next version needs `plan_id` and `reason` only. This replaces the
  draft reference of the external connections spec ("Scope and alternatives").

### 5. After a write

A write's answer does not repeat the menu. Each write's tool description ends by telling the
agent to read `project_state` for its next step. An answer that carried `next` itself would
need the adapter to call a second service after the write, and an adapter calls one method;
no service can call `ProjectState`, which depends on them.

## Elicitation is not this

MCP elicitation sends a form to the client, which shows it to the person, and returns their
answer to the tool. Claude Code declares it. Headless, it answers `cancel`. Through ACP, the
adapter forwards it to a client that declares it; Shadows' client declares none (evidence
above). It does not guide the model, so this design does not use it.

> **OPEN — the person answers Shadows through their own client.** An elicitation form could
> let the person approve an external agent's proposal, or answer its question, from inside
> Claude Code or Codex. Today an external agent never approves and the person approves with the
> web button (external connections spec, "Its tools"), because Shadows cannot show the person
> acted: a client may answer a form without the person (headless answered at once). The
> Planner is not affected: it already asks the person in its Shadows conversation.
> **Closes when** the interactive Claude Code and Codex runs are recorded, including whether a
> client hook can answer a form, and Mohammed then decides whether a form answer counts as the
> person's.

## Not in this design

- Python checks left inconclusive by `__pycache__` (finding 5 of the live run) are the checks'
  owner's; it is a separate task.
- The Planner's instructions keep their standards text; `next` does not replace them.

## Tests

1. `project_state` over MCP on a project at each stage answers the steps and values the table
   lists, the same for a Planner grant and an external grant; the HTTP state view is unchanged.
2. A first map with an invalid folder, an unknown rule and two missing layers is refused once
   with four findings.
3. A first map with no `database` part is refused by `map_propose`; an approvable one still
   approves.
4. `draft_start` with `outcomes` produces a plan with no `approval_missing` outcome.
5. An external `draft_start` with `command_id` and a replay of it answer the same plan, and a
   next version starts with `plan_id` and `reason`.
6. A live rerun of the `testing10` path from idea to done task needs no refusal the `next` answer
   did not prevent.
