# Frontend code map

**Read this before writing code in `web/`.** It answers one question: *where does my
new code go?* It names the one job each source file under `web/src` holds, and the
invariants no change may break. Each feature folder's `contract.yaml` sits next to
its code and follows [`docs/codebase/contracts/TEMPLATE.yaml`](../../codebase/contracts/TEMPLATE.yaml):
what must stay true of that folder. Correct a row when a change makes it wrong. Paths in "What each file owns" are relative
to the repository root; paths in "Architecture modules" are relative to `web/src`.

The static `web/index.html` startup region shows an accessible, unanimated skeleton
until React mounts; it requires no JavaScript, API access or additional asset download.

## Architecture Invariants

What the code keeps true. Each one was checked by reading the code that enforces it.

- Production files outside `web/src/desktop/` ask for native capabilities; the architecture
  checker refuses their `isDesktop` imports, re-exports or calls, including relative paths
  through aliased barrels. Platform detection stays in `desktop/`.
- Feature HTTP calls go through `web/src/api/`. `transport/index.ts` is the only file that
  calls `fetch` and the only one that creates the `openapi-fetch` client; every other
  API domain module uses this shared client.
- `web/src/api/schema.d.ts` is generated from the daemon's `api/openapi.json` by
  `npm run gen:api`. It is committed, its header says not to edit it, and CI fails
  on any difference after regeneration. A protocol change is made in the daemon and
  regenerated, never patched here.
- The event stream is read only through `web/src/stream/`. Only that folder opens an
  `EventSource`; the features bind to it through its hooks (`use-thread-stream.ts`,
  `use-project-events.ts`), so the replay-then-live rules live in one place.
- `web/src/components/ui/` holds shadcn/ui primitives that know nothing of Shadows.
  Nothing in it imports from `app/`, `api/`, or `stream/`.
- `web/src/api/` and `web/src/stream/` import nothing from `web/src/app/`. Data flows
  up from them into the features, never back down.
- Test-only code never reaches the product. `web/src/test/` holds the harness and doubles;
  tests and test-support files import them. The architecture check rejects production reachability.
- Feature folders reach shared code by path (`@/api/…`, `@/components/ui/…`); the
  shared pieces at the root of `web/src/app/` (`error-line.tsx`, `copy-button.tsx`,
  `daemon-status.tsx`) are imported by the feature folders that need them.

> **OPEN — two behaviours not decided** (from the web architecture plan, at
> `f1459dcc`, section 8). (1) Queued-message focus: sending clears the focus chip,
> queueing does not; the intended behaviour is unclear. (2) Cross-tab sync:
> open-project state is a per-tab snapshot and does not merge other tabs' changes.
> **Closes when** Mohammed decides each; neither blocks current work.

## Architecture modules

The architecture test reads this table as its only ownership/dependency graph.
Paths are relative to `web/src`. `/**` covers a subtree; `/*` covers direct
children. Exact selectors take precedence over folder selectors so named test
infrastructure retains its owner. Each source has exactly one most-specific
owner. Entries are public import surfaces, including type imports and reexports.
Missing entries are exact baseline items until their migration task creates them.
`-` in Contract identifies a current module without a colocated contract; this
check does not invent contracts for those modules. Existing contracts must parse
as YAML and identify their mapped source folder.

The table maps today's folders onto the plan's section 6: `shared` covers the
root feedback/policy files; `navigation` owns the settings actions, and feedback
remains a target path. `api/*` exposes domain entries while keeping `api/transport/` private. `workflows` has its own row because its directory owns workflow presentation. These migration
boundaries do not exempt their sources from the other architecture rules.

| Owner | Sources | Entry | Contract | Allowed dependencies |
|---|---|---|---|---|
| `composition` | `main.tsx, app-root.tsx, router.tsx, env.d.ts, app/shell/, app/home/, app/page-pending.tsx, app/version-gate.tsx, app/version-gate.test.tsx` | `main.tsx, app-root.tsx, router.tsx, app/shell/, app/home/, app/page-pending.tsx, app/version-gate.tsx` | `-` | `api, stream, desktop, ui, shared, agents, agreements, conversation, design, galaxy, project-state, desktop-ui, groups, new-project, project-settings, settings, sidebar, workflows, tasks, navigation, extensions` |
| `galaxy` | `app/galaxy/**` | `app/galaxy/galaxy-page.tsx` | `app/galaxy/contract.yaml` | `api, ui, shared, design, workflows` |
| `extensions` | `app/extensions/**` | `app/extensions/extensions-page.tsx, app/extensions/add-ons-page.tsx` | `app/extensions/contract.yaml` | `api, ui, shared, navigation` |
| `environment` | `app/environment/**` | `app/environment/index.ts` | `-` | `api, stream, ui, shared` |
| `intake` | `app/intake/**` | `app/intake/intake-page.tsx, app/intake/status.tsx, app/intake/places.tsx, app/intake/words.ts` | `-` | `api, ui, shared, home, panels, project, structures` |
| `terminal` | `app/terminal/**` | `app/terminal/index.ts` | `-` | `api, ui, shared` |
| `live` | `app/live/**` | `app/live/index.ts` | `app/live/contract.yaml` | `api, ui, shared, desktop, stream, navigation, voice` |
| `voice` | `app/voice/**` | `app/voice/index.ts` | `app/voice/contract.yaml` | `api, ui, desktop, navigation` |
| `quote` | `app/quote/**` | `app/quote/index.ts` | `app/quote/contract.yaml` | `api, ui, voice, shared` |
| `navigation` | `app/navigation/**` | `app/navigation/index.ts` | `app/navigation/contract.yaml` | `-` |
| `api` | `api/**` | `api/*` | `api/contract.yaml` | `-` |
| `stream` | `stream/**` | `stream/index.ts` | `stream/contract.yaml` | `api` |
| `desktop` | `desktop/**` | `desktop/index.ts, desktop/startup.ts` | `desktop/contract.yaml` | `api` |
| `ui` | `components/ui/**` | `components/ui/*` | `-` | `-` |
| `shared` | `app/ago.ts, app/error-line.tsx, app/unsent.ts, app/request-wait.tsx, app/copy-button.tsx, app/daemon-status.tsx, app/daemon-status.test.tsx, app/confirm-panel.tsx, app/check-row.tsx, app/element-content.tsx, app/saving-switch.tsx, app/spent-line.tsx, app/spent-line.test.tsx, app/mockup-browser.tsx, app/mockup-inline.ts, app/mockup-inline.test.ts, app/design-handoff.tsx, app/role-icon.tsx, app/activity-geometry.ts, app/activity-motion.ts, app/activity-motion.test.ts, app/activity-mark.tsx, app/activity-mark.test.tsx, app/activity-presence.ts, app/activity-presence.test.tsx, app/request-wait.test.tsx` | `app/ago.ts, app/error-line.tsx, app/request-wait.tsx, app/copy-button.tsx, app/daemon-status.tsx, app/confirm-panel.tsx, app/check-row.tsx, app/element-content.tsx, app/saving-switch.tsx, app/spent-line.tsx, app/mockup-browser.tsx, app/design-handoff.tsx, app/role-icon.tsx, app/activity-mark.tsx, app/activity-motion.ts, app/activity-presence.ts` | `-` | `api, stream, ui` |
| `agents` | `app/agents/**` | `app/agents/index.ts, app/agents/home.tsx` | `app/agents/contract.yaml` | `api, ui, shared, desktop, navigation` |
| `agreements` | `app/agreements/**` | `app/agreements/index.ts, app/agreements/agreements-page.tsx` | `app/agreements/contract.yaml` | `api, ui, shared` |
| `conversation` | `app/conversation/**` | `app/conversation/index.ts, app/conversation/conversation.tsx, app/conversation/draft.tsx` | `app/conversation/contract.yaml` | `api, ui, shared, desktop, stream, design, workflows, desktop-ui, navigation, voice, live, quote` |
| `design` | `app/design/**` | `app/design/index.ts, app/design/workspace-page.tsx, app/design/waiting-page.tsx` | `app/design/contract.yaml` | `api, stream, ui, shared, workflows` |
| `project-state` | `app/project-state/**` | `app/project-state/state-page.tsx` | `app/project-state/contract.yaml` | `api, ui, shared, workflows` |
| `desktop-ui` | `app/desktop/**` | `app/desktop/index.ts, app/desktop/startup.ts, app/desktop/activity.tsx` | `app/desktop/contract.yaml` | `api, ui, shared, desktop, agents` |
| `structures` | `app/structures/**` | `app/structures/library-page.tsx, app/structures/structure-page.tsx, app/structures/project-structure.tsx, app/structures/proposal-card.tsx, app/structures/exception-request.tsx` | `-` | `api, ui, shared, conversation, home, workflows` |
| `new-project` | `app/new-project/**` | `app/new-project/index.ts` | `app/new-project/contract.yaml` | `api, ui, shared` |
| `project-settings` | `app/project-settings/**` | `app/project-settings/index.ts, app/project-settings/project-settings.tsx` | `app/project-settings/contract.yaml` | `api, ui, shared, navigation` |
| `settings` | `app/settings/**` | `app/settings/index.ts` | `app/settings/contract.yaml` | `api, ui, shared, desktop, agents, desktop-ui, navigation, voice, live` |
| `sidebar` | `app/sidebar/**` | `app/sidebar/index.ts` | `app/sidebar/contract.yaml` | `api, ui, shared, desktop, stream, agents, groups, new-project, workflows, navigation, desktop-ui` |
| `groups` | `app/groups/**` | `app/groups/index.ts, app/groups/group-page.tsx` | `app/groups/contract.yaml` | `api, ui, shared, stream, agents, conversation, voice, quote` |
| `workflows` | `app/workflows/**` | `app/workflows/index.ts, app/workflows/plan-state.ts, app/workflows/plan-page.tsx, app/workflows/plan-map.tsx, app/workflows/flow-theme.ts` | `app/workflows/contract.yaml` | `api, ui, shared, stream, agreements` |
| `tasks` | `app/tasks/**` | `app/tasks/task-page.tsx` | `app/tasks/contract.yaml` | `api, ui, shared, stream, conversation` |
| `test-support` | `test/**` | `test/**` | `-` | `composition, api, stream, desktop, ui, shared` |

