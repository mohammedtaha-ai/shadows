# Guided MCP tools

Status: proposed by the controller on 2026-11-28 at Mohammed's request ("like a phone: pick a
tool, see its choices, pick one, see the fields to fill"); reviewed by Hamoud on 2026-11-28
against the code; built on `main` in PR #80 (`ec50f66f`). Tasks B-269 to B-275 are in `docs/backend/stages.md` at `ec50f66f`.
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
| plans | `draft_start`; a draft: `plan_edit` or the Roadmap page until it is complete, then the person's approval on the plan's page; per task, what clears its start: `project_git_init`, `executor_catalog` and `task_executor_set`, then `task_start`, hearing the result, `task_checks` and `task_diff`, `task_done` | the roadmap's outcomes and the approved parts; a draft's problems and missing links; each unfinished task and the code that blocks its start |
| any | the person's approval | each pending proposal and the page that approves it |

- Every step but one is the same for any grant. An approval step is always `by: person` with
  its page; the Planner's approval at the person's request (§24.2) stays in its instructions.
- Hearing an attempt's result depends on who hears it: the author of the attempt's version
  (Runs' rule, the one the reports use). An external author gets `task_wait`; the Planner is
  told Shadows reports in its conversation; any other grant sees another author's attempt.
- Whether a draft is complete is Plans' answer, from the same method its approval calls
  (missing links, agreement bindings, the plan's blockers and dependency graph), so `next`
  never offers an approval the approval would refuse. A problem in the content goes to
  `plan_edit`; a missing part to `plan_edit` (a task writing into the part) or the Project
  map page; a missing outcome to the person on the Roadmap page, since no agent tool links
  one to an existing draft.
- Where an attempt's result stands is Runs' answer, one phase: running; reporting (checks
  still running or the report not yet kept); report waiting for its author; ready for review;
  ended with no commit. While it runs, reports or waits, its author hears it (an external
  author through `task_wait`). Ready for review, the steps are `task_checks`, `task_diff`,
  then `task_done` (which is the judgment), or `task_amend` while the attempt holds its scope
  and an addition is left (three after a Start);
  once its additions are spent and the scope released, a fresh `task_start` instead. Ended
  with no commit, the agent
  reads why (`task_runs`) and starts a new attempt when Start allows it; it is never sent to
  `task_checks` or `task_diff`, which would read an older committed attempt, nor to
  `task_amend`, which needs the latest attempt committed.
- The step limit counts steps an agent or the person can take, after blocked tasks are
  dropped, so the task that unblocks the others is never cut.
- `ProjectState` builds `next` from the owners that hold each fact: Design (stage, vision,
  outcomes, pending proposals, and what a map proposal needs), Plans and Runs (plans and ready
  tasks). It writes nothing.
- What a map proposal needs (kinds, waivable kinds, layers, rule ids) is Design's: Design
  already applies those rules over the project's effective standards (`MapRules`), so it
  answers them too, and `ProjectState` does not read Standards itself.
- A task is never ready without a chosen executor, and Start refuses a folder with no git.
  Runs already answers each task's blocker (`TaskRun.start.code`), the folder before the
  executor; `next` maps that code to the tool that clears it, so an agent reaches its first
  attempt from a plan just approved.
- `next` is on the MCP answer only. The HTTP view the web reads
  (`GET /api/projects/{id}/state`) does not change, so the web needs no request.

### 2. A refusal names everything at once

A map proposal is checked whole and refused with the list of every finding, each with its code,
its path (`parts[0].layers`), what is wrong and, when the finding has them, the allowed values.
A roadmap proposal's shape checks answer the same list. One method per rule keeps doing the
check; it collects instead of returning at the first finding.

- A finding's path names the field in the agent's request. An `add` or `change` is checked on
  the map merged with the old parts, so a finding is mapped back to the request's own part.
- The finding list is one type for map and roadmap. Over MCP it is data. Over HTTP the code
  stays `MAP_REFUSED` (422) and the message lists every finding, one per line, each still
  prefixed by its code, so the web's shape does not change.
- A plan edit already answers every problem at once (`PlanInvalid` carries a list); it is
  unchanged.

### 3. A proposal is checked as its approval will be

`map_propose` runs the checks approval runs on the whole map: missing kinds, waivers and, for a
first map, unserved goals and legacy parts needing adoption. `roadmap_propose` runs its
approval's tree checks: a remove of an outcome that has children or plans, and an outcome
placed under itself or its own descendant. Which outcomes have plans is Plans' (it owns the
links), so, as for the approval, Plans reads them in the proposal's transaction and hands
them to Design; `roadmap_propose` enters through Plans. A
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
  idempotency anchors on it (Mohammed, 2026-11-28: `draft_intent` is dropped), recorded under the project whether or not it names a plan: one
  `command_id` names one start, never a version in two plans. A retry is answered from the
  record before any check of a new write, so a start that succeeded still answers after its
  plan is archived. `draft_prepare` and `draft_ref` go, with the table that held the
  refs. Starting a plan's next version needs `plan_id` and `reason` only. This replaces the
  draft reference of the external connections spec ("Scope and alternatives").

### 5. After a write (Mohammed, 2026-11-28)

A write's answer does not repeat the menu. Each write's tool description ends by telling the
agent to read `project_state` for its next step. An answer that carried `next` itself would
need the adapter to call a second service after the write, and an adapter calls one method;
no service can call `ProjectState`, which depends on them.

### 6. A large plan, read and edited in parts (Mohammed, 2026-12-07)

From the Rasid run (2026-12-06, an external Claude Code planning 11 tasks): `workflow_get`
answered 108,600 characters, over the client's tool output limit; changing one task's `reads`
meant sending the whole task back; the executor was set by 11 calls; a `reads` path outside the
project passed silently; and the agent polled `project_state` with a script of its own instead
of waiting, so it read each commit before Shadows had checked it.

- **`workflow_get` takes `summary`.** With `summary: true` it answers the version's identity,
  state, revision, title and goal, its links and approval blockers, and per task only its
  number, title and counts of reads, writes and acceptance items. `task_get` reads one task
  whole. Without `summary` the answer is unchanged. Both reads reach the plan through the same
  scope check.
- **`plan_edit` takes `task_patch`:** `{ op: "task_patch", number, set: { title?, goal?,
  reads?, writes?, acceptance?, contract? } }`. Each field given replaces that field; the others
  keep their value; `contract: null` removes the contract. It is one more operation of the batch, under the same `expected_revision`,
  the same rules and the same approval; it changes a draft only, as every op does.
- **`task_executor_set` takes `task_numbers`,** a list, in place of `task_number`. Every task
  is checked and saved in one write; one unknown task refuses the whole call and saves nothing.
- **A path that leaves the project is a problem.** A task's `reads` or `writes` entry that is
  absolute, names a drive, holds a backslash or a `..` part is refused at edit, as the
  contract's exact paths already are. An exact `reads` path (no pattern) that is not in the
  project and that no task of the plan writes is a **warning** in the edit's answer
  (`warnings`), not a refusal: a task may read what an earlier plan will make. Patterns are not
  matched against the files.
- **A symbol that returns nothing says `()`.** The refusal "needs a return type" adds: write
  `{"type_name": "()"}` for one that returns nothing; the tool's schema says the same.
- **Waiting is said where the agent reads it.** The external instructions and the `task_start`
  and `task_wait` descriptions say: an attempt's commit comes before Shadows' checks, so do not
  judge it from `project_state` or `task_runs`; wait with `task_wait`: it answers reports, each with its kind (an attempt's end, a committed
  one's only after its checks ran; a conflict; an executor's reply; a recheck); call it again on `nothing_yet`, and for a wait in the background use the Stop
  hook Shadows' Settings gives the connection, or `POST /api/external/task-wait` with the
  connection's bearer (up to 540 seconds a call).

## Elicitation is not this

MCP elicitation sends a form to the client, which shows it to the person, and returns their
answer to the tool. Claude Code declares it. Headless, it answers `cancel`. Through ACP, the
adapter forwards it to a client that declares it; Shadows' client declares none (evidence
above). It does not guide the model, so this design does not use it.

