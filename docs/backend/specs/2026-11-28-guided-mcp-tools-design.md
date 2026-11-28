# Guided MCP tools

Status: proposed by the controller on 2026-11-28 at Mohammed's request ("like a phone: pick a
tool, see its choices, pick one, see the fields to fill"); not reviewed; not built.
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

Every answer an agent reads says three things in data, not prose to parse:

1. **Where it is**: the project's stage and what waits on whom.
2. **What it may do now**: the steps open at this stage, each with the tool, who acts (the
   agent, or the person with a button), and what the step needs.
3. **What each step needs**: the fields, with the values this project allows, read from its
   effective standards, approved vision, map and roadmap, never from the agent's memory.

### 1. `project_state` answers `next`

`project_state` gains `next`: the stage's open steps, in order. A step names its tool or the
person's button, and `needs`:

| Stage | Steps | Needs carries |
|---|---|---|
| idea, vision | `vision_propose` per missing field | the fields still empty |
| map | `map_propose` `first`, or `add` for a missing kind | each required kind and each waivable kind, with its layers (id, role, required) and the standards' rule ids |
| roadmap | `roadmap_propose` `first` | the approved part ids and titles |
| plans | `draft_start`, `task_ready` / `task_start` | the approved outcomes and parts, the plans with tasks ready to start |
| any | the person's approval | each pending proposal and the page that approves it |

`ProjectState` builds it from the owners that already hold each fact: Design (stage, vision,
map, outcomes, pending proposals), Standards (the effective catalog), Plans (plans and ready
tasks). It writes nothing.

### 2. A refusal names everything at once

A map proposal is checked whole and refused with the list of every finding, each with its path
(`parts[0].layers`), what is wrong and the allowed values. The same holds for a roadmap
proposal and a plan edit where the checks already exist. One method per rule keeps doing the
check; it collects instead of returning at the first finding.

### 3. A proposal is checked as its approval will be

`map_propose` runs the checks approval runs on the whole map: missing kinds, waivers and, for a
first map, unserved goals. `roadmap_propose` does the same for its approval's checks. A
proposal approval would refuse is refused when proposed. The check is one method that both the
proposal and the approval call.

### 4. Fewer steps

- `draft_start` takes `outcomes`: the approved outcome ids the plan serves. Plans writes those
  links in the same write as the draft, as the Roadmap page's link does today.
- An external agent's `draft_start` takes `command_id`, as its other writes do. `draft_prepare`
  and `draft_ref` go. Starting a plan's next version needs `plan_id` and `reason` only.

### 5. A write says what follows

Each write's answer carries the same `next` shape for the step after it. For example, a map
proposal's answer: "waits for the person on the Project map page; then `roadmap_propose`".

## Elicitation is not this

MCP elicitation sends a form to the client, which shows it to the person, and returns their
answer to the tool. Claude Code declares it. Headless, it answers `cancel`. Through ACP, the
adapter forwards it to a client that declares it; Shadows' client declares none (evidence
above). It does not guide the model, so this design does not use it.

> **OPEN — the person answers Shadows through their own client.** An elicitation form could let
> the person approve a proposal or answer a question from inside Claude Code. §24.2 keeps
> approval on the web button, because Shadows cannot show the person acted: a client may answer
> a form without the person (headless answered at once; whether a client hook can answer was not
> checked). **Closes when** Mohammed decides whether a form answer may count as the person's,
> and the interactive Claude Code and Codex runs are recorded.

## Not in this design

- Python checks left inconclusive by `__pycache__` (finding 5 of the live run) are the checks'
  owner's; it is a separate task.
- The Planner's instructions keep their standards text; `next` does not replace them.

## Tests

1. `project_state` on a project at each stage answers the steps and values the table lists, the
   same for a Planner grant and an external grant.
2. A first map missing a required kind is refused by `map_propose` with every finding at once.
3. `draft_start` with `outcomes` produces a plan with no `approval_missing` outcome.
4. An external `draft_start` with `command_id` and a replay of it answer the same plan.
5. A live rerun of the `testing10` path from idea to done task needs no refusal the `next` answer
   did not prevent.