The two `startup.ts` entries expose only pre-readiness dependencies; their static
import graphs, and `main.tsx`'s, cannot reach `api/transport/index.ts`. Route modules listed
beside an `index.ts` remain separate lazy imports declared by that entry.
`app/workflows/plan-state.ts` is a second workflows entry so the sidebar's plan
labels do not statically pull the plan graph into the shell's chunk.

Named exemption **test fixture imports**: a `*.test.ts` / `*.test.tsx` source
may import `test-support` entries for fixtures. Test support may import its own
fixtures. This exempts only that edge from public-entry/dependency checks; tests
retain all other rules. Production runtime reachability from `main.tsx` to any
test or named test-support source always fails.

## Contracts

Each folder below carries a `contract.yaml` next to its code, written to the template
above.

- `web/src/desktop`
- `web/src/app/desktop`
- `web/src/api`
- `web/src/stream`
- `web/src/app/agreements`
- `web/src/app/conversation`
- `web/src/app/design`
- `web/src/app/project-state`
- `web/src/app/new-project`
- `web/src/app/project-settings`
- `web/src/app/navigation`
- `web/src/app/extensions`
- `web/src/app/settings`
- `web/src/app/agents`
- `web/src/app/sidebar`
- `web/src/app/workflows`

## What each file owns

One row per source file under `web/src`, in folder order. The job is stated without
"and": a conjunction means the file has quietly taken a second responsibility. The
reference file is the one to copy when adding something similar; for a feature folder
it is that folder's `contract.yaml`.