**Decided (Mohammed, 2026-11-28): a form answer is never the person's.** An answer to an
elicitation form never counts as the person's approval or the person's answer. Why: Shadows
cannot tell whether the person or the client answered the form. Headless Claude Code answered
at once with no person; the desktop app's Claude Code 2.1.335 answered `decline` 67 ms after
the form was sent, with no box shown (probe, 2026-12-04).

**Decided (Mohammed, 2026-12-05): an external agent asks, then approves.** This replaces "approval
stays the person's button in Shadows' web client only" of 2026-11-28. After an external
Claude Code proposes a vision, map, roadmap or decision, it asks the person with its own
question tool (AskUserQuestion), and on the person's Accept approves its own proposal with
`vision_approve`, `map_approve`, `roadmap_approve` or `decision_accept`. Shadows records it as
principal `user:local`, agent `external:<grant>`, with no linked message, and shows it as
approved through that connection, never as the person's button. It cannot ask in a headless or
scheduled run, so it does not approve there and the proposal waits for the person. No hook
checks the answer: Shadows trusts the agent's word, and the distinct record is the safeguard.
The person's button alone still approves create structure, a first map carrying a waiver, and
a plan. Claude Code first; the Codex desktop app later. Plan:
`docs/backend/plans/2026-12-05-external-approvals.md` at `4345a65d`.

