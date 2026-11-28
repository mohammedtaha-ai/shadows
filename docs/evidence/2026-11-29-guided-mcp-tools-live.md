# Guided MCP tools live run (2026-11-29)

Facts, not decisions. Acceptance B-275 of the
[guided MCP tools](../backend/specs/2026-11-28-guided-mcp-tools-design.md). Branch
`feature/external-agents-like-the-planner` at `401de8db` (B-269 to B-274 and their fixes),
`shadows serve` from that build with migration 0087 applied, Claude Code 2.1.332,
`claude-agent-acp` 0.101.0.

## The run

The controller's Claude Code session acted as the external agent over its MCP connection. A new
project `testing11` (`4465b8e0-…`) had an empty folder, no git and no executor. Mohammed added the
project to the connection's allowed projects, approved the vision, map, roadmap and plan, and
linked the plan to its outcome on the Roadmap page. The agent read `project_state` before every
step and took the step `next` named.

| Step | `next` said | Result |
|---|---|---|
| idea | `vision_propose` per empty field | five cards, then the person's approval per card |
| map | `map_propose` `first` with each kind, its layers (id, role, required), waivable kinds and rule ids S1 to S10 | first map accepted at once, with `api` and `frontend` waived; approved |
| roadmap | `roadmap_propose` `first` with the part ids and folders | accepted at once; approved |
| plans | `draft_start` with the parts and outcome ids | started with `command_id` and no `outcomes`, on purpose |
| draft | `plan_edit` (blocker "the plan has no tasks"), and the person links an outcome on the Roadmap page | one `plan_edit` added T1; then only the outcome link and the person's approval were left |
| approved | `project_git_init`, then `executor_catalog` and `task_executor_set`, then `task_start` | each in turn |
| running | `task_wait` | `nothing_yet` over MCP; a background `POST /api/external/task-wait` answered `ended` |
| report acked | `task_checks`, `task_diff`, `task_done`, `task_amend` | check `c1` passed; T1 marked done |

**No refusal came during the run.** The earlier run on `testing10` had five refusals before its
map was approved, a hand link to the outcome it had to discover, and a second `draft_ref`.

The check ran `python -B -m unittest …`. `-B` stops Python writing `__pycache__`, so the check did
not come back inconclusive as on `testing10`. The checks' own handling of `__pycache__` is
unchanged.

## Found, not fixed

1. At stage `idea`, `missing` is `[]` while `next` lists the five empty vision fields.
2. While a field's card is pending, `next` still offers `vision_propose` for that field, beside
   the approval step.
3. `outcomes` in the answer lists only outcomes with a plan; `next` lists them all.
4. The `plan_edit` step's `needs` carries no `expected_revision`, so the agent read it with
   `workflow_get` (a fresh draft is at revision 0).
5. `draft_start` stays in `next` for every outcome, including the one that already has a plan.
6. The MCP client kept the tool schemas of the build it first connected to (`draft_start` still
   showed `draft_ref`) until it reconnects. The new `command_id` was accepted all the same.
7. The external connection reached `testing11` only after the person added it to the
   connection's projects in Settings; `project_state` answered `GRANT_SCOPE` until then. `next`
   cannot foresee this: no answer is given before access.