| File | Its one job | Reference file |
|---|---|---|
| `web/src/desktop/companion-send.ts` | Independent companion send targeting | `web/src/desktop/contract.yaml` |
| `web/src/desktop/presence.ts` | Companion binding bridge | `web/src/desktop/contract.yaml` |
| `web/src/desktop/navigation.ts` | Closed native navigation delivery | `web/src/desktop/contract.yaml` |
| `web/src/app/desktop/companion-settings.tsx` | Companion binding controls | `web/src/app/desktop/contract.yaml` |
| `web/src/desktop/auth.ts` | Account invocation wrappers | `web/src/desktop/contract.yaml` |
| `web/src/desktop/activity-api.ts` | Sidecar invocation wrappers | `web/src/desktop/contract.yaml` |
| `web/src/app/desktop/companion-controls.tsx` | Character visibility controls | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/activity.tsx` | Local activity page | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/session-card.tsx` | One session of the Local activity page: state, identity, last step, last words | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/session-order.ts` | The order sessions stand in | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/plain-words.ts` | An agent's Markdown as plain text | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/activity-parts.tsx` | Pieces the page's two sections share | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/use-activity.ts` | Visible activity polling | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/sessions-panel.tsx` | Local session presentation | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/approvals-panel.tsx` | Preview-bound person approvals | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/rule-preview.ts` | Rule preview identity | `web/src/app/desktop/contract.yaml` |
| `web/src/api/daemon-origin.ts` | One-time verified native origin | `web/src/api/contract.yaml` |
| `web/src/app-root.tsx` | Shared dashboard mounting, owns the app's one QueryClient | `web/src/desktop/contract.yaml` |
| `web/src/app/desktop/connection-settings.tsx` | Local Core connection form | `web/src/app/desktop/contract.yaml` |
| `web/src/desktop/runtime.ts` | Readiness ordering | `web/src/desktop/contract.yaml` |
| `web/src/desktop/capabilities.ts` | Read native feature availability at call time | `web/src/desktop/contract.yaml` |
| `web/src/desktop/native.ts` | Desktop invocation wrappers | `web/src/desktop/contract.yaml` |
| `web/src/app/desktop/index.ts` | Exposes native connection presentation | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/startup.ts` | Expose connection controls before API initialization | `web/src/app/desktop/contract.yaml` |
| `web/src/desktop/bootstrap.tsx` | Native startup gate with injected connection UI | `web/src/desktop/contract.yaml` |
| `web/src/desktop/bootstrap.test.tsx` | Readiness ordering fixtures | `web/src/desktop/contract.yaml` |
| `web/src/api/aylul-profiles.ts` | AYLUL configuration server state: providers, agents, keys, variables, agent threads | `web/src/api/contract.yaml` |
| `web/src/api/groups.ts` | AYLUL group server state | `web/src/api/contract.yaml` |
| `web/src/api/groups.test.ts` | Group HTTP request checks | `web/src/api/contract.yaml` |
| `web/src/api/command-id.ts` | Idempotency key reused on each retry of a send | `web/src/api/contract.yaml` |
| `web/src/api/conversation-roles.ts` | Project role catalog reads | `web/src/api/contract.yaml` |
| `web/src/api/project-state.ts` | ProjectState server state | `web/src/api/contract.yaml` |
| `web/src/api/project-state.test.ts` | ProjectState request checks | `web/src/api/contract.yaml` |
| `web/src/api/code-record.ts` | Where a topic is, as CodeRecord answers it | `web/src/api/contract.yaml` |
| `web/src/api/code-record.test.ts` | code_where request checks | `web/src/api/contract.yaml` |
| `web/src/api/design.ts` | Project design server state | `web/src/api/contract.yaml` |
| `web/src/api/design.test.ts` | Waiting queue API contract tests | `web/src/api/contract.yaml` |
| `web/src/api/planning-context.ts` | Planning context API | `web/src/api/contract.yaml` |
| `web/src/api/planning-context.test.ts` | Planning context API checks | `web/src/api/contract.yaml` |
| `web/src/api/transport/deadline.ts` | Match URL paths to request budgets | `web/src/api/contract.yaml` |
| `web/src/api/transport/deadlines.generated.ts` | Generated operation budgets | `web/src/api/contract.yaml` |
| `web/src/api/transport/deadline.test.ts` | Deadline coverage tests | `web/src/api/contract.yaml` |
| `web/src/api/error.test.ts` | Read retry tests | `web/src/api/contract.yaml` |
| `web/src/api/protocols.generated.ts` | Generated protocol versions | `web/src/api/contract.yaml` |
| `web/src/api/version.ts` | Service compatibility queries | `web/src/api/contract.yaml` |
| `web/src/api/version.test.ts` | Service compatibility checks | `web/src/api/contract.yaml` |
| `web/src/api/streams.ts` | Subscription control transport | `web/src/api/contract.yaml` |
| `web/src/api/streams.test.ts` | Control wire checks | `web/src/api/contract.yaml` |
| `web/src/stream/multiplex-source.ts` | Choose the shared or the tab's own connection | `web/src/stream/contract.yaml` |
| `web/src/stream/shared-connection.ts` | Read one multiplexed stream for a worker or a tab | `web/src/stream/contract.yaml` |
| `web/src/stream/shared-connection.worker.ts` | Route one connection's frames to each tab's port | `web/src/stream/contract.yaml` |
| `web/src/stream/shared-connection.test.ts` | Check the shared connection through real ports | `web/src/stream/contract.yaml` |
| `web/src/stream/multiplex-source.test.ts` | Connection lifecycle checks | `web/src/stream/contract.yaml` |
| `web/src/api/transport/index.ts` | Shared generated HTTP transport | `web/src/api/contract.yaml` |
| `web/src/api/error.ts` | Public daemon failure types | `web/src/api/contract.yaml` |
| `web/src/api/agreements.ts` | Agreement server state | `web/src/api/contract.yaml` |
| `web/src/api/code.ts` | The code service's web calls | `web/src/api/contract.yaml` |
| `web/src/api/directories.ts` | Filesystem directory server state | `web/src/api/contract.yaml` |
| `web/src/api/harnesses.ts` | Harness capabilities server state | `web/src/api/contract.yaml` |
| `web/src/api/native-extensions.ts` | Native marketplace catalog queries | `web/src/api/contract.yaml` |
| `web/src/api/native-changes.ts` | Provider change requests | `web/src/api/contract.yaml` |
| `web/src/api/native-access.ts` | Project native access requests | `web/src/api/contract.yaml` |
| `web/src/api/native-activity.ts` | Native activity query identity | `web/src/api/contract.yaml` |
| `web/src/api/projects.ts` | Project server state | `web/src/api/contract.yaml` |
| `web/src/api/mockups.ts` | Mockup revision server state | `web/src/api/contract.yaml` |
| `web/src/api/external-connections.ts` | External connection server state | `web/src/api/contract.yaml` |
| `web/src/api/sessions.ts` | Harness session server state | `web/src/api/contract.yaml` |
| `web/src/api/threads.ts` | Thread server state | `web/src/api/contract.yaml` |
| `web/src/api/entry-pages.ts` | Read one window or one entry of a thread | `web/src/api/contract.yaml` |
| `web/src/api/entry-pages.test.ts` | Check the page request shape | `web/src/api/contract.yaml` |
| `web/src/api/entry-history.ts` | One merged range of a thread's entries | `web/src/api/contract.yaml` |
| `web/src/api/entry-history.test.ts` | Check the merged range under races | `web/src/api/contract.yaml` |
| `web/src/app/project-state/design-handoff.test.tsx` | Check approved handoff retry behavior | `web/src/app/project-state/contract.yaml` |
| `web/src/app/design-handoff.tsx` | Deliver one approved design revision to a Planner | `web/src/app/project-state/contract.yaml` |
| `web/src/app/conversation/design-scope.ts` | Manage designer scope write state | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/design-target-suggestion.test.tsx` | Check suggestion resolution after reload | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/design-target-suggestion.tsx` | Display an explicit target proposal decision | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/design-targets.tsx` | Review or replace designer save targets | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/design-targets.test.tsx` | Check editable design scope | `web/src/app/conversation/contract.yaml` |
| `web/src/api/design-targets.ts` | Authoritative Screen selection queries | `web/src/api/contract.yaml` |
| `web/src/app/conversation/role-picker.tsx` | Pick one available role for the draft CLI | `web/src/app/conversation/contract.yaml` |
| `web/src/api/workflows.ts` | Workflow server state | `web/src/api/contract.yaml` |
| `web/src/api/runs.ts` | A task's runs server state | `web/src/api/contract.yaml` |
| `web/src/api/saved-answer.ts` | A mutation's answer written to the cache over any earlier read | `web/src/api/contract.yaml` |
| `web/src/api/schema.d.ts` | Types generated from the daemon's OpenAPI document | `web/src/api/contract.yaml` |
| `web/src/app/agents/agent-env.tsx` | One agent's environment variables, values write-only | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/agent-settings.tsx` | Agent editing form | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/agent-form.test.tsx` | Agent identity form checks | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/delete-zone.tsx` | Danger zone confirming the deletion of a provider or agent | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/form-field.tsx` | Labelled controls drawn for the AYLUL forms | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/home.tsx` | Main pane of the AYLUL workspace when no conversation is open | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/provider-form.tsx` | Form for one provider, its key write-only | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/provider-presets.ts` | Provider preset grouping | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/provider-picker.tsx` | Searchable provider choice | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/provider-models.tsx` | Provider model selection | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/character-colors.ts` | Shared character colour lookup | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/color-swatches.tsx` | Character colour controls | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/outfits.ts` | Studio outfit preview lookup | `web/src/app/agents/contract.yaml` |
| `web/src/api/extensions.test.ts` | MCP library transport checks | `web/src/api/contract.yaml` |
| `web/src/api/questions.ts` | The person's answer to the Planner's question | `web/src/api/contract.yaml` |
| `web/src/api/questions.test.ts` | Question transport checks | `web/src/api/contract.yaml` |
| `web/src/api/permissions.ts` | Waiting permission transport | `web/src/api/contract.yaml` |
| `web/src/api/permissions.test.ts` | Permission transport checks | `web/src/api/contract.yaml` |
| `web/src/app/conversation/background-tasks.tsx` | Background task side panel | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/background-tasks.test.tsx` | Background task interaction test | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/person-question-card.tsx` | The Planner's question as buttons, then the choice | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/person-question-card.test.tsx` | Question card checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-visual.ts` | Which NYLRA state the conversation shows, from its facts | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-visual.test.ts` | NYLRA state precedence checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-activity-visual.ts` | The open conversation's live NYLRA state | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-card.tsx` | Permission request interaction | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-answer.tsx` | Shared permission option submission | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-answer.test.tsx` | Shared permission option submission checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/composer-surface.tsx` | Shared composer chrome | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-card.test.tsx` | Permission request interaction checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/agents/outfit-picker.tsx` | Outfit selection controls | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/outfit-picker.test.tsx` | Outfit selection checks | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/provider-test.ts` | Provider test outcome messages | `web/src/app/agents/contract.yaml` |
| `web/src/app/agreements/agreement-document.ts` | Reads OpenAPI object fields for the editor | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/agreement-editor.tsx` | Editor for one agreement version | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/agreements-page.tsx` | Page listing agreement identities with versions | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/binding-editor.tsx` | Binds a task to an exact Agreed contract | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/names.tsx` | Display names for a part id or a version writer | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/operations-editor.tsx` | Structured editor for an agreement's operations | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/party-picker.tsx` | Picks participant identities from a nested tree | `web/src/app/agreements/contract.yaml` |
| `web/src/app/agreements/index.ts` | Expose app/agreements public capabilities | `web/src/app/agreements/contract.yaml` |
| `web/src/app/design/approved-by.tsx` | Attribution line linking to the approving conversation | `web/src/app/design/contract.yaml` |
| `web/src/app/conversation/bidi.ts` | Text direction for each block of a reply | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/carried-send.ts` | Store the failed first-send handoff | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/cli-picker.tsx` | Chooses the CLI a conversation runs on, showing Core's reason for an unavailable one | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/composer-bar.tsx` | Flat row of composer menus under the message box | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/composer.tsx` | Compose the message writing surface | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/context-ring.tsx` | Shows the context-usage summary in a ring popover | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/conversation.tsx` | Open conversation pane, assembled from its parts | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/conversation-header.tsx` | Compact header with persisted role identity | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/deleted-conversation.tsx` | Readable history of a removed conversation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/draft.tsx` | Render the draft conversation routes | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/draft-session.ts` | Offer choices before a draft session exists | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/first-send.ts` | Orchestrate the draft's first send | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/upload-images.ts` | Upload selected images with replayable commands | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/entry.tsx` | Renders one durable thread entry by its kind | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/focus-chip.tsx` | Chip naming the task a turn points at | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/map-proposal-card.tsx` | Card for an immutable map proposal, with approval state | `web/src/app/design/contract.yaml` |
| `web/src/app/conversation/message-actions.tsx` | Hover actions under one message: copy, fork | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-rows.ts` | Groups tool calls into rows, joins live calls, picks the current task list | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-text.ts` | Words a tool group with its steps | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/tool-group.tsx` | A run of tool calls drawn as one line of framed rows | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/tool-diff.tsx` | An edit's hunks drawn with line numbers | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/conflict-notice.tsx` | An executor's contract conflict copied into its notice, linked to the attempt's Report | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/notice-item.tsx` | A notice from an executor or Shadows drawn as an activity item | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/turn-blocks.ts` | Groups a turn's activity rows into boxes, split at the Planner's text | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/turn-box.tsx` | One run of a turn's activity as a collapsible box | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/todo-card.tsx` | The agent's task list drawn as a checklist | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/agent-board.tsx` | Agent Mode's board: prompt, steps, task list, subagents, context | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/agent-console.tsx` | The board's console, one tab per kind of step | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/messages.tsx` | Ordered durable entries, then the running turn's text | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/operational-label.ts` | Maps a harness meta label to a person's line | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/plan-card.tsx` | Plan version shown as a card in the conversation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/stop-executor.tsx` | Executor stop confirmation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/executor-run.tsx` | Read-only executor thread | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/highlight.ts` | Colours a reply's code blocks, as Streamdown's code highlighter | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply-text.tsx` | Renders the Planner's markdown in the reply voice | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply.ts` | Transient streamed reply text with its lifetime | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/soft-breaks.ts` | A reply's single newlines as line breaks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/proposal-approval.tsx` | Render proposal status, attribution, approval control, errors | `web/src/app/design/contract.yaml` |
| `web/src/app/design/roadmap-proposal-card.tsx` | Card for an immutable roadmap proposal, with approval state | `web/src/app/design/contract.yaml` |
| `web/src/app/conversation/session-commands.ts` | Reads the /model, /effort commands as picker choices | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/slash-filter.ts` | Decides which / menu entries a composer text lists | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/slash-menu.tsx` | Draws the / menu beside the composer | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/stage-chip.tsx` | Project stage as one line in the header | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/context-mark.tsx` | Turn context acknowledgement control | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/context-record-panel.tsx` | Carried context inspection panel | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/context-record-panel.test.tsx` | Turn context inspection checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/anchor-chip.tsx` | Planner anchor controls | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/anchor-picker.tsx` | Anchor selection in the design hierarchy | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/anchor-chip.test.tsx` | Planner anchor interaction checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/status-badge.tsx` | Badge for the latest turn's status | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/stream-banner.tsx` | Says the stream is not live, offering reconnect | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/subagent-card.tsx` | Card for one subagent in the conversation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/subagent-panel.tsx` | Panel showing what one subagent did | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/subagent-text.ts` | Formats a subagent's figures for display | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/recheck-notice.tsx` | Shadows' recheck card: done tasks whose checks no longer pass | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/tool-text.ts` | Reads a tool call as one line for the conversation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/turn-settings.ts` | Model, mode, effort the next turn runs with | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/turn-state.ts` | What the client knows of a thread's turn state | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/usage.ts` | Turns harness-reported context figures into readable figures | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-commands.ts` | Keeps each thread's slash-command list in the cache | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/jump-to-latest.tsx` | Offer the way back to the live end | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/jump-to-latest.test.tsx` | Check the way back's states | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/transcript-items.ts` | List the transcript's measured items | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/transcript-items.test.ts` | Check how items are listed | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/transcript-window.tsx` | Mount the items near the viewport | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/transcript-window.test.tsx` | Check the window's mounted rows over a faked layout | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-message-follow.ts` | Choose the transcript's scroll position | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-message-follow.test.tsx` | Check the scroll position over a faked layout | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-entry-history.ts` | Read the open thread's transcript range | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-entry-history.test.tsx` | Check the transcript range's moves | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-conversation.ts` | Binds an open conversation to its stream, entries, turns | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-images.ts` | Own selected image uploads | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/pending-images.tsx` | Present selected image previews | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/image-zoom.tsx` | Opens one conversation image large in a dialog | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-session-settings.ts` | Own session-setting changes | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/spoken-words.tsx` | Words said on a call | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/failure-note.tsx` | Why the latest turn failed | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-send.ts` | Deliver the composed message | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-stop.ts` | Stop the running turn | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-session.ts` | Harness session state the conversation screen reads | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/use-proposal-approval.ts` | Own the proposal approval lifecycle | `web/src/app/design/contract.yaml` |
| `web/src/app/conversation/decision-proposal-card.tsx` | Card for a proposed decision, with Accept | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/vision-proposal-card.tsx` | Card for a vision proposal, with approval state | `web/src/app/design/contract.yaml` |
| `web/src/app/design/waiting-link.tsx` | Waiting queue shortcut by proposal kind | `web/src/app/design/contract.yaml` |
| `web/src/app/design/waiting-link.test.tsx` | Waiting queue shortcut tests | `web/src/app/design/contract.yaml` |
| `web/src/app/conversation/waiting-messages.tsx` | Queued messages waiting to be sent or removed | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/index.ts` | Declare lazy route surfaces | `web/src/app/conversation/contract.yaml` |
| `web/src/app/copy-button.tsx` | Button that copies a text to the clipboard | `web/src/app/error-line.tsx` |
| `web/src/app/daemon-status.tsx` | Shows whether the daemon answers, with the reason | `web/src/app/error-line.tsx` |
| `web/src/app/design/map-part-details.tsx` | Read-only details of one map part | `web/src/app/design/contract.yaml` |
| `web/src/app/design/outcome-editor.tsx` | Editor for one outcome, keeping unsaved input | `web/src/app/design/contract.yaml` |
| `web/src/app/design/part-editor.tsx` | Editor for one part, keeping unsaved input | `web/src/app/design/contract.yaml` |
| `web/src/app/design/part-references.tsx` | Picks the existing parts an outcome refers to | `web/src/app/design/contract.yaml` |
| `web/src/app/design/part-drawer.tsx` | The part form in a side drawer | `web/src/app/design/contract.yaml` |
| `web/src/app/design/map-notices.tsx` | What about the map waits for the person | `web/src/app/design/contract.yaml` |
| `web/src/app/design/use-map-approved.ts` | Whether a first map was accepted | `web/src/app/design/contract.yaml` |
| `web/src/app/design/roadmap-view.tsx` | Navigator for outcomes, without derived completion | `web/src/app/design/contract.yaml` |
| `web/src/app/design/standards-view.tsx` | Standards page: read-only base, editable additions | `web/src/app/design/contract.yaml` |
| `web/src/app/design/use-design-editor.ts` | Save lifecycle shared by the design editors | `web/src/app/design/contract.yaml` |
| `web/src/app/design/use-outcome-pages.ts` | Outcome hierarchy pages from the daemon | `web/src/app/design/contract.yaml` |
| `web/src/app/design/vision-editor.tsx` | Vision as five item lists, edited one item at a time | `web/src/app/design/contract.yaml` |
| `web/src/app/design/vision-fields.ts` | Display names of the vision fields | `web/src/app/design/contract.yaml` |
| `web/src/app/design/workspace-page.tsx` | Design workspace page, opening on Vision | `web/src/app/design/contract.yaml` |
| `web/src/app/design/waiting-page.tsx` | Project waiting queue navigation | `web/src/app/design/contract.yaml` |
| `web/src/app/design/waiting-page.test.tsx` | Project waiting queue behavior tests | `web/src/app/design/contract.yaml` |
| `web/src/app/design/answered-list.tsx` | Answered proposal history | `web/src/app/design/contract.yaml` |
| `web/src/app/design/answered-list.test.tsx` | Answered proposal history tests | `web/src/app/design/contract.yaml` |
| `web/src/app/design/proposed-by.tsx` | Who proposed a waiting item, linked to its card | `web/src/app/design/contract.yaml` |
| `web/src/app/design/waiting-card.tsx` | Current waiting proposal presentation | `web/src/app/design/contract.yaml` |
| `web/src/app/design/waiting-item.ts` | Waiting proposal display identity | `web/src/app/design/contract.yaml` |
| `web/src/app/design/decision-card.tsx` | Decision revision content | `web/src/app/design/contract.yaml` |
| `web/src/app/design/workspace-plans.tsx` | Project plan list, with its archive filter | `web/src/app/design/contract.yaml` |
| `web/src/app/project-state/state-page.tsx` | Project state page with its section tabs | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/state-badge.tsx` | One build state drawn as icon plus label | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/state-view.tsx` | Core's project state shown read only | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/state-view.test.tsx` | State view checks over the fake daemon | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/diagram-layout.ts` | Dagre placement of tables or screens | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/diagram-layout.test.ts` | Layout checks | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/element-canvas.tsx` | React Flow canvas of elements | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/element-panel.tsx` | One opened table or screen | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/tables-view.tsx` | Tables as diagram, list or opened table | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/tables-view.test.tsx` | Tables view checks over the fake daemon | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/elements-view.tsx` | Tables or screens drawn as diagram plus list | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/screens-view.tsx` | Screens as flow, list or opened screen | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/screens-view.test.tsx` | Screens view checks over the fake daemon | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/where-view.tsx` | Core's answer for where a topic is | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/where-view.test.tsx` | Where view checks over the fake daemon | `web/src/app/project-state/contract.yaml` |
| `web/src/app/design/index.ts` | Expose app/design public capabilities | `web/src/app/design/contract.yaml` |
| `web/src/app/request-wait.tsx` | Delayed pending feedback | `web/src/app/error-line.tsx` |
| `web/src/app/request-wait.test.tsx` | Pending timer tests | `web/src/app/error-line.tsx` |
| `web/src/app/unsent.ts` | A conversation's unsent message, kept on this computer | `web/src/app/copy-button.tsx` |
| `web/src/app/error-line.tsx` | Inline line saying why a daemon call failed | `web/src/app/copy-button.tsx` |
| `web/src/app/mockup-browser.tsx` | Saved mockup revision browser | `web/src/api/contract.yaml` |
| `web/src/app/mockup-inline.ts` | A design page with its files written in, for a browser that drops its frame's requests | `web/src/api/contract.yaml` |
| `web/src/app/role-icon.tsx` | Local project role artwork | `web/src/api/contract.yaml` |
| `web/src/app/role-icon.test.tsx` | Role artwork fallback checks | `web/src/app/role-icon.tsx` |
| `web/src/app/activity-geometry.ts` | NYLRA piece outlines as normalized coordinates | `web/src/app/activity-mark.tsx` |
| `web/src/app/activity-motion.ts` | NYLRA's motion over time: pose per progress, played by one frame clock | `web/src/app/activity-mark.tsx` |
| `web/src/app/activity-motion.test.ts` | Pose sampling checks, clock included | `web/src/app/activity-motion.ts` |
| `web/src/app/activity-mark.tsx` | NYLRA activity mark drawn as inline SVG | `web/src/api/contract.yaml` |
| `web/src/app/activity-presence.ts` | Carries the open conversation's activity to its sidebar row | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/activity-presence.test.tsx` | Activity bridge checks, cleanup included | `web/src/app/activity-presence.ts` |
| `web/src/app/activity-mark.test.tsx` | Mark rendering checks across motion modes | `web/src/app/activity-mark.tsx` |
| `web/src/app/tasks/mockup-references.tsx` | Pinned mockup links | `web/src/app/tasks/contract.yaml` |
| `web/src/app/check-row.tsx` | One check's result row | `web/src/app/tasks/contract.yaml` |
| `web/src/app/spent-line.tsx` | Measured executor usage for an attempt or plan | `web/src/app/tasks/contract.yaml` |
| `web/src/app/spent-line.test.tsx` | Formatting of recorded usage | `web/src/app/tasks/contract.yaml` |
| `web/src/app/element-content.tsx` | One table or screen revision shown as text | `web/src/app/element-content.tsx` |
| `web/src/app/confirm-panel.tsx` | Confirmation presentation with non-submitting action buttons | `web/src/app/error-line.tsx` |
| `web/src/app/saving-switch.tsx` | One switch saving each change at once | `web/src/app/error-line.tsx` |
| `web/src/app/new-project/folder-browser.tsx` | Browses one daemon directory to pick a folder | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/folder-state.ts` | Current folder of the new-project browser | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/new-folder.tsx` | Creates a named folder in the shown directory | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/new-project-dialog.tsx` | Dialog that creates a project from its fields | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/new-project-provider.tsx` | Owns whether the New project dialog is open | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/open-new-project.ts` | Opens the New project dialog from any door | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/slug.ts` | Derives a project's slug from its name | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/index.ts` | Expose app/new-project public capabilities | `web/src/app/new-project/contract.yaml` |
| `web/src/app/version-gate.tsx` | Service compatibility before router mount | `web/src/api/contract.yaml` |
| `web/src/app/version-gate.test.tsx` | Service startup checks | `web/src/app/version-gate.tsx` |
| `web/src/app/page-pending.tsx` | Pane shown while a lazy page loads | `web/src/app/home/` |
| `web/src/app/project-settings/agent-settings.tsx` | Settings of the agent picked in the page | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/agent-extensions.tsx` | Plugin grants with per-skill switches for one role | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/settings-drafts.tsx` | Unsaved instructions by project role | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/draft-provider.tsx` | Shell lifetime for instruction drafts | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/extensions/marketplace-return.test.tsx` | Agent destination checks | `web/src/app/extensions/contract.yaml` |
| `web/src/app/project-settings/settings-nav.tsx` | Section buttons of project settings | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/code-index.tsx` | The projects this one reads code from | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/instructions-editor.tsx` | Editor for role-specific project instructions | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/agent-setup.tsx` | Claude designer agent consent | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/designer-settings.tsx` | Codex designer configuration | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/conversation/design-session-card.tsx` | linked design conversation cards | `web/src/app/conversation/contract.yaml` |
| `web/src/app/project-settings/planner-switches.tsx` | Switches for what the Planner may use | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/project-modes.tsx` | Checklist of the project's allowed modes | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/project-settings.tsx` | Project settings page, assembled from its sections | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/remove-project.tsx` | Danger-zone control that removes the project | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/when.ts` | Formats a stored time for the settings page | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/index.ts` | Declare lazy route surfaces | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/settings/settings-dialog.tsx` | URL-selected settings dialog | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections.ts` | Settings section availability | `web/src/app/settings/contract.yaml` |
| `web/src/app/navigation/index.ts` | Settings URL navigation hooks | `web/src/app/navigation/contract.yaml` |
| `web/src/app/settings/sections/general.tsx` | General settings content | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/account.tsx` | Account state controls | `web/src/app/settings/contract.yaml` |
| `web/src/app/desktop/settings-sections.tsx` | Register desktop settings content by capability | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/sidebar-actions.tsx` | Present desktop sidebar actions | `web/src/app/desktop/contract.yaml` |
| `web/src/app/settings/sections/providers.tsx` | Provider settings navigation | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/live-voice.tsx` | The live call's voice and its keys | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/live-keys.tsx` | The live call's keys: order, states, adding and testing | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/voice.tsx` | Voice provider settings | `web/src/app/settings/contract.yaml` |
| `web/src/app/live/index.ts` | Live call public entry | `web/src/app/live/contract.yaml` |
| `web/src/app/live/call.ts` | The window's one call and what the voice may do | `web/src/app/live/contract.yaml` |
| `web/src/app/live/talk.ts` | Writes a call's words into its conversation | `web/src/app/live/contract.yaml` |
| `web/src/app/live/line.ts` | The call's socket, joined again when it drops | `web/src/app/live/contract.yaml` |
| `web/src/app/live/owed.ts` | What the voice was given to tell and has not told yet | `web/src/app/live/contract.yaml` |
| `web/src/app/live/problem.ts` | Core's sentences about the keys, in the person's language and time | `web/src/app/live/contract.yaml` |
| `web/src/app/live/sound.ts` | Microphone pieces out, the voice in | `web/src/app/live/contract.yaml` |
| `web/src/app/live/capture.worklet.js` | The microphone at 16 kHz | `web/src/app/live/contract.yaml` |
| `web/src/app/live/behind.ts` | Asking and watching the agent behind the voice | `web/src/app/live/contract.yaml` |
| `web/src/app/live/character.tsx` | The animated character in a call | `web/src/app/live/contract.yaml` |
| `web/src/app/live/expression.ts` | Her face for each moment | `web/src/app/live/contract.yaml` |
| `web/src/app/live/companion.ts` | The desktop character's side of the call | `web/src/app/live/contract.yaml` |
| `web/src/app/live/card.tsx` | The call in its conversation and over other pages | `web/src/app/live/contract.yaml` |
| `web/src/app/voice/index.ts` | Voice public entry | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/clean-text.ts` | Reply markdown as sentences to hear | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/speaker.ts` | Saying queued sentences aloud | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/listening.ts` | Lets a live call take the microphone from dictation and the talk mode | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/microphone.ts` | The open microphone | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/level-meter.tsx` | Microphone loudness bars | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/use-dictation.tsx` | Speaking into a message box | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/dictation-parts.tsx` | Dictation controls | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/read-aloud.tsx` | Reading one reply aloud | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/use-talk.ts` | A spoken conversation | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/talk-parts.tsx` | Talk controls | `web/src/app/voice/contract.yaml` |
| `web/src/app/quote/index.ts` | Quoting public entry | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/area.tsx` | A pane whose replies can be quoted, and its quotes | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/bar.tsx` | The bar beside selected words | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/card.tsx` | The card a quote is answered in | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/chips.tsx` | Quotes above the message box | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/context.ts` | What replies and the message box share | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/floating.tsx` | A surface beside words, inside the window | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/quotable.tsx` | Marks what an agent said | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/quoted-text.tsx` | A person's message with its quotes | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/selection.ts` | What of a selection can be quoted | `web/src/app/quote/contract.yaml` |
| `web/src/app/quote/wire.ts` | Quotes as the message's Markdown | `web/src/app/quote/contract.yaml` |
| `web/src/app/settings/sections/agents.tsx` | Agent settings navigation | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/account-actions.ts` | Account state action selection | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/you-card.tsx` | Person name editing | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/general-preferences.tsx` | General person preference editing | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/person-theme.tsx` | Person theme synchronization | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/desktop-preferences.tsx` | Native preference controls | `web/src/app/settings/contract.yaml` |
| `web/src/desktop/preferences.ts` | Desktop preference invocation wrappers | `web/src/desktop/contract.yaml` |
| `web/src/desktop/index.ts` | Expose desktop public capabilities | `web/src/desktop/contract.yaml` |
| `web/src/desktop/startup.ts` | Expose native bootstrap before API initialization | `web/src/desktop/contract.yaml` |
| `web/src/api/person.ts` | Person server state | `web/src/api/contract.yaml` |
| `web/src/api/usage.ts` | Usage report server state | `web/src/api/contract.yaml` |
| `web/src/api/extensions.ts` | Extension library server state | `web/src/api/contract.yaml` |
| `web/src/app/extensions/catalog-search.tsx` | Search box for a catalog | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/component-list.tsx` | The components a package ships | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/extension-detail.tsx` | Detail of one extension | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/change-review.tsx` | Package change confirmation | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/change-attempt.ts` | Pending command recovery | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/change-review.test.tsx` | Lost response checks | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/extensions-page.tsx` | The Extensions route page | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/native-access-editor.tsx` | Item access decisions | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/native-access-editor.test.tsx` | Access conflict tests | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/marketplace.tsx` | One provider's catalog pages | `web/src/app/extensions/contract.yaml` |
| `web/src/app/settings/sections/code.tsx` | Language servers panel | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/external-agents.tsx` | External MCP connection settings | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/external-hooks.ts` | Stop-hook setup text | `web/src/app/settings/contract.yaml` |
| `web/src/app/agents/agent-extensions.tsx` | Per-agent extension enablement | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/tool-rules.tsx` | Per-agent MCP tool permissions | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/tool-rules.test.tsx` | MCP tool permission form checks | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/index.ts` | Expose app/agents public capabilities | `web/src/app/agents/contract.yaml` |
| `web/src/app/settings/sections/usage.tsx` | Usage period selection | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/usage-period.ts` | Usage interval calculation | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/usage-report.tsx` | Usage report presentation: cards, days and assistants | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/index.ts` | Expose app/settings public capabilities | `web/src/app/settings/contract.yaml` |
| `web/src/app/sidebar/agent-list.tsx` | Sidebar agent tree narrowed by the search filter | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/group-list.tsx` | Group links in the AYLUL sidebar | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/groups/index.ts` | Group UI public exports | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/new-group-dialog.tsx` | Group creation form | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/new-group-dialog.test.tsx` | Group creation interaction checks | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/group-page.tsx` | Open group view | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/group-page.test.tsx` | Group page interaction checks | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/group-log.tsx` | Ordered group message display | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/group-composer.tsx` | Replayable group message composition | `web/src/app/groups/contract.yaml` |
| `web/src/app/groups/mention-menu.tsx` | Group member mention suggestions | `web/src/app/groups/contract.yaml` |
| `web/src/app/sidebar/delete-thread-dialog.tsx` | Confirms removing a conversation as one command | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/open-projects.ts` | Remembers which projects the sidebar shows open | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/project-list.tsx` | Sidebar project tree narrowed by the search filter | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/sidebar-state.ts` | Whether the sidebar shows, kept per browser | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/sidebar-toggle.tsx` | Button that hides or shows the sidebar | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/sidebar.tsx` | Left pane with a search filter over its trees | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/thread-list.tsx` | Project conversation tree with persisted role identity | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/workflow-list.tsx` | An open project's plans in the sidebar | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/index.ts` | Expose app/sidebar public capabilities | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/tasks/attempt-files.tsx` | Attempt file evidence | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/attempt-files.test.tsx` | Attempt files refresh tests | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-page.tsx` | The task page's tabs | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-header.tsx` | The task header: state, needs, Start or Stop, mark done | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/details-tab.tsx` | The Details tab | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/executor-settings.tsx` | Editing a task's saved executor choice | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/run-tab.tsx` | Executor thread entry for the task page | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/run-tab.test.tsx` | Executor thread rendering in the Run tab | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/diff-tab.tsx` | The Diff tab: the open file above, the changed files below | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/file-view.tsx` | One file at the attempt's commit with its changes marked | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/brief-panel.tsx` | One attempt's saved context from its original plan version | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/conflict-panel.tsx` | One attempt's reported contract conflict, as Core states it now | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/report-tab.tsx` | Each attempt: state, model, addition, times, commit, report, reason | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/checks-panel.tsx` | A task command's confirmation evidence | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/checks-panel.test.tsx` | Confirmation state changes in the Report tab | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/use-task-run.ts` | A task's run state kept current | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-page.test.tsx` | Task page interaction checks | `web/src/app/tasks/contract.yaml` |
| `web/src/app/workflows/approve-bar.tsx` | Approval control for a Draft plan, with refusals | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/inspect-panel.tsx` | Panel showing one task beside the graph | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/layout.ts` | Places a plan's graph with dagre | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/linked-layout.ts` | Plan-qualified identities for linked tasks | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/flow-theme.ts` | Shadows' theme colours for every React Flow canvas | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/linked-node.tsx` | Graph node for a related plan's task | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-camera.ts` | Where the plan graph's view looks | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-edge.tsx` | Draws one link of the plan graph | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-frames.ts` | Refetches plans when their thread's stream changes | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-graph.tsx` | A plan version drawn as its graph canvas | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-map.tsx` | Latest-plan map of a project | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-page.tsx` | Workflows page for one plan version | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/recheck-control.tsx` | The plan header's project recheck: button, last-batch line, Rechecking… state | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/recheck-panel.tsx` | The plan page's terminal panel for the newest recheck | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-state.ts` | How a plan version's state reads to a person | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/task-node.tsx` | Draws one node of the plan graph | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/task-view.tsx` | Show a task's phase graph | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/phase-node.tsx` | Draw task phase nodes | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/phase-layout.ts` | Project exact phase dependencies | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/use-plan.ts` | One plan version, kept current for a component | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/version-line.tsx` | Line naming a version's writer, with its reason | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/index.ts` | Expose app/workflows public capabilities | `web/src/app/workflows/contract.yaml` |
| `web/src/components/ui/alert.tsx` | Alert box with its title, body, action | `web/src/components/ui/input.tsx` |
| `web/src/components/ui/button.tsx` | Button, styled by its variant props | `web/src/components/ui/input.tsx` |
| `web/src/components/ui/dialog.tsx` | Modal dialog built on Base UI's Dialog | `web/src/components/ui/button.tsx` |
| `web/src/components/ui/dropdown-menu.tsx` | Dropdown menu built on Base UI's Menu | `web/src/components/ui/button.tsx` |
| `web/src/components/ui/input.tsx` | Text input styled for the app | `web/src/components/ui/button.tsx` |
| `web/src/components/ui/skeleton.tsx` | Accessible content loading placeholders | `-` |
| `web/src/components/ui/panel.tsx` | Surface box styled by its tone | `-` |
| `web/src/components/ui/planned.tsx` | Marker around a block with no backend yet | `-` |
| `web/src/components/ui/popover.tsx` | Popover built on Base UI's Popover | `web/src/components/ui/button.tsx` |
| `web/src/components/ui/tooltip.tsx` | Hover label built on Base UI's Tooltip | `web/src/components/ui/button.tsx` |
| `web/src/env.d.ts` | Declares the build-time environment variables | `web/src/main.tsx` |
| `web/src/main.tsx` | Composes native callbacks before app mounting | `web/src/router.tsx` |
| `web/src/router.tsx` | The app's routes, each open thing a URL | `web/src/main.tsx` |
| `web/src/stream/frames.ts` | Typed reading of each subscribe frame | `web/src/stream/contract.yaml` |
| `web/src/stream/tab-id.ts` | This tab's id, sent with every turn | `web/src/stream/contract.yaml` |
| `web/src/stream/thread-stream.ts` | Client side of one thread's replay, then live feed | `web/src/stream/contract.yaml` |
| `web/src/stream/thread-registry.ts` | Share resumable connections within a cache scope | `web/src/stream/contract.yaml` |
| `web/src/stream/refresh.ts` | Refresh API-owned queries from stream events, once per shared stream | `web/src/stream/contract.yaml` |
| `web/src/stream/use-plan-events.ts` | Hold writer-thread plan refresh | `web/src/stream/contract.yaml` |
| `web/src/stream/use-project-events.ts` | Refetches project plan views on journal notices | `web/src/stream/contract.yaml` |
| `web/src/stream/recheck-output.ts` | Holds one project recheck batch's live output stream | `web/src/stream/contract.yaml` |
| `web/src/stream/use-thread-stream.ts` | Bind a registry subscription to a component | `web/src/stream/contract.yaml` |
| `web/src/stream/index.ts` | Expose stream public capabilities | `web/src/stream/contract.yaml` |
| `web/src/api/galaxy.ts` | The galaxy read and its types | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/galaxy-page.tsx` | The galaxy page: selection, filter, view | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/model.ts` | Look up the galaxy graph | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/layout.ts` | Place every body from the hierarchy | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/stage.tsx` | Point at the 3D view | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/scene.tsx` | Draw the galaxy in 3D | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/shaders.ts` | Hold the galaxy's GLSL | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/colors.ts` | Read the theme's galaxy colours | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/names.tsx` | Render the floating names | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/naming.ts` | Choose which nodes are named | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/side-card.tsx` | Show the selected node | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/finder.tsx` | Find a node by name | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/legend.tsx` | Count and filter states and kinds | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/outline.tsx` | List the project as a tree | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/open-link.tsx` | Link a node to its page | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/form.ts` | Remember which form the project is shown in | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/part-facts.tsx` | Say what a part is | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/inside.tsx` | Show the 2D form of one scope | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/scope.ts` | Sort what a part holds | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/place.ts` | Place the cards of a drawing | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/canvas.tsx` | Pan and zoom a drawing | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/cards.tsx` | Draw each card | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/detail.tsx` | Read one table, screen or feature | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/press.tsx` | Select or open what is pressed | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/inside/drawn.ts` | Share a drawing with its cards | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/state-dot.tsx` | Show a state's colour | `web/src/app/galaxy/contract.yaml` |
| `web/src/test/galaxy-fixture.ts` | Sample galaxy projects | `web/src/app/galaxy/contract.yaml` |
| `web/src/test/composer.ts` | Shared session-ready composer fixtures | `web/src/app/conversation/contract.yaml` |
| `web/src/test/contract-fixtures.ts` | Sample daemon values typed against `schema.d.ts` | `web/src/test/fake-daemon.ts` |
| `web/src/test/fake-daemon.ts` | Route table of a fake one-project daemon, with Codex listed unconfigured or configured | `web/src/test/contract-fixtures.ts` |
| `web/src/test/fake-event-source.ts` | Test-only EventSource driven frame by frame | `web/src/stream/contract.yaml` |
| `web/src/test/fake-resize-observer.ts` | Test ResizeObserver resized by hand | `web/src/test/fake-daemon.ts` |
| `web/src/test/test-app.tsx` | Test harness running the app over a fake daemon | `web/src/test/fake-daemon.ts` |
| `web/src/architecture.test.ts` | Enforces the frontend ownership ratchet | `docs/frontend/codebase/README.md` |
| `web/src/architecture.fixtures.ts` | Supplies in-memory architecture rejection cases | `web/src/architecture.test.ts` |