**Decided (Mohammed, 2026-12-05): what nobody answered waits, and the person may decline it.**
A pending proposal, from the Planner or from an external agent, shows on the web's "Waiting for
you" page, listed by Core, with Accept, Skip and Decline (the Planner's since L2, Mohammed
2026-12-21: `docs/backend/plans/2026-12-21-l2-waiting-for-you.md`). Each item names its
conversation entry, so the page links to the card. Decline is the person's button only: a declined vision, map or
roadmap proposal is `Declined`, a declined decision revision `declined`, and neither can be
approved after. An agent whose proposal the person declined in its question proposes a
replacement instead.
An agent may withdraw its own pending card or decision revision (`proposal_withdraw`), for a
card that is wrong with no replacement coming; a replacement uses `replaces` or a new revision.
The card reads `Superseded` with `withdrawn_at`, and the page answers it "Withdrawn".

## Not in this design

- Python checks left inconclusive by `__pycache__` (finding 5 of the live run) are the checks'
  owner's; it is a separate task.
- The Planner's instructions keep their standards text; `next` does not replace them.
- Left from the Rasid report (2026-12-07): screens that lead to each other still take create,
  create, revise; a check expected to fail until a later task (the plan places such a check
  where both tasks are done instead); structured deviations in a report; the shell a check runs
  in; a note to a task not started yet without a new version.

## Tests

1. `project_state` over MCP on a project at each stage answers the steps and values the table
   lists, the same for a Planner grant and an external grant except hearing a result; the
   HTTP state view is unchanged.
2. A first map with an invalid folder, an unknown rule and two missing layers is refused once
   with four findings.
3. A first map with no `database` part is refused by `map_propose`; an approvable one still
   approves.
4. `draft_start` with `outcomes` produces a plan with no `approval_missing` outcome.
5. An external `draft_start` with `command_id` and a replay of it answer the same plan, also
   after the plan is archived; the same `command_id` with another `plan_id` conflicts; a next
   version starts with `plan_id` and `reason`.
6. A roadmap remove of a planned outcome, and a change placing an outcome under its child, are
   refused when proposed; a remove whose outcome gained a plan after it was proposed is
   refused at approval.
7. A draft leads through `plan_edit` to the person's approval; from a plan just approved,
   with no executor chosen and no git, `next` leads to `task_start`; a running attempt gives
   its external author `task_wait`, a second external grant nothing to do, and the Planner
   no tool.
8. A live rerun of the `testing10` path from idea to done task needs no refusal the `next` answer
   did not prevent.
