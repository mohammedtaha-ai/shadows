# Code map

**Read this before writing code in `shadows`.**

Core work starts at [the service table on `AppCore`](../../crates/shadows-core/src/app.rs),
then the owning service's contract and implementation. That table is the Core
navigation authority, including internal owners without an accessor. The rows
below retain checked module coverage; use them to locate modules within the
owner selected through `AppCore`, or to navigate crates outside Core. The target
and its staged migration are owned by [section 14.12](../core/specs/2026-09-26-application-core-design.md#1412-service-ownership-and-staged-crate-extraction);
planned crates are not current owners until their implementation moves.

Two kinds of file, split by what can be checked:

| File | Kind | Answers |
|---|---|---|
| `crates/shadows-http/src/aylul_providers.rs` | provider HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_profiles_tests.rs` | AYLUL configuration route acceptance tests | `crates/shadows-http/src/contract.yaml` |
| this file | written by hand | *Where does my new code go?* The one job each crate and module holds, and the invariants no change may break. |
| each service's `contract.yaml` | written by hand, next to its code in `crates/core-<service>/` | *What must stay true of this service?* Its rules, its traps and its known gaps, in the shape of [`contracts/TEMPLATE.yaml`](./contracts/TEMPLATE.yaml). |

Correct a row when a change makes it wrong. The map
spans the whole workspace: every path below is relative to the repository
root. *Does this already exist, and with what signature?* is not written down:
the LSP or a search answers it from the code.

## Architecture Invariants

What the code keeps true, in rust-analyzer's style. Spec §14.6 owns them.

- `shadows-http` knows HTTP; nothing below it does. `shadows-core`,
  `shadows-agent` and `shadows-process` depend on no web framework and name no
  status code; the types an adapter serializes derive `utoipa::ToSchema`, which
  describes a shape and names no route.
- `shadows-core` never imports `axum` or `rmcp`.
- `shadows-lsp` knows no project, grant, task or table. It depends on no
  Shadows crate but `shadows-process`; the language servers design owns this one.
- Another service calls a service's `store` only through a function or method
  that store's contract declares, under `shared_in_transaction` (inside one
  write) or `called_by_other_services`. These are existing migration exceptions:
  new cross-service operations use the owner's service API, and each migration
  removes its old exception. Private stores do not by themselves prevent SQL
  against another owner's tables on a shared connection.

## What each crate and module owns

One job per row, stated without "and" — a conjunction here means the module
has quietly taken a second responsibility. A crate's row names its entry point
(`lib.rs` or `main.rs`); the rows after it are that crate's modules. The
reference file is the one to read before adding to that module: it is the
pattern to follow, not merely an example.

| Module | Its one job | Reference file |
|---|---|---|
| `crates/core-threads/src/store/design_session.rs` | linked design conversation persistence | `crates/core-threads/contract.yaml` |
| `crates/core-turns/src/audit.rs` | bounded read-only project review leads for personal Planner requests | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/design_session.rs` | linked design conversation commands | `crates/core-turns/contract.yaml` |
| `crates/shadows-mcp/src/design_session_tools.rs` | design conversation MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/core-design/src/mockups.rs` | mockup revision boundary | `crates/core-design/contract.yaml` |
| `crates/core-design/src/mockup_bundle.rs` | immutable mockup file storage | `crates/core-design/contract.yaml` |
| `crates/core-design/src/mockup_preview.rs` | what a mockup page needs to run | `crates/core-design/contract.yaml` |
| `crates/core-design/src/mockup_summary.rs` | mockup summary | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/mockups.rs` | mockup revision persistence | `crates/core-design/contract.yaml` |
| `crates/shadows-http/src/mockups.rs` | mockup HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-mcp/src/mockup_tools.rs` | mockup MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/core-runs/src/recheck.rs` | rechecking done tasks | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/rechecks.rs` | recheck persistence | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/recheck_live.rs` | a running recheck's output in memory | `crates/core-runs/contract.yaml` |
| `crates/core-plans/src/signal.rs` | live plan-show vocabulary | `crates/core-plans/contract.yaml` |
| `crates/core-harness/src/owners.rs` | harness configuration dependencies | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/live.rs` | live adapter opening | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/repository_settings.rs` | keeping a repository's own settings out of a session until the person accepts them | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/tasks.rs` | session background task state | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/permissions.rs` | live permission commands | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/standing_permissions.rs` | every permission that is not asked about again, listed and taken back | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/store/permission.rs` | permission command persistence | `crates/core-harness/contract.yaml` |
| `crates/core-providers/src/lib.rs` | provider configuration boundary | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/` | AYLUL provider configuration | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/model.rs` | public provider metadata | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/validation.rs` | provider input rules | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/presets.rs` | compiled provider presets | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/probe.rs` | bounded provider listing requests | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/listing.rs` | provider model response parsing | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/slug.rs` | generated configuration slug shape | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/error.rs` | provider refusals | `crates/core-providers/contract.yaml` |
| `crates/core-providers/src/store/` | provider configuration SQL | `crates/core-providers/contract.yaml` |
| `crates/core-agents/src/lib.rs` | agent configuration service | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/` | permanent AYLUL agent identities | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/model.rs` | public agent metadata | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/home.rs` | agent home seeding | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/readable.rs` | the projects the person lets an agent read | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/memory.rs` | an agent's notes, as the person controls them | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/notes.rs` | the note files in an agent's home | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/error.rs` | agent refusals | `crates/core-agents/contract.yaml` |
| `crates/core-agents/src/store/` | agent identity SQL | `crates/core-agents/contract.yaml` |
| `crates/core-extensions/src/` | the shared extension library | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/model.rs` | public extension metadata | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_catalog.rs` | native catalog pages | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_cli.rs` | bounded provider invocation | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_changes.rs` | reviewed provider changes | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/store/native_changes.rs` | native change receipts | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_access.rs` | revisioned plugin grants with skill exclusions | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/store/native_access.rs` | project native access SQL | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_detail.rs` | bounded native component metadata | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_policy.rs` | evidence-backed native role eligibility | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/native_opening.rs` | verified native inputs for one opening | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/claude_catalog.rs` | Claude catalog projection | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/codex_catalog.rs` | Codex profile-scoped package identity | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/files.rs` | bounded library file copies | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/mcp.rs` | MCP configuration commands | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/add_ons.rs` | the ready add-ons and each project's switches over them | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/bundled.rs` | embedded library import | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/trial.rs` | the trial an item carries beside its files | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/trial_run.rs` | running one item's own check on this computer | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/build.rs` | embedded library file index | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/assets/library/` | bundled library source items | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/error.rs` | extension library refusals | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/store/` | extension configuration SQL | `crates/core-extensions/contract.yaml` |
| `crates/core-usage/src/` | measured usage | `crates/core-usage/contract.yaml` |
| `crates/core-usage/src/projects.rs` | grouping of the project turns | `crates/core-usage/contract.yaml` |
| `crates/core-usage/src/model.rs` | usage report shapes | `crates/core-usage/contract.yaml` |
| `crates/core-usage/src/report.rs` | historical usage aggregation | `crates/core-usage/contract.yaml` |
| `crates/core-usage/src/store/` | usage row SQL | `crates/core-usage/contract.yaml` |
| `crates/core-person/src/` | the local person record | `crates/core-person/contract.yaml` |
| `crates/core-person/src/model.rs` | public person record | `crates/core-person/contract.yaml` |
| `crates/core-person/src/store/` | person record SQL | `crates/core-person/contract.yaml` |
| `crates/core-harness/src/extension_home.rs` | per-agent extension projection | `crates/core-harness/contract.yaml` |
| `crates/shadows-http/src/aylul_extensions.rs` | extension HTTP translation | `crates/core-extensions/contract.yaml` |
| `crates/shadows-http/src/native_extensions.rs` | native extension HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_extensions_tests.rs` | extension route acceptance | `crates/shadows-http/src/aylul_extensions.rs` |
| `crates/shadows-http/src/planner_switches.rs` | Planner switch HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/core-turns/src/store/usage.rs` | atomic turn usage insertion | `crates/core-turns/contract.yaml` |
| `crates/core-harness/src/profile_home.rs` | serialized agent home settings writes | `docs/aylul/specs/2026-10-19-aylul-claude-code-brain-design.md` |
| `crates/shadows-http/src/aylul_env.rs` | AYLUL environment HTTP translation | `crates/core-agents/contract.yaml` |
| `crates/shadows-http/src/aylul_env_tests.rs` | AYLUL environment route acceptance tests | `crates/shadows-http/src/aylul_env.rs` |
| `crates/shadows-agent/src/profile_tests.rs` | isolated profile environment tests | `crates/shadows-agent/src/profile.rs` |
| `crates/core-secrets/src/master_key.rs` | OS master key lifecycle | `crates/core-secrets/contract.yaml` |
| `crates/core-secrets/src/master_key_tests.rs` | master key lifecycle tests with in-memory credentials | `crates/core-secrets/contract.yaml` |
| `crates/shadows/src/config_tests.rs` | AYLUL startup configuration tests | `crates/shadows/src/config.rs` |
| `crates/core-secrets/src/lib.rs` | encrypted environment operations | `crates/core-secrets/contract.yaml` |
| `crates/core-secrets/src/error.rs` | secret operation failures | `crates/core-secrets/contract.yaml` |
| `crates/core-secrets/src/` | encrypted profile environment operations | `crates/core-secrets/contract.yaml` |
| `crates/core-secrets/src/model.rs` | secret environment metadata | `crates/core-secrets/src/model.rs` |
| `crates/core-secrets/src/redact.rs` | keeping secret values out of a text | `crates/core-secrets/contract.yaml` |
| `crates/core-secrets/src/token_shape.rs` | telling an unsaved secret by its shape | `crates/core-secrets/contract.yaml` |
| `crates/core-secrets/src/store/` | encrypted environment SQL | `crates/core-secrets/src/store/` |
| `crates/core-speech/src/lib.rs` | speech provider use | `crates/core-speech/contract.yaml` |
| `crates/core-speech/src/` | speech in and out | `crates/core-speech/contract.yaml` |
| `crates/core-speech/src/model.rs` | speech types with their preset rules | `crates/core-speech/contract.yaml` |
| `crates/core-speech/src/remote.rs` | bounded requests to a speech provider | `crates/core-speech/contract.yaml` |
| `crates/core-speech/src/error.rs` | speech refusals | `crates/core-speech/contract.yaml` |
| `crates/core-speech/src/store/` | speech settings SQL | `crates/core-speech/contract.yaml` |
| `crates/core-workspaces/src/` | each work's own folder and branch | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/git.rs` | the Git calls of workspaces | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/changes.rs` | what a work changed since its base | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/apply.rs` | moving the person's branch whole or not at all | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/checkout.rs` | the files of the person's folder while their branch moves | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/bring_in.rs` | the person's branch in a work that conflicts with it | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/marks.rs` | telling the marks of one conflict from text like them | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/recover.rs` | settling steps that stopped half way | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/line_ends.rs` | how the lines of a file end, before Git writes it and after | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/without.rs` | taking a work's changes out of its folder for one run | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/settings.rs` | work modes with their permissions | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/policy.rs` | what may apply without the person | `crates/core-workspaces/contract.yaml` |
| `crates/core-workspaces/src/store/` | workspace SQL | `crates/core-workspaces/contract.yaml` |
| `crates/core-secrets/src/crypto.rs` | authenticated environment encryption | `crates/core-secrets/src/crypto.rs` |
| `crates/core-grants/src/approval.rs` | transaction-local approval provenance | `docs/core/specs/2026-10-08-approval-authority-design.md` |
| `crates/core-db/src/template.rs` | test-only migrated database, made once a program and copied | `crates/core-db/contract.yaml` |
| `crates/core-db/src/write_observer.rs` | test-only committed-write observation | `crates/shadows/tests/openapi/read_only.rs` |
| `crates/core-design/src/decisions.rs` | project decision entry points | `crates/core-design/contract.yaml` |
| `crates/core-design/src/waiting.rs` | waiting proposal classification | `crates/core-design/contract.yaml` |
| `crates/core-design/src/decline.rs` | proposal decline command | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/proposal_decline.rs` | atomic proposal decline persistence | `crates/core-design/contract.yaml` |
| `crates/core-design/src/withdraw.rs` | an agent's withdrawal of its own proposal | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/proposal_withdraw.rs` | atomic proposal withdrawal persistence | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/decisions.rs` | persisting project decision revisions | `crates/core-design/contract.yaml` |
| `crates/core-design/src/analysis.rs` | how complete the design is | `crates/core-design/contract.yaml` |
| `crates/core-design/src/approvals.rs` | approving several items at once | `crates/core-design/contract.yaml` |
| `crates/core-design/src/identity.rs` | the project identity's versions | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/identity.rs` | persisting identity versions | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/element_approval.rs` | persisting an element's approval | `crates/core-design/contract.yaml` |
| `crates/shadows-http/src/analysis.rs` | analysis HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-mcp/src/identity_tools.rs` | identity MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/core-design/src/elements.rs` | project element entry points | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/elements.rs` | persisting project element revisions | `crates/core-design/contract.yaml` |
| `crates/core-design/src/map_proposals.rs` | map proposal service entry points | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/map_proposals.rs` | recording map proposals | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/map_proposal_shape.rs` | assembling proposed map shapes | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/map_proposal_read.rs` | reading map proposal state | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/map_approval.rs` | committing approved map proposals | `crates/core-design/contract.yaml` |
| `crates/core-design/src/map_rules.rs` | pure map validation | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/map_versions.rs` | durable map snapshots | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/roadmap_gate.rs` | refusing work that needs an approved roadmap | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/roadmap_seed.rs` | test-only seeding of the plans stage | `crates/core-design/contract.yaml` |
| `crates/core-design/src/roadmap_proposals.rs` | roadmap proposal service entry points | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/roadmap_proposals.rs` | recording roadmap proposals | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/roadmap_shape.rs` | checking proposed roadmap shapes | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/roadmap_proposal_read.rs` | reading roadmap proposal state | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/roadmap_approval.rs` | committing approved roadmap proposals | `crates/core-design/contract.yaml` |
| `crates/shadows/src/main.rs` | the one binary Shadows ships | `crates/shadows/src/cli/mod.rs` |
| `crates/shadows/src/cli/` | daemon startup | `crates/shadows/src/cli/args.rs` |
| `crates/shadows/src/desktop_runtime.rs` | desktop launch identity | `docs/aylul/native/specs/2026-10-20-aylul-desktop-web-companion-design.md` |
| `crates/shadows/src/runtime_record.rs` | private runtime record publication | `crates/shadows/src/runtime_record.rs` |
| `crates/shadows/src/runtime_record_tests.rs` | private record replacement tests | `crates/shadows/src/runtime_record.rs` |
| `crates/shadows/src/config.rs` | startup configuration resolved once | `crates/shadows/src/config.rs` |
| `crates/shadows/src/tracing.rs` | tracing subscriber setup | `crates/shadows/src/tracing.rs` |
| `crates/shadows-http/src/runtime.rs` | runtime readiness HTTP projection | `crates/shadows/src/desktop_runtime.rs` |
| `crates/shadows-http/src/lib.rs` | the HTTP/SSE surface every client talks to | `crates/shadows-http/src/project.rs` |
| `crates/shadows-http/src/project.rs` | the routes over projects, their threads included | `crates/shadows-http/src/project.rs` |
| `crates/shadows-http/src/conversation.rs` | the routes over a thread's conversation | `crates/shadows-http/src/conversation.rs` |
| `crates/shadows-http/src/queue.rs` | the routes of a conversation's waiting messages | `crates/shadows-http/src/queue.rs` |
| `crates/shadows-http/src/harness.rs` | the routes over harnesses, their sessions included | `crates/shadows-http/src/harness.rs` |
| `crates/shadows-http/src/terminals.rs` | project terminal routes and their socket | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/thread.rs` | the routes that change a planning thread itself | `crates/shadows-http/src/thread.rs` |
| `crates/shadows-http/src/tool_calls.rs` | the routes that read one tool call from its CLI transcript | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/workflow.rs` | the routes over plan versions | `crates/shadows-http/src/workflow.rs` |
| `crates/shadows-http/src/runs.rs` | routes over executor runs | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/works.rs` | the person's routes over a work with a folder of its own | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/work_modes.rs` | the person's routes over where agents write | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/grants.rs` | the routes over external agents' MCP grants | `crates/shadows-http/src/grants.rs` |
| `crates/shadows-http/src/external_wait.rs` | an external connection's wait for its reports over HTTP | `crates/shadows-http/src/external_wait.rs` |
| `crates/shadows-http/src/instructions.rs` | the routes over a project's Planner instructions | `crates/shadows-http/src/instructions.rs` |
| `crates/shadows-http/src/lessons.rs` | the routes over a project's lessons | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/design.rs` | the routes over a project's design workspace | `crates/shadows-http/src/design.rs` |
| `crates/shadows-http/src/project_state.rs` | ProjectState service HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/code_record.rs` | CodeRecord service HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/roadmap.rs` | the routes over roadmap proposals | `crates/shadows-http/src/roadmap.rs` |
| `crates/shadows-http/src/add_ons.rs` | project add-on routes | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/agreements.rs` | the routes over shared API agreements | `crates/shadows-http/src/agreements.rs` |
| `crates/shadows-http/src/code.rs` | the routes over the code index | `crates/shadows-http/src/code.rs` |
| `crates/shadows-http/src/code_file.rs` | the routes of the person's own editor | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/streams.rs` | Multiplexed SSE transport | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/sse.rs` | the replay-then-live stream's SSE framing | `crates/shadows-http/src/sse.rs` |
| `crates/shadows-http/src/routes/` | the route table | `crates/shadows-http/src/routes/mod.rs` |
| `crates/shadows-http/src/routes/mod.rs` | the order route groups mount in | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/routes/core.rs` | Core's route groups | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/routes/aylul.rs` | AYLUL's route groups | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/fs.rs` | choosing a project directory on this machine | `crates/shadows-http/src/fs.rs` |
| `crates/shadows-http/src/openapi.rs` | the OpenAPI document describing this API | `crates/shadows-http/src/openapi.rs` |
| `crates/shadows-http/src/deadline.rs` | enforcement of per-route response bounds | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/deadline_tests.rs` | deadline policy acceptance | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/version.rs` | the protocol versions this API speaks | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/failure/` | the transport mapping of a failure | `crates/shadows-http/src/failure/mod.rs` |
| `crates/shadows-http/src/failure/storage.rs` | how a storage failure becomes a status | `crates/shadows-http/src/failure/storage.rs` |
| `crates/shadows-http/src/failure/runs.rs` | how a run's failure becomes a status | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/failure/other.rs` | how a start, core or directory failure becomes a status | `crates/shadows-http/src/failure/other.rs` |
| `crates/shadows-http/src/guard.rs` | refusing requests pages were made to send | `crates/shadows-http/src/guard.rs` |
| `crates/shadows-mcp/src/lib.rs` | Shadows' MCP server | `crates/shadows-mcp/src/lib.rs` |
| `crates/shadows-mcp/src/auth.rs` | refusing a `/mcp` request that holds no live grant | `crates/shadows-mcp/src/auth.rs` |
| `crates/shadows-mcp/src/server.rs` | the tools a grant's kind may see | `crates/shadows-mcp/src/server.rs` |
| `crates/shadows-mcp/src/plan_tools.rs` | plan MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/agreement_tools.rs` | agreement tool translation | `crates/shadows-mcp/src/agreement_tools.rs` |
| `crates/shadows-mcp/src/workspace_tools.rs` | workspace read tool translation | `crates/shadows-mcp/src/workspace_tools.rs` |
| `crates/shadows-mcp/src/run_tools.rs` | task run tool translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/decision_tools.rs` | project decision tool translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/element_tools.rs` | Design elements MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/environment_tools.rs` | project environment MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/state_tools.rs` | ProjectState service MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/standing_tools.rs` | an AYLUL agent's one tool | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/record_tools.rs` | CodeRecord service MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/refusal.rs` | what an MCP tool call answers | `crates/shadows-mcp/src/refusal.rs` |
| `crates/shadows-core/src/lib.rs` | the application behind `AppCore` | `crates/shadows-core/src/app.rs` |
| `crates/shadows-core/src/app.rs` | the application's composition root | `crates/shadows-core/src/app.rs` |
| `crates/shadows-core/src/error.rs` | the stable failure taxonomy clients match on | `crates/shadows-core/src/error.rs` |
| `crates/core-db/src/command.rs` | external-command identity for idempotency | `crates/core-db/contract.yaml` |
| `crates/core-db/src/derive.rs` | command ids Shadows derives when a caller names none | `crates/core-db/contract.yaml` |
| `crates/core-db/src/journal.rs` | durable journal publication | `crates/core-db/contract.yaml` |
| `crates/core-db/src/id.rs` | the UUID id newtype pattern | `crates/core-db/contract.yaml` |
| `crates/core-db/src/embedded_migrations.rs` | Historical Windows profiles migration source selection | `docs/core/specs/2026-09-21-persistence-api-and-migrations-design.md` |
| `crates/core-db/src/before_upgrade.rs` | the copy of the database kept before an upgrade | `crates/core-db/contract.yaml` |
| `crates/core-db/src/lib.rs` | shared SQLite lifetime | `crates/core-db/contract.yaml` |
| `crates/core-db/src/error.rs` | database failure vocabulary | `crates/core-db/contract.yaml` |
| `crates/core-runs/src/` | the attempts at plan tasks | `crates/core-runs/src/lib.rs` |
| `crates/core-runs/src/lib.rs` | the Runs service | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/model.rs` | attempt values | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/error.rs` | run refusals | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/scope.rs` | enforcing task write scopes | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/ready.rs` | whether a task may start now | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/ready_group.rs` | the tasks the Planner may start together | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/start.rs` | starting an attempt | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/place.rs` | the folder an attempt works in | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/accept.rs` | taking finished works into the person's branch | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/by_policy.rs` | letting a finished work enter by the person's policy | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/works.rs` | the person's word on a work whose agent may still be at it | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/combined.rs` | the runs of works' checks on their files together, SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/amend.rs` | carrying an attempt on with the Planner's addition | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/lessons.rs` | the lesson a task leaves when it stops on the cap | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/lessons.rs` | persistence of lessons with the person's word on them | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/brief.rs` | reading the context an attempt was given | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/question.rs` | answering an executor's question about its own attempt | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/brief.rs` | saved attempt context SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/conflict.rs` | an executor's contract conflict on its own attempt | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/conflict.rs` | attempt conflict SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/author.rs` | external author reports SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/split.rs` | dividing a task and closing it after its parts | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/split.rs` | the writes that divide a task, and its closing checks SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/standing.rs` | where the tasks of every project's live plans stand | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/standing.rs` | reading where every project's tasks stand, in one snapshot | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/stop.rs` | stopping an attempt | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/saved.rs` | the uncommitted files an ended attempt left, from their copy to their return | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/saved.rs` | saved work SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/outside.rs` | the files an attempt's agent changed outside the folder it worked in | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/outside.rs` | SQL of the files changed outside an attempt's folder | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/git.rs` | git calls in a project folder | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/init.rs` | giving a project folder its repository | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/planner.rs` | the Planner's calls on its project's tasks | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/report.rs` | accepting an attempt's reported commit | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/range.rs` | reading every commit since an attempt's start | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/test_file.rs` | which paths are tests | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/no_test.rs` | telling a check that ran no test | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/shown.rs` | whether the tests a check names were run | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/basis.rs` | what a check's result stood on | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/proof.rs` | what proves each acceptance item now | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/witness.rs` | trying a passed check without the work it judges | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/stand_in.rs` | what stands in for a new module during such a run | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/proof.rs` | the finished results of a task's own checks, SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/changes.rs` | an attempt's file list by source | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/diff.rs` | reading an attempt's commit | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/changed_lines.rs` | every file that differs from a commit, with the lines that differ | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/care.rs` | how much care a task asks for with what its work really changed | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/watch.rs` | settling an attempt when its turn ends | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/notify.rs` | telling a plan's Planner how an attempt ended | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/author.rs` | keeping an attempt's report for its external author | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/recover.rs` | settling attempts at startup | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/checks.rs` | confirming an attempt's task checks | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/usage.rs` | measuring an attempt's own executor turn | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/transcript.rs` | reading an attempt's executor transcript | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/checks.rs` | check results SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/message.rs` | plain questions to a task's executor | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/executor_choice.rs` | validation of task executor choices | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/executor_choice.rs` | persistence of task executor choices | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/messages.rs` | ordered questions SQL | `crates/core-runs/contract.yaml` |
| `crates/core-runs/src/store/` | run persistence | `crates/core-runs/contract.yaml` |
| `crates/core-runtime/src/` | the runtime instance's lifecycle | `crates/core-runtime/src/lib.rs` |
| `crates/core-runtime/src/lib.rs` | runtime registration boundary | `crates/core-runtime/contract.yaml` |
| `crates/core-runtime/src/store/` | runtime row persistence | `crates/core-runtime/contract.yaml` |
| `crates/core-runtime/src/model.rs` | runtime identity values | `crates/core-runtime/contract.yaml` |
| `crates/shadows-core/src/testing/` | the test apparatus every crate's tests share | `crates/shadows-core/src/testing/mod.rs` |
| `crates/core-projects/src/` | the projects, the folders a person picks them from included | `crates/core-projects/src/lib.rs` |
| `crates/core-projects/src/model.rs` | the project types callers meet | `crates/core-projects/src/model.rs` |
| `crates/core-projects/src/store/` | a project's rows | `crates/core-projects/src/store/` |
| `crates/core-projects/src/harness_policy.rs` | which harness a thread or a project's modes may name | `crates/core-projects/src/harness_policy.rs` |
| `crates/core-projects/src/browse.rs` | showing a person the directories they can choose from | `crates/core-projects/src/browse.rs` |
| `crates/core-projects/src/repository_settings.rs` | what the Claude Code settings a repository carries would start | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/git_programs.rs` | which programs a folder's own Git settings name | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/git_answer.rs` | the person's answer to those programs | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/lasting.rs` | what the person allowed Claude Code for good in a folder | `crates/core-projects/contract.yaml` |
| `crates/core-threads/src/` | the planning threads, what they recorded included | `crates/core-threads/src/lib.rs` |
| `crates/core-threads/src/error.rs` | stable thread refusals | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/testing.rs` | test-only thread command contexts | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/store/records.rs` | snapshot-local thread facts | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/page.rs` | Thread window validation | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/store/page.rs` | Indexed history reads | `crates/core-threads/contract.yaml` |
| `crates/shadows-http/src/entry_pages.rs` | Thread window endpoints | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/environment.rs` | project environment routes | `crates/shadows-http/src/contract.yaml` |
| `crates/core-threads/src/model.rs` | the planning thread types callers meet | `crates/core-threads/src/model.rs` |
| `crates/core-threads/src/title.rs` | the text a title taken from a conversation may read | `crates/core-threads/src/title.rs` |
| `crates/core-threads/src/store/` | private ThreadsStore persistence | `crates/core-threads/src/store/thread.rs` |
| `crates/core-threads/src/store/remove.rs` | atomic removal of a planning thread | `crates/core-threads/src/store/remove.rs` |
| `crates/core-threads/src/store/standing.rs` | the thread facts a read of every project at once needs | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/said.rs` | the messages that hold the words a person remembers | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/store/said.rs` | the conversations a word search reads | `crates/core-threads/contract.yaml` |
| `crates/core-operations/src/` | durable operation lifecycle | `crates/core-operations/contract.yaml` |
| `crates/core-operations/src/model.rs` | durable operation values | `crates/core-operations/contract.yaml` |
| `crates/core-operations/src/store/` | private operation persistence | `crates/core-operations/contract.yaml` |
| `crates/core-operations/src/fork.rs` | transactional fork eligibility | `crates/core-operations/contract.yaml` |
| `crates/core-operations/src/testing.rs` | test-only runtime stop entry | `crates/core-operations/contract.yaml` |
| `crates/core-turns/src/testing.rs` | test-only lifecycle composition | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/` | Planner turns, from start to stop | `crates/core-turns/src/lib.rs` |
| `crates/core-turns/src/model.rs` | the operation types callers meet | `crates/core-turns/src/model.rs` |
| `crates/core-turns/src/store/` | turn command persistence | `crates/core-turns/src/store/turn.rs` |
| `crates/core-turns/src/store/queue.rs` | the queue's SQLite queries | `crates/core-turns/src/store/queue.rs` |
| `crates/core-turns/src/store/news.rs` | news that waits for a thread's next turn | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/store/words.rs` | the words of an answer that no entry holds yet | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/standing.rs` | what a read of every project at once needs of the turns | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/store/standing.rs` | the open questions and the queue sizes of every project | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/store/questions.rs` | the person_question SQLite queries | `crates/core-turns/src/store/questions.rs` |
| `crates/core-turns/src/store/changes.rs` | the stored Planner project changes | `crates/core-turns/src/store/changes.rs` |
| `crates/core-turns/src/store/steer.rs` | recording a steered message | `crates/core-turns/src/store/steer.rs` |
| `crates/core-turns/src/queue.rs` | the waiting messages of a conversation | `crates/core-turns/src/queue.rs` |
| `crates/core-turns/src/pass_on.rs` | an AYLUL agent's words, passed to a Planner by the person | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/record.rs` | the checks that commit a turn's start | `crates/core-turns/src/record.rs` |
| `crates/core-turns/src/steer.rs` | a Send now inside the turn's watcher | `crates/core-turns/src/steer.rs` |
| `crates/core-turns/src/turn.rs` | the recorded ending of a live Planner turn | `crates/core-turns/src/turn.rs` |
| `crates/core-turns/src/entries.rs` | turning harness events into durable entries | `crates/core-turns/src/entries.rs` |
| `crates/core-turns/src/tools.rs` | tool card collection | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/writes.rs` | the project files a turn's own calls wrote | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/hunks.rs` | edit hunk placement | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/subagents.rs` | gathering a subagent's tool calls into its card (§22) | `crates/core-turns/src/subagents.rs` |
| `crates/core-harness/src/` | the harnesses, each thread's open session included | `crates/core-harness/src/lib.rs` |
| `crates/core-harness/src/model.rs` | the harness shapes callers meet | `crates/core-harness/src/model.rs` |
| `crates/core-harness/src/store/` | harness persistence | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/assistant.rs` | choosing what a thread's adapter opens with, by harness kind | `crates/core-harness/src/assistant.rs` |
| `crates/core-harness/src/executor.rs` | opening an executor session from its task | `crates/core-harness/src/executor.rs` |
| `crates/core-harness/src/catalog.rs` | native model catalog probes | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/codex_check.rs` | the Codex protocol verdict for one daemon run | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/sessions.rs` | the live adapter connection each open thread holds | `crates/core-harness/src/sessions.rs` |
| `crates/core-harness/src/settings.rs` | setting an open session's options | `crates/core-harness/src/settings.rs` |
| `crates/core-harness/src/mode.rs` | durable conversation mode commands | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/fork.rs` | atomic conversation fork composition | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/store/mode.rs` | conversation permission persistence | `crates/core-harness/contract.yaml` |
| `crates/core-turns/src/store/remove.rs` | thread removal composition | `crates/core-turns/contract.yaml` |
| `crates/core-harness/src/setup.rs` | what a Planner session opens with | `crates/core-harness/src/setup.rs` |
| `crates/core-harness/src/planner_skills.rs` | Planner session skills folder | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/standards.rs` | Planner standards rendering | `crates/core-harness/src/standards.rs` |
| `crates/core-harness/src/offers.rs` | the latest choices each open session offers | `crates/core-harness/src/offers.rs` |
| `crates/core-harness/src/commands.rs` | the latest `/` list each open session sent | `crates/core-harness/src/commands.rs` |
| `crates/core-harness/src/transcript.rs` | reading a thread session's CLI transcript | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/titles.rs` | handing the titles a harness sends to its thread | `crates/core-harness/src/titles.rs` |
| `crates/core-plans/src/` | project plans under the rules of §16 | `crates/core-plans/src/lib.rs` |
| `crates/core-plans/src/model.rs` | the plan types callers meet | `crates/core-plans/src/model.rs` |
| `crates/core-plans/src/dependencies.rs` | task dependency value shapes | `crates/core-plans/src/dependencies.rs` |
| `crates/core-plans/src/bindings.rs` | exact agreement binding value shapes | `crates/core-plans/src/bindings.rs` |
| `crates/core-plans/src/binding_edit.rs` | person adoption entry point | `crates/core-plans/src/binding_edit.rs` |
| `crates/core-plans/src/map.rs` | project plan map value shapes | `crates/core-plans/src/map.rs` |
| `crates/core-plans/src/dependency_graph.rs` | start/complete dependency ordering | `crates/core-plans/src/dependency_graph.rs` |
| `crates/core-plans/src/store/` | plans' SQLite queries | `crates/core-plans/src/store/edit.rs` |
| `crates/core-plans/src/store/edit.rs` | changing a plan version | `crates/core-plans/src/store/edit.rs` |
| `crates/core-plans/src/store/draft.rs` | starting a plan version | `crates/core-plans/src/store/draft.rs` |
| `crates/core-plans/src/store/plan.rs` | a plan's state lifecycle with its versions | `crates/core-plans/src/store/plan.rs` |
| `crates/core-plans/src/store/read.rs` | reading plan versions | `crates/core-plans/src/store/read.rs` |
| `crates/core-plans/src/store/task.rs` | a plan version's task graph rows | `crates/core-plans/src/store/task.rs` |
| `crates/core-plans/src/store/dependencies.rs` | persisted cross-plan links | `crates/core-plans/src/store/dependencies.rs` |
| `crates/core-plans/src/store/bindings.rs` | persisted agreement adoption | `crates/core-plans/src/store/bindings.rs` |
| `crates/core-plans/src/store/binding_participants.rs` | captured adoption participant reads | `crates/core-plans/src/store/binding_participants.rs` |
| `crates/core-plans/src/store/graph.rs` | reachable latest-version dependency checks | `crates/core-plans/src/store/graph.rs` |
| `crates/core-plans/src/store/linked.rs` | captured dependency preview reads | `crates/core-plans/src/store/linked.rs` |
| `crates/core-plans/src/split.rs` | what a divided task and its parts read as | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/split_proposal.rs` | dividing a task by rule | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/split.rs` | the parts of a divided task SQL | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/tier.rs` | the care a person chose for a task SQL | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/map.rs` | captured latest-plan map reads | `crates/core-plans/src/store/map.rs` |
| `crates/core-plans/src/store/outline.rs` | the Active plans in outline | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/notifications.rs` | transactional dependency invalidations | `crates/core-plans/src/store/notifications.rs` |
| `crates/core-plans/src/store/view.rs` | showing a plan version in its conversation | `crates/core-plans/src/store/view.rs` |
| `crates/core-plans/src/ops.rs` | applying one batch of plan edits | `crates/core-plans/src/ops.rs` |
| `crates/core-plans/src/rules.rs` | what makes a plan invalid or unready | `crates/core-plans/src/rules.rs` |
| `crates/core-plans/src/write_paths.rs` | matching project files against task write patterns | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/scope.rs` | plan calls made under an MCP grant | `crates/core-plans/src/scope.rs` |
| `crates/core-plans/src/conversation.rs` | the plan in the conversation | `crates/core-plans/src/conversation.rs` |
| `crates/core-grants/src/` | grant authorization | `crates/core-grants/src/lib.rs` |
| `crates/core-grants/src/model.rs` | the grant types callers meet | `crates/core-grants/src/model.rs` |
| `crates/core-grants/src/external.rs` | external connection lifecycle | `crates/core-grants/contract.yaml` |
| `crates/core-grants/src/store/external.rs` | external connection persistence | `crates/core-grants/contract.yaml` |
| `crates/core-grants/src/store/` | an MCP grant's rows, from issue to revocation | `crates/core-grants/src/store/` |
| `crates/core-instructions/src/` | a project's numbered Planner instructions | `crates/core-instructions/src/lib.rs` |
| `crates/core-design/src/` | a project's design workspace | `crates/core-design/src/lib.rs` |
| `crates/core-design/src/vision_items.rs` | applying vision item changes | `crates/core-design/src/vision_items.rs` |
| `crates/core-design/src/store/vision_versions.rs` | stored vision versions | `crates/core-design/src/store/vision_versions.rs` |
| `crates/core-design/src/proposals.rs` | vision proposal entry points | `crates/core-design/src/proposals.rs` |
| `crates/core-design/src/store/proposals.rs` | recording vision proposals | `crates/core-design/src/store/proposals.rs` |
| `crates/core-design/src/store/proposal_read.rs` | reading proposal state | `crates/core-design/src/store/proposal_read.rs` |
| `crates/core-design/src/store/proposal_approval.rs` | approving vision proposals | `crates/core-design/src/store/proposal_approval.rs` |
| `crates/core-design/src/store/proposal_origin.rs` | proposal provenance | `crates/core-design/contract.yaml` |
| `crates/core-design/src/model.rs` | the workspace value shapes | `crates/core-design/src/model.rs` |
| `crates/core-design/src/agreement.rs` | shared agreement value shapes | `crates/core-design/src/agreement.rs` |
| `crates/core-design/src/agreement_validation.rs` | offline agreement content validation | `crates/core-design/src/agreement_validation.rs` |
| `crates/core-design/src/agreements.rs` | shared agreement service entry points | `crates/core-design/src/agreements.rs` |
| `crates/core-design/src/agreement_scope.rs` | grant attribution for agreement calls | `crates/core-design/src/agreement_scope.rs` |
| `crates/core-plans/src/agreement_review.rs` | agreement review value shapes | `crates/core-plans/src/agreement_review.rs` |
| `crates/core-design/src/store/agreement_binding.rs` | exact-version adoption checks | `crates/core-design/src/store/agreement_binding.rs` |
| `crates/core-plans/src/store/agreement_review.rs` | captured impact review | `crates/core-plans/src/store/agreement_review.rs` |
| `crates/core-design/src/store/agreements.rs` | captured agreement version reads | `crates/core-design/src/store/agreements.rs` |
| `crates/core-design/src/store/agreement_write.rs` | transactional agreement Draft mutations | `crates/core-design/src/store/agreement_write.rs` |
| `crates/core-design/src/parts.rs` | part service entry points | `crates/core-design/src/parts.rs` |
| `crates/core-design/src/workspace.rs` | a grant's read-only view of its project workspace | `crates/core-design/src/workspace.rs` |
| `crates/core-design/src/outcomes.rs` | outcome service entry points | `crates/core-design/src/outcomes.rs` |
| `crates/core-design/src/ops.rs` | normalization of workspace edits | `crates/core-design/src/ops.rs` |
| `crates/core-standards/src/` | project standards versions | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/model.rs` | public standards values | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/shipped.rs` | parsing the bundled structures | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/changes.rs` | what a newer version of a structure changes, in sentences | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/validation.rs` | project additions validation | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/exceptions.rs` | granting or withdrawing an exception to a project's structure | `crates/core-standards/contract.yaml` |
| `crates/core-design/src/stage.rs` | a project's stage from its workspace | `crates/core-design/src/stage.rs` |
| `crates/core-standards/src/store/` | immutable additions persistence | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/store/structures.rs` | the library's versions with each project's choice | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/store/exceptions.rs` | persistence of a project's exceptions | `crates/core-standards/contract.yaml` |
| `crates/core-turns/src/store/standards.rs` | invocation standards selection | `crates/core-turns/contract.yaml` |
| `crates/core-design/src/store/stage.rs` | reading a project's stage inputs | `crates/core-design/src/store/stage.rs` |
| `crates/core-design/src/store/outcomes.rs` | snapshot reads of outcomes | `crates/core-design/src/store/outcomes.rs` |
| `crates/core-design/src/store/outcome_edit.rs` | transactional outcome mutations | `crates/core-design/src/store/outcome_edit.rs` |
| `crates/core-design/src/store/hierarchy.rs` | transactional containment ordering | `crates/core-design/src/store/hierarchy.rs` |
| `crates/core-design/src/store/parts.rs` | snapshot reads of parts | `crates/core-design/src/store/parts.rs` |
| `crates/core-design/src/store/part_edit.rs` | transactional part mutations | `crates/core-design/src/store/part_edit.rs` |
| `crates/core-design/src/store/` | persistence of the design workspace | `crates/core-design/src/store/vision.rs` |
| `crates/core-design/src/store/vision.rs` | atomic workspace edits with immutable replay results | `crates/core-design/src/store/vision.rs` |
| `crates/codebase/src/` | a project's code on disk | `crates/codebase/src/lib.rs` |
| `crates/codebase/src/symbols.rs` | the questions the symbol index answers | `crates/codebase/contract.yaml` |
| `crates/shadows-index/src/` | what one source file defines | `crates/shadows-index/src/lib.rs` |
| `crates/code-record/src/code_index.rs` | the symbol index read through the project's map | `crates/code-record/contract.yaml` |
| `crates/core-turns/src/planning/map.rs` | the code map's lines in a planning context | `crates/core-turns/contract.yaml` |
| `crates/codebase/src/model.rs` | the code index types callers meet | `crates/codebase/src/model.rs` |
| `crates/codebase/src/store/` | private CodeStore index persistence | `crates/codebase/src/store/mod.rs` |
| `crates/codebase/src/store/links.rs` | transactional code link persistence | `crates/codebase/src/store/links.rs` |
| `crates/codebase/src/store/reach.rs` | live one-way project reach in a snapshot | `crates/codebase/src/store/reach.rs` |
| `crates/codebase/src/scan.rs` | walking a project's folder into the index | `crates/codebase/src/scan.rs` |
| `crates/codebase/src/scope.rs` | what a code question may read | `crates/codebase/src/scope.rs` |
| `crates/codebase/src/watch.rs` | one active project's worker | `crates/codebase/src/watch.rs` |
| `crates/codebase/src/active.rs` | which projects are active | `crates/codebase/src/active.rs` |
| `crates/codebase/src/content.rs` | file content digests a turn's hold compares | `crates/codebase/src/content.rs` |
| `crates/codebase/src/hold.rs` | what became of the files while a piece of work ran | `crates/codebase/contract.yaml` |
| `crates/codebase/src/links.rs` | reading a project's links | `crates/codebase/src/links.rs` |
| `crates/code-record/src/` | whether the code holds what a task's contract promised | `crates/code-record/contract.yaml` |
| `crates/code-record/src/error.rs` | code record refusals | `crates/code-record/contract.yaml` |
| `crates/code-record/src/model.rs` | the code record's values | `crates/code-record/contract.yaml` |
| `crates/code-record/src/verify.rs` | comparing a contract's symbols with the code | `crates/code-record/contract.yaml` |
| `crates/code-record/src/elements.rs` | judging a design element's build state | `crates/code-record/contract.yaml` |
| `crates/code-record/src/code_where.rs` | answering where a topic is | `crates/code-record/contract.yaml` |
| `crates/code-record/src/digest.rs` | the record's digest for a Planner's context | `crates/code-record/contract.yaml` |
| `crates/code-record/src/ranking.rs` | ranking a question's matches | `crates/code-record/contract.yaml` |
| `crates/code-record/src/store/` | the code record's persistence | `crates/code-record/contract.yaml` |
| `crates/code-record/src/store/elements.rs` | the record's element pins | `crates/code-record/contract.yaml` |
| `crates/code-record/src/store/lookup.rs` | reading the record for a question or whole | `crates/code-record/contract.yaml` |
| `crates/project-environment/src/` | what a project needs to run and its running commands | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/content.rs` | the rules a saved environment keeps | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/error.rs` | environment refusals | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/file.rs` | the form of an environment a repository carries | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/model.rs` | environment values | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/output.rs` | the last lines each command printed | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/run.rs` | the running commands of each project | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/suggest.rs` | reading a project's files for its commands | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/terminal.rs` | the terminals a person has open in a project | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/values.rs` | a project's values on their way to a process | `crates/project-environment/contract.yaml` |
| `crates/project-environment/src/store/` | the environment's persistence | `crates/project-environment/contract.yaml` |
| `crates/project-state/src/` | the project's state as Shadows knows it | `crates/project-state/contract.yaml` |
| `crates/project-state/src/board/mod.rs` | what keeps one project from its goal, as its readers receive it | `crates/project-state/contract.yaml` |
| `crates/project-state/src/board/read.rs` | asking each owner for its part of one project's board within a bound | `crates/project-state/contract.yaml` |
| `crates/project-state/src/board/rank.rs` | the rule that orders what is in the way | `crates/project-state/contract.yaml` |
| `crates/project-state/src/error.rs` | project state refusals | `crates/project-state/contract.yaml` |
| `crates/project-state/src/galaxy.rs` | the whole project as nodes and links | `crates/project-state/contract.yaml` |
| `crates/project-state/src/memory.rs` | what a new draft is told of its project's earlier work | `crates/project-state/contract.yaml` |
| `crates/project-state/src/model.rs` | the project's state as its readers receive it | `crates/project-state/contract.yaml` |
| `crates/project-state/src/next.rs` | the agent's available project steps | `crates/project-state/contract.yaml` |
| `crates/project-state/src/state.rs` | composing the project's state from its owners' reads | `crates/project-state/contract.yaml` |
| `crates/project-state/src/recent/mod.rs` | how far each project has come, as its readers receive it | `crates/project-state/contract.yaml` |
| `crates/project-state/src/recent/read.rs` | asking each owner for its part of the recent reading within a bound | `crates/project-state/contract.yaml` |
| `crates/project-state/src/recent/changes.rs` | keeping, of what was recorded since a look, what is still so | `crates/project-state/contract.yaml` |
| `crates/project-state/src/standing/mod.rs` | how every project stands, as its readers receive it | `crates/project-state/contract.yaml` |
| `crates/project-state/src/standing/read.rs` | asking each owner for its part of the standing within a bound | `crates/project-state/contract.yaml` |
| `crates/project-state/src/standing/place.rs` | giving each fact of the standing its project, its list and its order | `crates/project-state/contract.yaml` |
| `crates/project-state/src/standing/assistant.rs` | the standing as an AYLUL agent reads it | `crates/project-state/contract.yaml` |
| `crates/project-state/src/standing/told.rs` | which projects an AYLUL agent was told of | `crates/project-state/contract.yaml` |
| `crates/core-events/src/` | what clients watch live | `crates/core-events/src/lib.rs` |
| `crates/core-events/src/multiplex.rs` | Connection subscription lifecycle | `crates/core-events/contract.yaml` |
| `crates/core-events/src/multiplex_tests.rs` | Fair subscription delivery checks | `crates/core-events/contract.yaml` |
| `crates/core-events/src/model.rs` | journal replay cursor | `crates/core-events/src/model.rs` |
| `crates/core-events/src/subscription.rs` | one subscriber's replay-then-live stream | `crates/core-events/src/subscription.rs` |
| `crates/shadows-agent/src/lib.rs` | the managed harness connections | `crates/shadows-agent/contract.yaml` |
| `crates/shadows-agent/src/connection.rs` | the protocol-neutral managed connection | `crates/shadows-agent/src/connection.rs` |
| `crates/shadows-agent/src/codex.rs` | the Codex app-server launch policy | `crates/shadows-agent/src/codex.rs` |
| `crates/shadows-agent/src/codex/` | private Codex app-server protocol implementation | `crates/shadows-agent/src/codex.rs` |
| `crates/shadows-agent/src/codex/connection.rs` | ordered Codex JSONL dispatch | `crates/shadows-agent/src/codex.rs` |
| `crates/shadows-agent/src/codex/session.rs` | Codex thread opening | `crates/shadows-agent/src/codex.rs` |
| `crates/shadows-agent/src/codex/prompt.rs` | Codex turn lifecycle | `crates/shadows-agent/src/codex.rs` |
| `crates/shadows-agent/src/codex/mapping.rs` | Codex event translation | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/acp/` | private ACP protocol implementation | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp/connection.rs` | ACP transport initialization | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp/session.rs` | ACP session configuration | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp/prompt.rs` | ACP prompt lifecycle | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp/permissions.rs` | held ACP permission requests | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp/mapping.rs` | ordered ACP event translation | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/events/tool.rs` | tool activity reports | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/events/permission.rs` | what a permission request tells beside its title | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/events/subagent.rs` | subagent metadata | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/events/limits.rs` | reported account limits | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/events/usage.rs` | reported turn usage | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/events/` | harness report definitions | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/usage.rs` | session cost accounting | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/transcript.rs` | reading usage from CLI session files | `crates/shadows-agent/contract.yaml` |
| `crates/shadows-agent/src/transcript/` | private transcript readers | `crates/shadows-agent/contract.yaml` |
| `crates/shadows-agent/src/transcript/tool_call.rs` | reading one tool call from CLI session files | `crates/shadows-agent/contract.yaml` |
| `crates/shadows-agent/src/acp_tests.rs` | ACP boundary tests | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp.rs` | the ACP client connection to one adapter process | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/acp_tests.rs` | ACP boundary tests | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/acp.rs` | the ACP client connection to one adapter process | `crates/shadows-agent/src/acp.rs` |
| `crates/shadows-agent/src/events.rs` | what a harness connection reports | `crates/shadows-agent/src/events.rs` |
| `crates/shadows-agent/src/policy.rs` | the modes Shadows allows per harness | `crates/shadows-agent/src/policy.rs` |
| `crates/shadows-agent/src/profile.rs` | the child environment of an isolated Claude Code profile | `crates/shadows-agent/src/profile.rs` |
| `crates/shadows-agent/src/choices.rs` | reading the harness's offered choices | `crates/shadows-agent/src/choices.rs` |
| `crates/shadows-agent/src/account.rs` | the key of the account a CLI is signed in to | `crates/shadows-agent/contract.yaml` |
| `crates/shadows-agent/src/signed_out.rs` | the words a failure carries when its account is signed out | `crates/shadows-agent/contract.yaml` |
| `crates/shadows-agent/src/claude.rs` | the launch spec of the pinned Claude ACP adapter | `crates/shadows-agent/src/claude.rs` |
| `crates/shadows-process/src/lib.rs` | OS process ownership with whole-tree containment | `crates/shadows-process/src/lib.rs` |
| `crates/shadows-process/src/launch.rs` | child launch configuration | `crates/shadows-process/src/lib.rs` |
| `crates/shadows-process/src/persistent.rs` | independent process lifetime | `crates/shadows-process/src/lib.rs` |
| `crates/shadows-process/src/find.rs` | finding a program on PATH | `crates/shadows-process/src/lib.rs` |
| `crates/shadows-process/src/leftover.rs` | ending a tree a killed daemon left | `crates/shadows-process/src/lib.rs` |
| `crates/shadows-process/src/terminal.rs` | a shell on a terminal of its own | `crates/shadows-process/src/lib.rs` |
| `crates/shadows-setup/src/lib.rs` | finding the programs Shadows runs on this machine | `crates/shadows-setup/src/lib.rs` |
| `crates/core-harness/src/desktop_browser.rs` | the address of the browser open in the desktop | `crates/core-harness/contract.yaml` |
| `crates/shadows/src/cli/programs.rs` | the programs `serve` runs, named or found | `crates/shadows/src/cli/programs.rs` |
| `crates/shadows-process/src/bin/` | test apparatus that no product code links | `crates/shadows-process/src/bin/tree_probe.rs` |
| `crates/shadows-lsp/src/lib.rs` | one language server, spoken to over stdio | `crates/shadows-lsp/src/lib.rs` |
| `crates/shadows-lsp/src/client.rs` | the JSON-RPC client loop over a server's stdio | `crates/shadows-lsp/src/lib.rs` |
| `crates/fake-acp/src/main.rs` | test apparatus that no product code links | `crates/fake-acp/contract.yaml` |
| `crates/fake-acp/src/native_plugins.rs` | synthetic CLI marketplace | `crates/fake-acp/contract.yaml` |
| `crates/fake-acp/src/handlers.rs` | fake protocol handler registration | `crates/fake-acp/src/main.rs` |
| `crates/fake-acp/src/handlers/` | fake protocol request handling | `crates/fake-acp/src/main.rs` |
| `crates/fake-acp/src/handlers/session.rs` | fake session lifecycle requests | `crates/fake-acp/src/session.rs` |
| `crates/fake-acp/src/handlers/prompt.rs` | fake prompt requests | `crates/fake-acp/src/prompts.rs` |
| `crates/fake-acp/src/session.rs` | a fake session's state, offered to the client | `crates/fake-acp/src/session.rs` |
| `crates/fake-acp/src/mcp.rs` | calling the session's MCP server | `crates/fake-acp/src/mcp.rs` |
| `crates/fake-acp/src/steer.rs` | steering a prompt that waits for it | `crates/fake-acp/src/steer.rs` |
| `crates/fake-acp/src/prompts.rs` | the scripted answers to a prompt | `crates/fake-acp/src/prompts.rs` |
| `crates/fake-codex/src/main.rs` | test apparatus that no product code links | `crates/fake-codex/contract.yaml` |

The Web client in `web/` is a separate program outside this workspace and this
map; [`docs/frontend/codebase/README.md`](../frontend/codebase/README.md) is its
code map, and [`web/README.md`](../../web/README.md) says how to run it.

A module absent from this table is a module that does not exist yet. The
planned services are named in [`CLAUDE.md`](../../CLAUDE.md); this table is not
a second copy of that list, and the tree is what decides which of them are
real.

**This table is a working summary, not authority.** `CLAUDE.md` owns the
crates' single-ownership rules and the file-size rules; the specs indexed by
[`specs/README.md`](../core/specs/README.md) own the design. Where this
file disagrees with either, they are right and this file is the defect.

## What is deliberately not here

- **Line numbers.** Wrong at the first line inserted above them, with nothing
  failing when they lie. One field that rots silently costs the reader their
  trust in every field beside it.
- **Built / not-built status.** The tree answers it and
  each side's `stages.md` lists what is left. A third copy would record
  one fact in three places.
- **A list of declarations or signatures.** The LSP answers it
  exactly. A generated inventory did this until 2026-10-01, and cost every
  change a regeneration step.
- **Explanations of declarations.** Those live as doc comments on the
  declarations themselves.

| `crates/core-grants/src/writer.rs` | authenticated writer values | `crates/core-grants/contract.yaml` |
| `crates/core-grants/src/approver.rs` | approval provenance values | `crates/core-grants/contract.yaml` |
| `crates/core-grants/src/error.rs` | grant refusal mapping | `crates/core-grants/contract.yaml` |
| `crates/core-grants/src/tools.rs` | grant tool policy | `crates/core-grants/contract.yaml` |
| `crates/core-grants/src/testing.rs` | test-only grant entry points | `crates/core-grants/contract.yaml` |

| `crates/core-harness/src/wait.rs` | the wait a usage limit puts on an account | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/add_ons.rs` | joining switched-on add-ons to a session | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/reading.rs` | what an AYLUL agent may read, told at its opening | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/account.rs` | the account each CLI is signed in to | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/sign_in.rs` | whether a CLI's sign-in works | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/access.rs` | live session owner operations | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/tool_rules_home.rs` | recoverable MCP rule projection | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/store/invocation.rs` | invocation transaction entry points | `crates/core-harness/contract.yaml` |
| `crates/core-turns/src/stage.rs` | shared prompt stage facts | `crates/core-turns/contract.yaml` |

| `crates/core-design/src/error.rs` | error boundary | `crates/core-design/contract.yaml` |
| `crates/core-design/src/proposal_context.rs` | proposal context boundary | `crates/core-design/contract.yaml` |
| `crates/core-plans/src/agreements.rs` | agreements boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/design_edit.rs` | design edit boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/design_ops.rs` | design ops boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/design_views.rs` | design views boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/error.rs` | error boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/project_links.rs` | project links boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/roadmap_approval.rs` | roadmap writes over plan-linked outcomes | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/design_links.rs` | design links boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/design_parts.rs` | design parts boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/project_links.rs` | project links boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/testing.rs` | testing boundary | `crates/core-plans/contract.yaml` |
| `crates/core-turns/src/plan_show.rs` | plan show boundary | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/questions.rs` | the Planner's questions to the person | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/changes.rs` | the Planner's project file changes | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/apart.rs` | a conversation's own work, where its Planner writes | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/store/own.rs` | the cards of a conversation's own work | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/store/permission.rs` | the question whether an agent may write in the person's own files this once | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/weight.rs` | how much could go wrong with the files an agent changed itself | `crates/core-turns/contract.yaml` |

| `crates/core-turns/src/remove.rs` | thread removal orchestration | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/recover.rs` | ending the turns an earlier runtime left open | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/error.rs` | turn refusal mapping | `crates/core-turns/contract.yaml` |

| `crates/core-threads/src/attachment.rs` | bounded image validation through every animation frame | `crates/core-threads/contract.yaml` |
| `crates/core-threads/src/store/attachment.rs` | immutable image persistence | `crates/core-threads/contract.yaml` |
| `crates/shadows-http/src/attachments.rs` | image HTTP translation | `crates/core-threads/contract.yaml` |

| `crates/core-turns/src/store/images.rs` | neutral image read composition | `crates/core-turns/contract.yaml` |

| `crates/core-project-lifecycle/src/` | cross-owner project lifecycle | `crates/core-project-lifecycle/contract.yaml` |
| `crates/core-project-lifecycle/src/error.rs` | project removal refusal | `crates/core-project-lifecycle/contract.yaml` |
| `crates/core-project-lifecycle/src/store.rs` | atomic project removal composition | `crates/core-project-lifecycle/contract.yaml` |

| `crates/core-plans/src/store/event_projection.rs` | identifier-only plan event projection | `crates/core-plans/contract.yaml` |
| `crates/core-events/src/store.rs` | private journal replay persistence | `crates/core-events/contract.yaml` |
| `crates/core-events/src/store/recorded.rs` | what the journal holds of a project or of a conversation's turns, read back later | `crates/core-events/contract.yaml` |
| `crates/core-events/src/store_tests.rs` | terminal turn replay tests | `crates/core-events/contract.yaml` |
| `crates/core-messages/src/lib.rs` | group messaging boundary | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/model.rs` | group messaging values | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/error.rs` | group messaging refusals | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/groups.rs` | group lifecycle | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/store/mod.rs` | group persistence | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/store` | messaging persistence | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/store/deliveries.rs` | delivery persistence | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/store/write.rs` | message persistence | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/send.rs` | person message command | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/mentions.rs` | mention routing | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/bounds.rs` | delivery budget | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/prompt.rs` | member context rendering | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/deliveries.rs` | turn dispatch | `crates/core-messages/contract.yaml` |
| `crates/core-messages/src/replies.rs` | durable reply processing | `crates/core-messages/contract.yaml` |
| `crates/shadows-http/src/groups.rs` | group HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_agents.rs` | agent HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_reading.rs` | an agent's readable projects and notes over HTTP | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_person.rs` | person settings HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_usage.rs` | usage HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/aylul_threads.rs` | agent conversation listing | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/plan_design.rs` | plan association HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/standards.rs` | standards HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/transport.rs` | shared HTTP request handling | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-mcp/src/code_tools.rs` | code query MCP translation | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/external_tools.rs` | project selection for external MCP calls | `crates/shadows-mcp/src/contract.yaml` |
| `crates/shadows-mcp/src/turn_tools.rs` | plan display MCP translation | `crates/shadows-mcp/src/contract.yaml` |

| `crates/shadows-http/src/adapter_agreements_tests.rs` | adapter entry point agreements | `crates/shadows-http/src/contract.yaml` |
| `crates/shadows-http/src/contract.yaml` | HTTP adapter obligations | `crates/shadows-http/src/lib.rs` |
| `crates/shadows-mcp/src/contract.yaml` | MCP adapter obligations | `crates/shadows-mcp/src/lib.rs` |

| `crates/core-projects/src/lib.rs` | project registration boundary | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/error.rs` | project refusals | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/directory.rs` | project directory validation | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/agent_setup.rs` | Claude designer agent provisioning | `crates/core-projects/contract.yaml` |
| `crates/core-projects/src/store/agent_setup.rs` | agent setup decision persistence | `crates/core-projects/contract.yaml` |

| `crates/core-usage/src/lib.rs` | measured usage boundary | `crates/core-usage/contract.yaml` |
| `crates/core-usage/src/error.rs` | usage refusals | `crates/core-usage/contract.yaml` |

| `crates/core-person/src/lib.rs` | person preference boundary | `crates/core-person/contract.yaml` |
| `crates/core-person/src/error.rs` | person refusals | `crates/core-person/contract.yaml` |

| `crates/core-instructions/src/lib.rs` | numbered instructions boundary | `crates/core-instructions/contract.yaml` |
| `crates/core-instructions/src/designer.rs` | Codex designer instructions | `crates/core-instructions/contract.yaml` |
| `crates/core-instructions/src/model.rs` | public saved instructions | `crates/core-instructions/contract.yaml` |
| `crates/core-instructions/src/error.rs` | instructions failures | `crates/core-instructions/contract.yaml` |
| `crates/core-instructions/src/store/` | private instructions SQL | `crates/core-instructions/contract.yaml` |

| `crates/core-standards/src/lib.rs` | project standards boundary | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/error.rs` | standards refusals | `crates/core-standards/contract.yaml` |
| `crates/core-standards/src/structures/` | the bundled structures, with the text of every rule once | `crates/core-standards/contract.yaml` |

| `crates/codebase/src/lib.rs` | the Codebase service boundary | `crates/codebase/contract.yaml` |
| `crates/codebase/src/error.rs` | index refusals | `crates/codebase/contract.yaml` |
| `crates/codebase/src/testing.rs` | gated index inspection | `crates/codebase/contract.yaml` |
| `crates/codebase/src/inventory.rs` | the paged file inventory of a project's folder | `crates/codebase/contract.yaml` |
| `crates/codebase/src/place.rs` | what stands on disk at a path, by its real path | `crates/codebase/contract.yaml` |
| `crates/codebase/src/inputs.rs` | refusing a path that is not the project's own file | `crates/codebase/contract.yaml` |
| `crates/codebase/src/text_file.rs` | opening one file for the person to edit | `crates/codebase/contract.yaml` |
| `crates/codebase/src/definitions.rs` | what one file defines as it stands now | `crates/codebase/contract.yaml` |
| `crates/codebase/src/save.rs` | saving the file the person edited, never over a newer one | `crates/codebase/contract.yaml` |
| `crates/codebase/src/endings.rs` | a text file's line endings | `crates/codebase/contract.yaml` |
| `crates/codebase/src/replace.rs` | putting a whole file in another's place | `crates/codebase/contract.yaml` |
| `crates/codebase/src/git.rs` | asking git about a project's folder | `crates/codebase/contract.yaml` |
| `crates/codebase/src/folder_git.rs` | where a project's folder stands in git | `crates/codebase/contract.yaml` |
| `crates/codebase/src/difference.rs` | how one file differs from the last commit | `crates/codebase/contract.yaml` |
| `crates/codebase/src/changed.rs` | which of a note's files the project's branch changed after it | `crates/codebase/contract.yaml` |
| `crates/codebase/src/store/saves.rs` | the record of the files a person saved | `crates/codebase/contract.yaml` |
| `crates/codebase/src/store/inventory.rs` | file inventory persistence | `crates/codebase/contract.yaml` |
| `crates/codebase/src/lsp/` | the language servers a project's files want | `crates/codebase/contract.yaml` |
| `crates/codebase/src/lsp/catalog.rs` | the language-server catalog | `crates/codebase/contract.yaml` |
| `crates/codebase/src/lsp/ask.rs` | answering a code_lsp question | `crates/codebase/contract.yaml` |
| `crates/codebase/src/store/servers.rs` | the person's server settings persistence | `crates/codebase/contract.yaml` |

| `crates/core-agents/assets/aylul-profile/CLAUDE.md` | bundled agent home instructions | `crates/core-agents/contract.yaml` |
| `crates/core-agents/assets/aylul-profile/settings.json` | bundled agent home settings | `crates/core-agents/contract.yaml` |

| `crates/core-extensions/src/lib.rs` | extension library boundary | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/tool_rules.rs` | per-agent MCP tool rule commands | `crates/core-extensions/contract.yaml` |
| `crates/core-extensions/src/tool_list.rs` | bounded MCP tool discovery | `crates/core-extensions/contract.yaml` |

| `crates/core-threads/src/lib.rs` | thread command boundary | `crates/core-threads/contract.yaml` |

| `crates/core-grants/src/lib.rs` | grant authority boundary | `crates/core-grants/contract.yaml` |

| `crates/core-operations/src/lib.rs` | durable lifecycle boundary | `crates/core-operations/contract.yaml` |
| `crates/core-operations/src/error.rs` | operation failure vocabulary | `crates/core-operations/contract.yaml` |

| `crates/core-harness/src/error.rs` | harness failure vocabulary | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/prompt.txt` | Planner opening instructions | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/executor.md` | executor instructions with their tool list | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/executor_tools_claude.md` | Claude Code executor tool instructions | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/executor_tools_codex.md` | Codex executor tool instructions | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/schema_descriptions/` | harness wire description metadata | `crates/core-harness/contract.yaml` |

| `crates/core-design/src/openapi-3.1-schema.json` | bundled OpenAPI document schema | `crates/core-design/contract.yaml` |

| `crates/core-design/src/openapi-3.1-schema-base.json` | bundled OpenAPI schema-base validation | `crates/core-design/contract.yaml` |

| `crates/core-design/src/openapi-3.1-meta.json` | bundled OpenAPI vocabulary schema | `crates/core-design/contract.yaml` |

| `crates/core-design/src/openapi-3.1-dialect.json` | bundled OpenAPI schema dialect | `crates/core-design/contract.yaml` |

| `crates/core-turns/src/handles.rs` | live turn registry | `crates/core-turns/contract.yaml` |

| `crates/core-turns/src/prompt.rs` | prompt composition | `crates/core-turns/contract.yaml` |

| `crates/core-turns/src/shutdown.rs` | live shutdown orchestration | `crates/core-turns/contract.yaml` |

| `crates/core-turns/src/spawn.rs` | live registration | `crates/core-turns/contract.yaml` |

| `crates/core-events/src/error.rs` | event subscription failures | `crates/core-events/contract.yaml` |

| `crates/core-runtime/src/error.rs` | runtime startup failures | `crates/core-runtime/contract.yaml` |
| `crates/core-design/src/anchors.rs` | Planner anchor commands | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/anchors.rs` | Planner anchor persistence | `crates/core-design/contract.yaml` |
| `crates/core-harness/src/context_record.rs` | Planning context records | `crates/core-harness/contract.yaml` |
| `crates/core-harness/src/store/context_record.rs` | Planning context persistence | `crates/core-harness/contract.yaml` |
| `crates/core-turns/src/planning/mod.rs` | Planning context compilation | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/planning/block.rs` | Planning context rendering | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/planning/budget.rs` | Planning context budgets | `crates/core-turns/contract.yaml` |
| `crates/shadows-http/src/planning_context.rs` | Planning context HTTP translation | `crates/shadows-http/src/contract.yaml` |
| `crates/core-turns/src/planning/` | Planning context assembly | `crates/core-turns/contract.yaml` |
| `crates/core-design/src/layout.rs` | project layout ownership | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/layout.rs` | snapshot layout projection | `crates/core-design/contract.yaml` |
| `crates/core-design/src/structure.rs` | what of a project's map no longer fits its structure | `crates/core-design/contract.yaml` |
| `crates/core-design/src/store/structure.rs` | reading a project's structure beside its map | `crates/core-design/contract.yaml` |
| `crates/core-plans/src/task_context.rs` | approved task context boundary | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/execution.rs` | whether a plan version may start work now | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/live_versions.rs` | the Active plans' live versions | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/task_contract.rs` | task contract types with their one-task rules | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/tier.rs` | how much could go wrong with a task, read from its paths | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/changed_line.rs` | what one changed line touches | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/contract_uses.rs` | resolving the uses of one plan version, from either end | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/contract_questions.rs` | what one task's contract promises within its Frozen version | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/task_context.rs` | snapshot task context assembly | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/live_versions.rs` | reading live versions in one snapshot | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/standing.rs` | drafts, live versions and task titles read over every project at once | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/phases.rs` | ordered phase contracts | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/phase_refs.rs` | exact phase target resolution | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/phase_projection.rs` | pinned foreign-phase previews | `crates/core-plans/contract.yaml` |
| `crates/core-plans/src/store/design_targets.rs` | task pin evidence for project design | `crates/core-plans/contract.yaml` |
| `crates/core-turns/src/design_targets.rs` | design eligibility per conversation origin | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/project_conversation.rs` | project conversation creation | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/design_brief.rs` | what a designer's session is told | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/design_publication.rs` | design task revalidation at mockup publication | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/design_selection.rs` | person-confirmed design scope changes | `crates/core-turns/contract.yaml` |
| `crates/codebase/src/source.rs` | Read bounded UTF-8 source through the current inventory | `crates/codebase/contract.yaml` |
| `crates/core-turns/src/design_context.rs` | Project selected Screen requirements for a designer | `crates/core-turns/contract.yaml` |
| `crates/core-turns/src/design_handoff.rs` | Deliver approved revisions to a chosen Planner | `crates/core-turns/contract.yaml` |