## The shell

Every page sits in one frame: the rail (the app's parts), the sidebar of the open part, the page under one
top bar, and the side panel beside it.

| Path | Owns |
|---|---|
| `web/src/app/shell/` | The frame, the rail, the top bar with its breadcrumb, and which part a page belongs to (`area.ts`) |
| `web/src/app/sidebar/` | The list of the open part: projects, one project, AYLUL, Capabilities. Pinned and archived conversations live in this browser (`thread-marks.ts`) |
| `web/src/app/project/` | A project's pages (`pages.ts` is the one list of them), its Overview and its Tasks |
| `web/src/app/home/` | Home, the projects page, and what waits or runs across projects (`feed.ts`) |
| `web/src/app/branches/` | A plan's branch, pull request and merge, as the Activity panel and the plan page show it |
| `web/src/app/panels/` | The side panel on every project page. **A new panel is one entry in `registry.ts`**; `panel.ts` says what an entry is |
| `web/src/app/command-palette/` | Ctrl/Cmd+K: any page, conversation, plan, project, panel or setting by name |

A project page is one entry in `project/pages.ts`: the sidebar, the breadcrumb, the page's heading and the
palette all read it. A panel only the open conversation can fill (its details, its edits, a subagent) is drawn
by the conversation into the shell's tab through `PanelContent`.
