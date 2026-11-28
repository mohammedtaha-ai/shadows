# External agent live run and MCP elicitation probe (2026-11-28)

Facts, not decisions. Branch `feature/external-agents-like-the-planner` at `5f44f841`,
`shadows serve` from that build, Claude Code 2.1.332, `claude-agent-acp` 0.101.0, MCP SDK 1.32.2.

## Live run: an external agent takes `testing10` from idea to a done task

The controller's Claude Code session, connected to Shadows over MCP with a connection token,
acted as the external agent. Mohammed approved the first vision cards; later approvals were
clicked in the browser by the controller at Mohammed's request, so they are recorded as
`human`.

What worked:

- `vision_propose`, `map_propose`, `roadmap_propose`: each card showed under "From an external
  agent" with `connection_id`, and approval stayed the button's.
- `draft_prepare` + `draft_start` + `plan_edit` wrote a plan whose page reads "External agent".
- `task_executor_set` recorded `chosen_by: external`; `project_git_init` and `task_start` ran.
- `task_wait` (MCP) answered the first attempt's `conflict` report; after `ack`, an immediate
  `none_running`. A background command on `POST /api/external/task-wait` with the bearer waited
  through the second attempt and answered its `ended` report. `task_done` closed the task.

What cost guesses (each refusal below came one at a time):

1. `map_propose` refused `folder: "."`, then an invented contract rule, then each missing layer
   in turn. The required parts, layers and rule ids are in the Planner's instructions
   (`core-harness` standards rendering) and in no tool an external agent has; the controller
   read `crates/core-standards/src/standards.yaml`.
2. `map_propose` accepted a first map with no `backend` or `database` part; only approval said
   `STAGE_BLOCKED missing part: backend, database`. `database` is not waivable.
3. A plan cannot be approved without an outcome (`approval_missing: ["outcome"]`), and no tool
   links one: the controller ticked it on the outcome's Roadmap page.
4. A plan's second version needs a new `draft_ref` from `draft_prepare`; `plan_id` alone was
   refused with `GRANT_SCOPE`.
5. Every Python check came back inconclusive: the run wrote `wc/__pycache__/*.pyc`, which Shadows
   counts as files the check changed. Shadows returned the task to the executor twice for it.

## Elicitation probe

A stdio MCP server with one tool that calls `elicitInput` with a form: an `action` enum
(`first`, `add`, `change`) and a `part` text field. Its code was in the session scratchpad and
is gone.

- **Claude Code, headless (`claude -p`)**: it declares `elicitation: {form, url}` in
  `initialize`. The tool's form was answered `{"action":"cancel"}` at once: no person to fill it.
- **Through ACP, as Shadows runs the Planner**: an ACP client that declared
  `clientCapabilities.elicitation.form` received `elicitation/create` with the message and the
  full schema, answered `accept` with values, and the MCP server received exactly those values;
  the model then read them in the tool's result.
- **Shadows' own ACP client** (`shadows-agent/src/acp/connection.rs`, `capabilities()`) declares
  no elicitation today, so the adapter does not forward a form to it.
- **Not run**: interactive Claude Code (a person in the terminal), and Codex.

An elicitation form is answered by the client, that is by the person or whatever answers for
them, and its result goes to the tool. It is not a menu for the model.
