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
| `composition` | `main.tsx, app-root.tsx, router.tsx, env.d.ts, app/shell/shell.tsx, app/language-slice.test.tsx, app/page-pending.tsx, app/page-broke.tsx, app/page-broke.test.tsx, app/version-gate.tsx, app/version-gate.test.tsx` | `main.tsx, app-root.tsx, router.tsx, app/shell/shell.tsx, app/page-pending.tsx, app/version-gate.tsx` | `-` | `api, stream, desktop, ui, shared, agents, agreements, command-palette, conversation, design, galaxy, home, panels, project, project-state, shell, desktop-ui, groups, new-project, project-settings, settings, sidebar, workflows, tasks, works, navigation, news, shortcuts, stop-all, extensions, i18n` |
| `shell` | `app/shell/**, app/start-screen.tsx, app/start-below.ts, app/greeting.tsx, app/starfield.tsx` | `app/shell/top-bar.tsx, app/shell/sidebar-context.ts, app/start-screen.tsx, app/start-below.ts, app/starfield.tsx` | `-` | `api, ui, shared, panels, project, sidebar, i18n` |
| `home` | `app/home/**, app/home-messages.ts, app/projects-gate.tsx, app/start-page.tsx, app/start-page.test.tsx` | `app/home/index.ts, app/home/section.tsx, app/home/today.tsx, app/home/projects-page.tsx, app/start-page.tsx` | `-` | `api, stream, ui, shared, conversation, new-project, project, shell, sidebar, stop-all, works, i18n` |
| `project` | `app/project/**` | `app/project/messages.ts, app/project/pages.ts, app/project/page-frame.tsx, app/project/overview.tsx, app/project/tasks-page.tsx, app/project/stage-track.tsx, app/project/plan-progress.tsx, app/project/new-session.tsx` | `-` | `api, ui, shared, home, panels, shell, conversation, workflows, i18n` |
| `panels` | `app/panels/**` | `app/panels/index.ts, app/panels/messages.ts, app/panels/panels-context.ts` | `-` | `api, stream, ui, shared, conversation, design, editor, environment, tasks, terminal, workflows, works, i18n, browser` |
| `editor` | `app/editor/**` | `app/editor/index.ts` | `app/editor/contract.yaml` | `api, ui, shared, conversation, i18n` |
| `command-palette` | `app/command-palette/**` | `app/command-palette/index.ts` | `-` | `api, ui, shared, home, navigation, new-project, panels, project, settings, shortcuts, stop-all, i18n` |
| `galaxy` | `app/galaxy/**` | `app/galaxy/galaxy-page.tsx` | `app/galaxy/contract.yaml` | `api, ui, shared, i18n` |
| `environment` | `app/environment/**` | `app/environment/index.ts` | `-` | `api, stream, ui, shared, panels, i18n, browser, desktop` |
| `terminal` | `app/terminal/**` | `app/terminal/index.ts` | `-` | `api, ui, shared, panels, i18n` |
| `extensions` | `app/extensions/**` | `app/extensions/extensions-page.tsx, app/extensions/add-ons-page.tsx, app/extensions/library-page.tsx` | `app/extensions/contract.yaml` | `api, ui, shared, navigation, i18n` |
| `browser` | `app/browser/**` | `app/browser/index.ts, app/browser/browser-panel.tsx` | `-` | `ui, desktop, panels, conversation, page-marks, i18n` |
| `page-marks` | `app/page-marks/**` | `app/page-marks/index.ts` | `-` | `ui, desktop, i18n` |
| `voice` | `app/voice/**` | `app/voice/index.ts` | `app/voice/contract.yaml` | `api, ui, shared, navigation, i18n` |
| `navigation` | `app/navigation/**` | `app/navigation/index.ts` | `app/navigation/contract.yaml` | `-` |
| `news` | `app/news/**` | `app/news/index.ts, app/news/notifications-section.tsx, app/news/tab-sign.ts` | `app/news/contract.yaml` | `api, stream, desktop, home, i18n` |
| `shortcuts` | `app/shortcuts/**` | `app/shortcuts/index.ts` | `app/shortcuts/contract.yaml` | `ui, home, i18n` |
| `stop-all` | `app/stop-all/**` | `app/stop-all/index.ts` | `app/stop-all/contract.yaml` | `api, ui, shared, home, i18n` |
| `i18n` | `i18n/**` | `i18n/index.ts` | `i18n/contract.yaml` | `api` |
| `api` | `api/**` | `api/*` | `api/contract.yaml` | `-` |
| `stream` | `stream/**` | `stream/index.ts` | `stream/contract.yaml` | `api, desktop` |
| `desktop` | `desktop/**` | `desktop/index.ts, desktop/startup.ts, desktop/capabilities.ts` | `desktop/contract.yaml` | `api` |
| `ui` | `components/ui/**` | `components/ui/*` | `-` | `-` |
| `shared` | `app/text-direction.ts, app/error-line.tsx, app/error-line.test.tsx, app/error-sentences.ts, app/core-words.ts, app/core-words.test.ts, app/flow-words.ts, app/read-line.tsx, app/moment.ts, app/task-state.ts, app/task-state-mark.tsx, app/task-name.tsx, app/work-facts.tsx, app/proof-messages.ts, app/done-line.tsx, app/task-state-messages.ts, app/request-wait.tsx, app/copy-button.tsx, app/daemon-status.tsx, app/daemon-status.test.tsx, app/confirm-panel.tsx, app/check-row.tsx, app/witness-line.tsx, app/witness-messages.ts, app/element-content.tsx, app/saving-switch.tsx, app/spent-line.tsx, app/spent-line.test.tsx, app/mockup-browser.tsx, app/design-handoff.tsx, app/role-icon.tsx, app/role-icon.test.tsx, app/activity-geometry.ts, app/activity-motion.ts, app/activity-motion.test.ts, app/activity-mark.tsx, app/activity-mark.test.tsx, app/activity-presence.ts, app/activity-presence.test.tsx, app/request-wait.test.tsx, app/shared-messages.ts, app/tasks-messages.ts, app/design-messages.ts, app/stored-flag.ts, app/kept-words.ts, app/focus-return.ts, app/kept-edits.ts, app/open-file.ts, app/file-path.tsx, app/places-in-text.ts, app/places-in-text.test.ts, app/first-change.ts, app/sentence.tsx, app/system-words.tsx, app/setting-names.ts, app/setting-names-messages.ts, app/card-message.ts, app/card-message-form.tsx, app/decline.tsx, app/decline.test.tsx, app/decline-messages.ts` | `app/text-direction.ts, app/error-line.tsx, app/core-words.ts, app/flow-words.ts, app/read-line.tsx, app/moment.ts, app/task-state.ts, app/task-state-mark.tsx, app/task-name.tsx, app/work-facts.tsx, app/proof-messages.ts, app/done-line.tsx, app/request-wait.tsx, app/copy-button.tsx, app/daemon-status.tsx, app/confirm-panel.tsx, app/check-row.tsx, app/witness-line.tsx, app/element-content.tsx, app/saving-switch.tsx, app/spent-line.tsx, app/mockup-browser.tsx, app/design-handoff.tsx, app/role-icon.tsx, app/activity-mark.tsx, app/activity-motion.ts, app/activity-presence.ts, app/shared-messages.ts, app/tasks-messages.ts, app/design-messages.ts, app/stored-flag.ts, app/kept-words.ts, app/focus-return.ts, app/kept-edits.ts, app/open-file.ts, app/file-path.tsx, app/first-change.ts, app/places-in-text.ts, app/sentence.tsx, app/system-words.tsx, app/setting-names.ts, app/card-message.ts, app/card-message-form.tsx, app/decline.tsx` | `-` | `api, stream, ui, i18n, home` |
| `agents` | `app/agents/**` | `app/agents/index.ts, app/agents/home.tsx` | `app/agents/contract.yaml` | `api, ui, shared, desktop, navigation, i18n` |
| `agreements` | `app/agreements/**` | `app/agreements/index.ts, app/agreements/agreements-page.tsx` | `app/agreements/contract.yaml` | `api, ui, shared, project, i18n, home` |
| `conversation` | `app/conversation/**` | `app/conversation/index.ts, app/conversation/conversation.tsx, app/conversation/draft.tsx, app/conversation/conversation-messages.ts, app/conversation/turn-stop-messages.ts, app/conversation/plan-card.tsx, app/conversation/context-ring.tsx, app/conversation/permission-words.ts` | `app/conversation/contract.yaml` | `api, ui, shared, desktop, stream, design, workflows, desktop-ui, new-project, navigation, panels, shell, works, i18n, voice, page-marks` |
| `design` | `app/design/**` | `app/design/index.ts, app/design/workspace-page.tsx, app/design/waiting-page.tsx, app/design/waiting-item.ts` | `app/design/contract.yaml` | `api, stream, ui, shared, workflows, conversation, home, project, structure, i18n` |
| `project-state` | `app/project-state/**` | `app/project-state/index.ts, app/project-state/state-page.tsx` | `app/project-state/contract.yaml` | `api, ui, shared, workflows, project, i18n, home, conversation` |
| `desktop-ui` | `app/desktop/**` | `app/desktop/index.ts, app/desktop/startup.ts, app/desktop/activity.tsx` | `app/desktop/contract.yaml` | `api, ui, shared, desktop, agents, i18n` |
| `new-project` | `app/new-project/**` | `app/new-project/index.ts` | `app/new-project/contract.yaml` | `api, ui, shared, i18n` |
| `project-settings` | `app/project-settings/**` | `app/project-settings/index.ts, app/project-settings/project-settings.tsx` | `app/project-settings/contract.yaml` | `api, ui, shared, navigation, environment, permissions, structure, works, i18n` |
| `permissions` | `app/permissions/**` | `app/permissions/index.ts` | `app/permissions/contract.yaml` | `api, ui, shared, conversation, environment, i18n` |
| `structure` | `app/structure/**` | `app/structure/index.ts, app/structure/structure-settings.tsx` | `app/structure/contract.yaml` | `api, ui, shared, i18n` |
| `settings` | `app/settings/**` | `app/settings/index.ts` | `app/settings/contract.yaml` | `api, ui, shared, desktop, agents, desktop-ui, navigation, news, conversation, permissions, stream, i18n, voice` |
| `sidebar` | `app/sidebar/**` | `app/sidebar/index.ts` | `app/sidebar/contract.yaml` | `api, ui, shared, desktop, stream, agents, groups, new-project, workflows, navigation, desktop-ui, command-palette, shortcuts, home, project, i18n` |
| `groups` | `app/groups/**` | `app/groups/index.ts, app/groups/group-page.tsx` | `app/groups/contract.yaml` | `api, ui, shared, stream, agents, conversation, i18n, voice` |
| `workflows` | `app/workflows/**` | `app/workflows/index.ts, app/workflows/plan-state.ts, app/workflows/plan-page.tsx, app/workflows/plan-map.tsx, app/workflows/flow-theme.ts` | `app/workflows/contract.yaml` | `api, ui, shared, stream, agreements, i18n` |
| `tasks` | `app/tasks/**` | `app/tasks/task-page.tsx, app/tasks/diff-tab.tsx` | `app/tasks/contract.yaml` | `api, ui, shared, stream, conversation, works, i18n` |
| `works` | `app/works/**` | `app/works/index.ts, app/works/held-word.ts, app/works/wrote-outside-brief.tsx, app/works/review-page.tsx, app/works/works-page.tsx` | `app/works/contract.yaml` | `api, ui, shared, editor, home, project, i18n` |
| `test-support` | `test/**, architecture.test.ts, architecture.fixtures.ts, codemap.test.ts` | `test/**, architecture.fixtures.ts` | `-` | `composition, api, stream, desktop, ui, shared, i18n` |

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
- `web/src/app/editor`
- `web/src/app/project-state`
- `web/src/app/new-project`
- `web/src/app/project-settings`
- `web/src/app/permissions`
- `web/src/app/navigation`
- `web/src/app/news`
- `web/src/app/shortcuts`
- `web/src/app/stop-all`
- `web/src/app/extensions`
- `web/src/app/settings`
- `web/src/app/agents`
- `web/src/app/sidebar`
- `web/src/app/structure`
- `web/src/app/workflows`
- `web/src/app/works`
- `web/src/i18n`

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
| `web/src/app/desktop/use-activity.ts` | Visible activity polling | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/sessions-panel.tsx` | Local session presentation | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/approvals-panel.tsx` | Preview-bound person approvals | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/rule-preview.ts` | Rule preview identity | `web/src/app/desktop/contract.yaml` |
| `web/src/api/daemon-origin.ts` | One-time verified native origin | `web/src/api/contract.yaml` |
| `web/src/app-root.tsx` | Shared dashboard mounting, owns the app's one QueryClient | `web/src/desktop/contract.yaml` |
| `web/src/i18n/locale.ts` | Supported locales, their normalisation, their direction | `web/src/i18n/contract.yaml` |
| `web/src/i18n/messages.ts` | Typed message catalogs, placeholder filling | `web/src/i18n/contract.yaml` |
| `web/src/i18n/context.ts` | Locale context shared by translation hooks | `web/src/i18n/contract.yaml` |
| `web/src/i18n/provider.tsx` | Locale context following the saved person language | `web/src/i18n/contract.yaml` |
| `web/src/i18n/use-messages.ts` | Resolve a catalog for the current locale | `web/src/i18n/contract.yaml` |
| `web/src/i18n/ltr.tsx` | Left-to-right isolation for code, paths | `web/src/i18n/contract.yaml` |
| `web/src/i18n/index.ts` | Expose i18n public capabilities | `web/src/i18n/contract.yaml` |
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
| `web/src/api/project-board.ts` | Core's answer to what keeps a project from its goal | `web/src/api/contract.yaml` |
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
| `web/src/api/said.ts` | The messages that hold some words, across every conversation | `web/src/api/contract.yaml` |
| `web/src/api/saved-answer.ts` | A mutation's answer written to the cache over any earlier read | `web/src/api/contract.yaml` |
| `web/src/api/structures.ts` | The structure a project follows, with the person's exceptions to it | `web/src/api/contract.yaml` |
| `web/src/api/works.ts` | A work: its files, what became of them, the decisions on it | `web/src/api/contract.yaml` |
| `web/src/api/work-modes.ts` | Where a project's agents write, by the person's settings | `web/src/api/contract.yaml` |
| `web/src/api/lessons.ts` | What a project's stopped tasks taught it, with the person's word on each | `web/src/api/contract.yaml` |
| `web/src/api/schema.d.ts` | Types generated from the daemon's OpenAPI document | `web/src/api/contract.yaml` |
| `web/src/app/agents/agent-env.tsx` | One agent's environment variables, values write-only | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/agent-settings.tsx` | Agent editing form | `web/src/app/agents/contract.yaml` |
| `web/src/api/agent-reading.ts` | What an AYLUL agent knows, in the person's hands | `web/src/api/contract.yaml` |
| `web/src/app/agents/agent-reading.tsx` | The projects the person lets an agent read | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/agent-reading.test.tsx` | Choosing what an agent reads | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/agent-memory.tsx` | What an agent remembers | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/agent-memory.test.tsx` | Changing an agent's notes | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/note-row.tsx` | One note, read, corrected or forgotten | `web/src/app/agents/contract.yaml` |
| `web/src/app/agents/reading-messages.ts` | Bilingual phrases for what an agent knows | `web/src/app/agents/contract.yaml` |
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
| `web/src/api/standing-permissions.ts` | Permissions that are not asked about again, with withdrawing one | `web/src/api/contract.yaml` |
| `web/src/api/repository-settings.ts` | What a project's own files want started, with the person's answer to it | `web/src/api/contract.yaml` |
| `web/src/api/standing.ts` | The one reading of how every project stands | `web/src/api/contract.yaml` |
| `web/src/api/recent.ts` | How far each project has come, with what came since a look | `web/src/api/contract.yaml` |
| `web/src/api/ask-again.ts` | Asking for a reading of every project again, once for all announced together | `web/src/api/contract.yaml` |
| `web/src/app/conversation/background-tasks.tsx` | Background task side panel | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/background-tasks.test.tsx` | Background task interaction test | `web/src/app/conversation/contract.yaml` |
| `web/src/api/project-changes.ts` | What Core says of the project files an agent changed itself | `web/src/api/contract.yaml` |
| `web/src/app/conversation/project-change.tsx` | The project files an agent changed itself, with how much could go wrong | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/project-change.test.tsx` | Changed files card checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/change-messages.ts` | Bilingual phrases for a change's weight | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/person-question-card.tsx` | The Planner's or Shadows' question as buttons, then the choice | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/person-question-card.test.tsx` | Question card checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-visual.ts` | Which NYLRA state the conversation shows, from its facts | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-visual.test.ts` | NYLRA state precedence checks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-activity-visual.ts` | The open conversation's live NYLRA state | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-card.tsx` | Permission request interaction | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-answer.tsx` | Shared permission option submission | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-words.ts` | The page's words for the options the agents' adapters are known to send | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-messages.ts` | Bilingual words of those options, with what each group covers | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/permission-details.tsx` | What a permission request is really about, as its program told it | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/waits-for-you.tsx` | Where work goes on without something that waits for the person's answer | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/waits-for-you.test.tsx` | When that line stands, for a conversation or a task | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/waits-messages.ts` | Bilingual words of that line | `web/src/app/conversation/contract.yaml` |
| `web/src/app/permissions/index.ts` | Expose app/permissions public capabilities | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/lasting.tsx` | Every permission that is not asked about again, with taking one back | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/lasting-messages.ts` | Bilingual words of that list | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/lasting.test.tsx` | What the list says, with what withdrawing does | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/repository.tsx` | What a project's own files want started, with a yes or no to exactly that | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/repository-messages.ts` | Bilingual words of what those files ask for | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/repository.test.tsx` | What the person reads before a yes, with what each answer sends | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/project-permissions.tsx` | What one project may do without asking | `web/src/app/permissions/contract.yaml` |
| `web/src/app/permissions/messages.ts` | Bilingual headings of that page | `web/src/app/permissions/contract.yaml` |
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
| `web/src/app/focus-return.ts` | Where the keyboard goes when the control it was on is disabled or gone | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/forget-deleted.ts` | Drops unsent words whose conversation was deleted from another place | `web/src/app/conversation/contract.yaml` |
| `web/src/app/kept-words.ts` | Unsent words in this browser's storage, one record for each place | `web/src/app/conversation/contract.yaml` |
| `web/src/app/card-message.ts` | What a person writes on a card of a conversation, sent to it as their next message | `web/src/app/conversation/contract.yaml` |
| `web/src/app/card-message-form.tsx` | The field of such a card with its two buttons | `web/src/app/card-message.ts` |
| `web/src/app/decline.tsx` | Declining a proposal, telling its conversation why | `web/src/app/design/contract.yaml` |
| `web/src/app/decline.test.tsx` | Declining with or without a reason, wherever it can be done | `web/src/app/design/contract.yaml` |
| `web/src/app/decline-messages.ts` | Bilingual words of a refusal with its reason | `web/src/app/decline.tsx` |
| `web/src/app/kept-edits.ts` | Unsaved text of a project's files in this browser's storage | `web/src/app/kept-words.ts` |
| `web/src/app/open-file.ts` | Opening one of the project's files from wherever its path is written | `web/src/app/editor/contract.yaml` |
| `web/src/app/file-path.tsx` | A path of the project that opens its file when pressed | `web/src/app/open-file.ts` |
| `web/src/app/places-in-text.ts` | Finds the files a text names, with their lines | `web/src/app/open-file.ts` |
| `web/src/app/first-change.ts` | The line where an edit begins | `web/src/app/open-file.ts` |
| `web/src/app/sentence.tsx` | A sentence that holds names from the machine | `web/src/app/read-line.tsx` |
| `web/src/app/system-words.tsx` | What the system said of a failure, folded under the page's sentence | `web/src/app/error-line.tsx` |
| `web/src/app/editor/index.ts` | Expose app/editor public capabilities | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/messages.ts` | Bilingual phrases for an open file | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/file-pane.tsx` | One file of the project open in a pane | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/use-project-file.ts` | One open file: the disk's text, the person's over it, the save between them | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/text-box.tsx` | A plain text of code in a box with its line numbers | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/line-changes.ts` | The lines that differ between two texts, as hunks | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/file-changes.tsx` | What changed in one file, unsaved then uncommitted | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/find-lines.ts` | Where some lines of a difference stand, also after their file changed | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/find-lines.test.ts` | Finding lines again in a changed file | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/pick-lines.tsx` | A difference whose lines a person can point at | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/clash-view.tsx` | The choice between the disk's text or the person's when both changed | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/what-stands-there.tsx` | What a path is when it is not a text to edit | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/external-editors.ts` | The address that opens a file in the person's own editor | `web/src/app/editor/contract.yaml` |
| `web/src/app/editor/external-editor.tsx` | The way from an open file to the person's own editor | `web/src/app/editor/contract.yaml` |
| `web/src/app/conversation/kept-drafts.ts` | Holds an unsent draft's words until the person returns | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/unsent-message.ts` | Holds what an open conversation's message box has unsent | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/project-picker.tsx` | Picks the project a new conversation starts in | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/setting-menu.tsx` | One session setting as a menu | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/composer-tools.tsx` | Controls at the start of the message box's foot | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/speech.ts` | Reads each reply aloud as it lands | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/draft-session.ts` | Offer choices before a draft session exists | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/first-send.ts` | Orchestrate the draft's first send | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/upload-images.ts` | Upload selected images with replayable commands | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/entry.tsx` | Renders one durable thread entry by its kind | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/focus-chip.tsx` | Chip naming the task a turn points at | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/map-proposal-card.tsx` | Card for an immutable map proposal, with approval state | `web/src/app/design/contract.yaml` |
| `web/src/app/conversation/message-actions.tsx` | Hover actions under one message: copy, fork | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/pass-on.tsx` | The way from an AYLUL agent's reply to a project's Planner, in both directions | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/pass-on-form.tsx` | The last look at an agent's words before the person sends them as their own | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/use-pass-on.ts` | Sending the words of an agent's reply to a Planner | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/pass-on-messages.ts` | Bilingual words of passing a reply on | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/pass-on.test.tsx` | Passing a reply on to a Planner | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-rows.ts` | Groups tool calls into rows, joins live calls, picks the current task list | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/activity-text.ts` | Words a tool group with its steps | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/tool-group.tsx` | A run of tool calls drawn as one line of framed rows | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/step-waits.tsx` | The mark of a tool call the person has not allowed yet | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/tool-diff.tsx` | An edit's hunks drawn with line numbers | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/numbered-lines.ts` | The number each line of a hunk has on both sides of a change | `web/src/app/conversation/contract.yaml` |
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
| `web/src/app/conversation/plan-refs.ts` | The plan version an entry refers to, with the card that decides on it | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/plan-approved-line.tsx` | The line a conversation keeps of an approved plan version | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/plan-decision.tsx` | The person's decision on a draft plan, on its card | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/plan-decision-messages.ts` | Bilingual words of that decision | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/stop-executor.tsx` | Executor stop confirmation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/executor-run.tsx` | Read-only executor thread | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply-text.tsx` | Renders the Planner's markdown in the reply voice | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply-code.tsx` | A word of code in a reply, which opens the file it names | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/page-links.ts` | Which links of a reply lead to the app's own pages | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply-link.tsx` | A reply's link to a page, opened in the app | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply-link.test.tsx` | Which links of a reply open in the app | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/reply.ts` | Transient streamed reply text with its lifetime | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/soft-breaks.ts` | A reply's single newlines as line breaks | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/proposal-approval.tsx` | Render proposal status, attribution, approval control, errors | `web/src/app/design/contract.yaml` |
| `web/src/app/design/proposal-name.ts` | A proposal in one line, for a message that names it | `web/src/app/design/contract.yaml` |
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
| `web/src/app/conversation/turn-progress.tsx` | What a running turn is busy with, for how long | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/turn-stop.tsx` | A stopped turn's note, with sending its message again | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/stop-note.tsx` | Why an agent's work stopped, with the way on, for a reply or a task | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/turn-stop-messages.ts` | Bilingual phrases for a stopped turn | `web/src/app/conversation/contract.yaml` |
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
| `web/src/app/design/parts-view.tsx` | Bounded navigator through the part containment tree | `web/src/app/design/contract.yaml` |
| `web/src/app/design/map-canvas.tsx` | Project map ownership canvas | `web/src/app/design/contract.yaml` |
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
| `web/src/app/project-state/board-view.tsx` | Draw what keeps a project from its goal, the worst first | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/board-view.test.tsx` | Check what the board says first, in both languages | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/board-messages.ts` | Bilingual phrases for what stands in the way | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/hakim-catalog.ts` | Map each active Hakim criterion to a bilingual review question | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/elon-evidence.tsx` | Record personal evidence with revision-scoped local lesson checks | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/elon-trial.ts` | Prepare staged review prompts from validated trial metadata | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/elon-workflow.tsx` | Present a local trial workspace with an explicit Planner draft handoff | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/inspection-panel.tsx` | Present cancellable local inspections of bounded project samples | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/inspection-reader.ts` | Read a bounded set of indexed sources with coverage counts | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/behavior.ts` | Check recorded functional observations against the sampled source digest | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/inspection.ts` | Identify candidate defects through simulated counterexamples | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/inspection.test.ts` | Compare inspection leads against corrected controls | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/hakim-review.tsx` | Record personal verdicts for a specific revision of a review scope | `web/src/app/project-state/contract.yaml` |
| `web/src/app/project-state/hakim-review.test.tsx` | Test the local Hakim review lifecycle | `web/src/app/project-state/contract.yaml` |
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
| `web/src/app/project-state/index.ts` | Expose app/project-state public capabilities | `web/src/app/project-state/contract.yaml` |
| `web/src/app/design/index.ts` | Expose app/design public capabilities | `web/src/app/design/contract.yaml` |
| `web/src/app/request-wait.tsx` | Delayed pending feedback | `web/src/app/error-line.tsx` |
| `web/src/app/request-wait.test.tsx` | Pending timer tests | `web/src/app/error-line.tsx` |
| `web/src/app/error-line.tsx` | Inline line saying why a daemon call failed | `web/src/app/copy-button.tsx` |
| `web/src/app/mockup-browser.tsx` | Saved mockup revision browser | `web/src/api/contract.yaml` |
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
| `web/src/app/witness-line.tsx` | What a passed check says without the work it judges | `web/src/app/tasks/contract.yaml` |
| `web/src/app/witness-messages.ts` | Bilingual words for a check tried without the work | `web/src/app/tasks/contract.yaml` |
| `web/src/app/error-sentences.ts` | What a failed call says first on a page that is not in English | `web/src/app/error-line.tsx` |
| `web/src/app/moment.ts` | A moment in the reader's language, date always with time | `web/src/app/read-line.tsx` |
| `web/src/app/read-line.tsx` | How far a read got: being read, unreadable, or read earlier | `web/src/app/error-line.tsx` |
| `web/src/app/task-state.ts` | Where a task stands: its one word, icon, tone | `web/src/app/tasks/contract.yaml` |
| `web/src/app/task-state-mark.tsx` | Draws where a task stands | `web/src/app/task-state.ts` |
| `web/src/app/task-state-messages.ts` | Bilingual words for where a task stands | `web/src/app/task-state.ts` |
| `web/src/app/task-name.tsx` | A task's number with its title, each in its own direction | `web/src/app/tasks/contract.yaml` |
| `web/src/app/work-facts.tsx` | What an executor's commit does not show by itself | `web/src/app/tasks/contract.yaml` |
| `web/src/app/done-line.tsx` | Who marked a task done, with what its checks had said by then | `web/src/app/tasks/contract.yaml` |
| `web/src/app/proof-messages.ts` | Bilingual words for what stands behind a task's work | `web/src/app/tasks/contract.yaml` |
| `web/src/app/spent-line.tsx` | Measured executor usage for an attempt or plan | `web/src/app/tasks/contract.yaml` |
| `web/src/app/spent-line.test.tsx` | Formatting of recorded usage | `web/src/app/tasks/contract.yaml` |
| `web/src/app/element-content.tsx` | One table or screen revision shown as text | `web/src/app/element-content.tsx` |
| `web/src/app/confirm-panel.tsx` | Confirmation presentation with non-submitting action buttons | `web/src/app/error-line.tsx` |
| `web/src/app/saving-switch.tsx` | One switch saving each change at once | `web/src/app/error-line.tsx` |
| `web/src/app/home-messages.ts` | Home text in two languages | `web/src/app/shell/shell.tsx` |
| `web/src/app/design-messages.ts` | Bilingual phrases for design | `web/src/app/shell/shell.tsx` |
| `web/src/app/shared-messages.ts` | Bilingual phrases for shared | `web/src/app/shell/shell.tsx` |
| `web/src/app/tasks-messages.ts` | Bilingual phrases for tasks | `web/src/app/shell/shell.tsx` |
| `web/src/app/agents/messages.ts` | Bilingual phrases for agents | `web/src/app/agents/contract.yaml` |
| `web/src/app/agreements/messages.ts` | Bilingual phrases for agreements | `web/src/app/agreements/contract.yaml` |
| `web/src/app/conversation/activity-messages.ts` | Bilingual phrases for activity | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/conversation-messages.ts` | Bilingual phrases for conversation | `web/src/app/conversation/contract.yaml` |
| `web/src/app/desktop/messages.ts` | Bilingual phrases for desktop | `web/src/app/desktop/contract.yaml` |
| `web/src/app/extensions/messages.ts` | Bilingual phrases for extensions | `web/src/app/extensions/contract.yaml` |
| `web/src/app/groups/messages.ts` | Bilingual phrases for groups | `web/src/app/groups/contract.yaml` |
| `web/src/app/project-settings/messages.ts` | Bilingual phrases for project settings | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-state/messages.ts` | Bilingual phrases for project state | `web/src/app/project-state/contract.yaml` |
| `web/src/app/settings/account-messages.ts` | Bilingual phrases for account | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/code-messages.ts` | Bilingual phrases for code | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/external-messages.ts` | Bilingual phrases for external | `web/src/app/settings/contract.yaml` |
| `web/src/app/workflows/messages.ts` | Bilingual phrases for workflows | `web/src/app/workflows/contract.yaml` |
| `web/src/app/conversation/say.ts` | Interpolates conversation labels | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/status-text.ts` | Formats localized conversation status labels | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/status-text.ts` | Formats localized design status labels | `web/src/app/design/contract.yaml` |
| `web/src/app/desktop/connection-text.ts` | Formats localized desktop connection states | `web/src/app/desktop/contract.yaml` |
| `web/src/test/load-router.ts` | Loads a fresh router for isolated view tests | `web/src/router.tsx` |
| `web/src/test/no-network.ts` | Refuses every real request a test makes | `web/vite.config.ts` |
| `web/src/app/projects-gate.tsx` | What a page over the projects shows until there is one | `web/src/app/start-page.tsx` |
| `web/src/app/start-below.ts` | What a page puts under a new session's box | `web/src/app/start-screen.tsx` |
| `web/src/app/start-screen.tsx` | Frame of a new session around its message box | `web/src/app/start-page.tsx` |
| `web/src/app/greeting.tsx` | Greeting by the hour with the saved name | `web/src/app/start-screen.tsx` |
| `web/src/app/starfield.tsx` | Still backdrop of stars | `web/src/app/start-screen.tsx` |
| `web/src/app/stored-flag.ts` | An on/off choice this browser remembers | `web/src/app/start-screen.tsx` |
| `web/src/app/new-project/folder-browser.tsx` | Browses one daemon directory to pick a folder | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/folder-state.ts` | Current folder of the new-project browser | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/messages.ts` | New project dialog text in two languages | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/new-folder.tsx` | Creates a named folder in the shown directory | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/new-project-dialog.tsx` | Dialog that creates a project from its fields | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/new-project-provider.tsx` | Owns whether the New project dialog is open | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/open-new-project.ts` | Opens the New project dialog from any door | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/slug.ts` | Derives a project's slug from its name | `web/src/app/new-project/contract.yaml` |
| `web/src/app/new-project/index.ts` | Expose app/new-project public capabilities | `web/src/app/new-project/contract.yaml` |
| `web/src/app/version-gate.tsx` | Service compatibility before router mount | `web/src/api/contract.yaml` |
| `web/src/app/version-gate.test.tsx` | Service startup checks | `web/src/app/version-gate.tsx` |
| `web/src/app/page-pending.tsx` | Pane shown while a lazy page loads | `web/src/app/home/` |
| `web/src/app/page-broke.tsx` | What stands in the place of a page that cannot be shown | `web/src/app/home/` |
| `web/src/app/page-broke.test.tsx` | What a person reads where a page cannot be shown | `web/src/app/home/` |
| `web/src/app/project-settings/agent-settings.tsx` | Settings of the agent picked in the page | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/agent-extensions.tsx` | Plugin grants with per-skill switches for one role | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/settings-drafts.tsx` | Unsaved instructions by project role | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/draft-provider.tsx` | Shell lifetime for instruction drafts | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/extensions/marketplace-return.test.tsx` | Agent destination checks | `web/src/app/extensions/contract.yaml` |
| `web/src/app/project-settings/settings-nav.tsx` | Section buttons of project settings | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/code-index.tsx` | The projects this one reads code from | `web/src/app/project-settings/contract.yaml` |
| `web/src/app/project-settings/instructions-editor.tsx` | Editor for role-specific project instructions | `web/src/app/project-settings/contract.yaml` |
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
| `web/src/app/settings/sections/voice.tsx` | Voice provider settings | `web/src/app/settings/contract.yaml` |
| `web/src/api/speech.ts` | Speech transport | `web/src/api/contract.yaml` |
| `web/src/app/browser/address.ts` | Address parsing | `-` |
| `web/src/app/browser/browser-elsewhere.tsx` | External tab fallback | `-` |
| `web/src/app/browser/browser-panel.tsx` | Browser panel entry | `-` |
| `web/src/app/browser/desktop-browser.tsx` | Native webview controls | `-` |
| `web/src/app/browser/index.ts` | Public browser interface | `-` |
| `web/src/app/browser/messages.ts` | Browser labels | `-` |
| `web/src/app/browser/open-in-browser.ts` | Panel navigation requests | `-` |
| `web/src/app/browser/use-browser.ts` | Browser state subscription | `-` |
| `web/src/app/browser/use-placement.ts` | Native webview positioning | `-` |
| `web/src/app/conversation/composer-inbox.ts` | Composer handoff | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/analysis-cards.tsx` | Analysis summaries | `web/src/app/design/contract.yaml` |
| `web/src/app/desktop/found-programs.tsx` | Local tool discovery controls | `web/src/app/desktop/contract.yaml` |
| `web/src/app/desktop/program-messages.ts` | Local tool labels | `web/src/app/desktop/contract.yaml` |
| `web/src/app/page-marks/describe.ts` | Mark descriptions | `-` |
| `web/src/app/page-marks/index.ts` | Mark interface | `-` |
| `web/src/app/page-marks/mark-chips.tsx` | Composer mark chips | `-` |
| `web/src/app/page-marks/messages.ts` | Mark labels | `-` |
| `web/src/app/page-marks/picture.ts` | Page snapshot conversion | `-` |
| `web/src/app/page-marks/store.ts` | Page mark selection | `-` |
| `web/src/app/settings/sections/voice-choices.tsx` | What the person chooses about their voice | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/voice-messages.ts` | Speech preferences labels | `-` |
| `web/src/app/text-direction.ts` | Text direction detection | `-` |
| `web/src/app/voice/messages.ts` | Voice controls labels | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/wav.ts` | Recording encoding | `web/src/app/voice/contract.yaml` |
| `web/src/desktop/browser.ts` | Native browser bridge | `web/src/desktop/contract.yaml` |
| `web/src/app/voice/index.ts` | Voice public entry | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/clean-text.ts` | Reply markdown as sentences to hear | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/speaker.ts` | Saying queued sentences aloud | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/microphone.ts` | The open microphone | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/level-meter.tsx` | Microphone loudness bars | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/use-dictation.tsx` | Speaking into a message box | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/dictation-strip.tsx` | The strip over the box while dictating | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/voice-button.tsx` | The button that begins dictation or a talk | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/voice-card.tsx` | Where the voice goes, told before its first use | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/sources.ts` | Where a voice would go now | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/take.ts` | The interface each way of writing speech down keeps | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/device-source.ts` | Speech written down by this device | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/provider-source.ts` | Speech written down by the chosen provider | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/device-voice.ts` | The voices installed on this device | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/by-language.ts` | A text cut into parts of one language each | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/choices.ts` | What the person chose about their voice | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/carried-talk.ts` | A talk that goes on in the conversation it made | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/read-aloud.tsx` | Reading one reply aloud | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/use-talk.ts` | A spoken conversation | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/talk-strip.tsx` | The strip over the box while talking | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/write-down.ts` | A recording as words, through passing failures | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/try-again.ts` | Bounded tries that can be ended | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/use-unsent-words.ts` | Spoken words waiting in a message box | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/voice-error.ts` | Named voice failures | `web/src/app/voice/contract.yaml` |
| `web/src/app/voice/problem-text.tsx` | Why the voice stopped, in the reader's language | `web/src/app/voice/contract.yaml` |
| `web/src/app/settings/sections/agents.tsx` | Agent settings navigation | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/account-actions.ts` | Account state action selection | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/you-card.tsx` | Person name editing | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/messages.ts` | Settings dialog text in two languages | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/general-preferences.tsx` | General person preference editing | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/person-theme.tsx` | Person theme synchronization | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/desktop-preferences.tsx` | Native preference controls | `web/src/app/settings/contract.yaml` |
| `web/src/desktop/preferences.ts` | Desktop preference invocation wrappers | `web/src/desktop/contract.yaml` |
| `web/src/desktop/index.ts` | Expose desktop public capabilities | `web/src/desktop/contract.yaml` |
| `web/src/desktop/startup.ts` | Expose native bootstrap before API initialization | `web/src/desktop/contract.yaml` |
| `web/src/api/person.ts` | Person server state | `web/src/api/contract.yaml` |
| `web/src/api/usage.ts` | Usage report server state | `web/src/api/contract.yaml` |
| `web/src/api/extensions.ts` | Extension library server state | `web/src/api/contract.yaml` |
| `web/src/api/item-trials.ts` | What a library item was really tried with on this computer | `web/src/api/contract.yaml` |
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
| `web/src/app/settings/usage-tables.tsx` | Presentation of what AYLUL's agents used | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/usage-projects.tsx` | Presentation of what the projects used | `web/src/app/settings/contract.yaml` |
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
| `web/src/app/groups/no-talk-here.tsx` | Why a group has no spoken conversation | `web/src/app/groups/contract.yaml` |
| `web/src/app/sidebar/delete-thread-dialog.tsx` | Confirms removing a conversation as one command | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/open-projects.ts` | Remembers which projects the sidebar shows open | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/project-list.tsx` | Sidebar project groups narrowed by the search filter | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/project-tools.tsx` | An open project's plans beside its other pages | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/pinned-list.tsx` | Group of the pinned conversations | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/pinned-threads.ts` | Remembers which conversations this browser pins | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/current-project.ts` | The project a page without one works on | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/nav-rows.tsx` | The sidebar's main destinations | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/title-bar.tsx` | Bar over the sidebar | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/account-menu.tsx` | The person's menu at the sidebar's foot | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/usage-note.ts` | One line on how full the CLI limits are | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/section-heading.tsx` | Heading that folds a sidebar group | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/row-style.ts` | Shape of a sidebar row | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/sidebar-state.ts` | Whether the sidebar shows, kept per browser | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/messages.ts` | Sidebar text in two languages | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/sidebar-toggle.tsx` | Button that hides or shows the sidebar | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/sidebar.tsx` | Left pane with a search filter over its trees | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/thread-list.tsx` | Project conversation tree with persisted role identity | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/workflow-list.tsx` | An open project's plans in the sidebar | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/workspace-switcher.tsx` | Moves between the two workspaces, by menu or by switch | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/workspace.ts` | Which workspace the sidebar shows, the page deciding before the stored choice | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/index.ts` | Expose app/sidebar public capabilities | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/tasks/attempt-end.tsx` | Why the task's last try did not finish, with what it left | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/attempt-end.test.tsx` | A try that did not finish, as the page tells it | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/aside.tsx` | The task's files outside the person's folder, with their way back | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/aside.test.tsx` | Files set aside, as the page tells them | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/clash-words.ts` | Why a saved file cannot go back | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/file-count.ts` | A number of files in the page's language | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/before-done.tsx` | What to know of a committed task before it is marked done | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/done-mark.tsx` | Who marked a task done, over what, whether it still holds | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/confirmation-words.ts` | What the checks of a commit came to, in one sentence | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/proof.test.tsx` | What a person decides a task on | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/read-saved.tsx` | The command that reads a file saved outside the person's folder | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/attempt-files.tsx` | Attempt file evidence | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/attempt-files.test.tsx` | Attempt files refresh tests | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-page.tsx` | The task page's tabs | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/use-decision.ts` | Whose decision a finished result waits for, with the work it is taken on | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/mark-done.tsx` | The done mark a person gives, its reason asked once they press it | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/decision.test.tsx` | Whose decision a result is, where the page sends the person to take it | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-header.tsx` | The task header: state, needs, Start or Stop, mark done | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/executor-limits.tsx` | What an executor may do on its own, said where it is started | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/executor-limits-messages.ts` | Bilingual words of what an executor may do on its own | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/executor-limits.test.tsx` | What a person reads about the executor before they start it | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-care.tsx` | How much care a task gets, with the person's choice of another | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-care-messages.ts` | Bilingual words of a task's care, its reasons included | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/task-care.test.tsx` | What a person reads of a task's care, with what their choice does to it | `web/src/app/tasks/contract.yaml` |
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
| `web/src/app/workflows/use-plan-approval.ts` | Approving the version of a plan that is on screen | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-approval.tsx` | What must be settled before a plan's approval, its button, its refusal | `web/src/app/workflows/contract.yaml` |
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
| `web/src/app/workflows/recheck-counts.tsx` | How a recheck's checks ended, each way counted | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/recheck-panel.tsx` | The plan page's terminal panel for the newest recheck | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-standing.tsx` | How an approved plan stands in one line, the worst first | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/plan-state.ts` | How a plan version's state reads to a person | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/task-node.tsx` | Draws one node of the plan graph | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/task-view.tsx` | Show a task's phase graph | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/phase-node.tsx` | Draw task phase nodes | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/phase-layout.ts` | Project exact phase dependencies | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/use-plan.ts` | One plan version, kept current for a component | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/use-task-states.ts` | Where each task of an approved version stands | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/version-line.tsx` | Line naming a version's writer, with its reason | `web/src/app/workflows/contract.yaml` |
| `web/src/app/workflows/index.ts` | Expose app/workflows public capabilities | `web/src/app/workflows/contract.yaml` |
| `web/src/app/structure/exception-dialog.tsx` | Granting an exception to a project's structure | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/exception-list.tsx` | The exceptions the person granted, each with a way to withdraw it | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/follows-structure.tsx` | Which structure a proposed map was written for | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/index.ts` | The line other pages draw | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/messages.ts` | Bilingual words for a project's structure | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/misfit-list.tsx` | What of the project a structure has no place for | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/structure-choice.tsx` | Choosing the structure a project follows | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/structure-settings.test.tsx` | Choosing a structure, with the exceptions to it | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/structure-settings.tsx` | A project's settings for the structure it follows | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/structure-words.ts` | What a structure is called in the reader's language | `web/src/app/structure/contract.yaml` |
| `web/src/app/structure/use-structure-change.ts` | One press as one command on a project's structure | `web/src/app/structure/contract.yaml` |
| `web/src/app/works/accept-dialog.tsx` | What comes into the person's files, shown before the last press | `web/src/app/works/contract.yaml` |
| `web/src/app/works/accepted-over.tsx` | The person's word over checks that did not pass, said for good | `web/src/app/works/contract.yaml` |
| `web/src/app/works/action-messages.ts` | Bilingual words for the decisions on a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/both-versions.test.tsx` | A work that holds the person's version beside its own | `web/src/app/works/contract.yaml` |
| `web/src/app/works/both-versions.tsx` | What of the person's newest files came into a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/checks-not-passed.tsx` | The checks that did not pass, apart by what became of each | `web/src/app/works/contract.yaml` |
| `web/src/app/works/claim-list.tsx` | Agreed lines, each with how far it is proven | `web/src/app/works/contract.yaml` |
| `web/src/app/works/combined-run.ts` | What the checks came to on a work's files together with the person's | `web/src/app/works/contract.yaml` |
| `web/src/app/works/copies-form.tsx` | The files each new work gets a copy of | `web/src/app/works/contract.yaml` |
| `web/src/app/works/decision-dialog.tsx` | The last question before a decision on a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/decisions.test.tsx` | What a person decides on a work, from the press to the answer | `web/src/app/works/contract.yaml` |
| `web/src/app/works/direct-list.tsx` | The permissions to write in the person's folder that are in force | `web/src/app/works/contract.yaml` |
| `web/src/app/works/done-dialog.tsx` | The question before a task is marked done over its checks | `web/src/app/works/contract.yaml` |
| `web/src/app/works/evidence.test.ts` | What counts as proven | `web/src/app/works/contract.yaml` |
| `web/src/app/works/evidence.ts` | How far each agreed line is proven by the checks that ran | `web/src/app/works/contract.yaml` |
| `web/src/app/works/file-facts.tsx` | What happened to one file of a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/files-messages.ts` | Bilingual words for the files of a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/findings.tsx` | What the record says of a result, what speaks against it first | `web/src/app/works/contract.yaml` |
| `web/src/app/works/grant-dialog.tsx` | Giving one agent leave to write in the person's folder for one work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/grant-messages.ts` | Bilingual words for giving that leave | `web/src/app/works/contract.yaml` |
| `web/src/app/works/held-messages.ts` | Bilingual words for why a result waits | `web/src/app/works/contract.yaml` |
| `web/src/app/works/held-notice.tsx` | Why a result waits, as a sentence with its files | `web/src/app/works/contract.yaml` |
| `web/src/app/works/held-word.ts` | Why a result waits, in the few words of a row | `web/src/app/works/contract.yaml` |
| `web/src/app/works/in-your-hands.test.tsx` | A work the person finishes themselves | `web/src/app/works/contract.yaml` |
| `web/src/app/works/in-your-hands.tsx` | Where the person goes on with a work they took over | `web/src/app/works/contract.yaml` |
| `web/src/app/works/index.ts` | The pieces other pages draw | `web/src/app/works/contract.yaml` |
| `web/src/app/works/judge.test.tsx` | Taking in a result nobody judged, in one visit | `web/src/app/works/contract.yaml` |
| `web/src/app/works/later-try.test.tsx` | A result that outlives a try that failed after it | `web/src/app/works/contract.yaml` |
| `web/src/app/works/later-try.tsx` | What an agent's last try did to the result from before it | `web/src/app/works/contract.yaml` |
| `web/src/app/works/line-note.tsx` | One note beneath the lines it is on | `web/src/app/works/contract.yaml` |
| `web/src/app/works/line-notes.test.tsx` | A note on a line, from the pointer to the agent | `web/src/app/works/contract.yaml` |
| `web/src/app/works/line-notes.ts` | The notes a person wrote on lines of a work's files | `web/src/app/works/contract.yaml` |
| `web/src/app/works/list-messages.ts` | Bilingual words for the list of works | `web/src/app/works/contract.yaml` |
| `web/src/app/works/made-ready.tsx` | That a result is the person's own | `web/src/app/works/contract.yaml` |
| `web/src/app/works/mode-choice.tsx` | Choosing where agents write for a project or one role | `web/src/app/works/contract.yaml` |
| `web/src/app/works/name-list.tsx` | The names a sentence points at | `web/src/app/works/contract.yaml` |
| `web/src/app/works/note-count.tsx` | How many notes wait on a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/note-words.ts` | The one text a work goes back to its agent with | `web/src/app/works/contract.yaml` |
| `web/src/app/works/noted-difference.tsx` | What changed in one file of a work, with the person's notes beneath its lines | `web/src/app/works/contract.yaml` |
| `web/src/app/works/noted-lines.tsx` | The lines a note is on, for where their file is not in view | `web/src/app/works/contract.yaml` |
| `web/src/app/works/notes-messages.ts` | Bilingual words for notes on lines | `web/src/app/works/contract.yaml` |
| `web/src/app/works/notes-to-send.tsx` | The notes that go back with a work, listed where it is sent | `web/src/app/works/contract.yaml` |
| `web/src/app/works/offered.ts` | What a person can do with a work where it stands | `web/src/app/works/contract.yaml` |
| `web/src/app/works/placed-notes.ts` | Where the lines of each note stand now | `web/src/app/works/contract.yaml` |
| `web/src/app/works/overrule.tsx` | Letting a result in over the checks that did not pass on it | `web/src/app/works/contract.yaml` |
| `web/src/app/works/project-path.ts` | A path of the repository as the project's folder names it | `web/src/app/works/contract.yaml` |
| `web/src/app/works/refusal-messages.ts` | Bilingual words for Core's refusals of a work's command | `web/src/app/works/contract.yaml` |
| `web/src/app/works/refusal.tsx` | A work's command that did not go through | `web/src/app/works/contract.yaml` |
| `web/src/app/works/reject-dialog.tsx` | Rejecting a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/remove-dialog.tsx` | Deleting a work's own copy | `web/src/app/works/contract.yaml` |
| `web/src/app/works/review-messages.ts` | Bilingual words for the review of a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/review-page.test.tsx` | What the review of a work says first | `web/src/app/works/contract.yaml` |
| `web/src/app/works/review-page.tsx` | One work's review page | `web/src/app/works/contract.yaml` |
| `web/src/app/works/rules-form.tsx` | The person's rules for a result that comes in without them | `web/src/app/works/contract.yaml` |
| `web/src/app/works/run-where.test.tsx` | Where an agent writes, as its own conversation says it | `web/src/app/works/contract.yaml` |
| `web/src/app/works/run-where.tsx` | Where one attempt's agent writes, above its conversation | `web/src/app/works/contract.yaml` |
| `web/src/app/works/send-back.tsx` | The words a work goes back to its agent with | `web/src/app/works/contract.yaml` |
| `web/src/app/works/setting-save.tsx` | The foot of a form of settings | `web/src/app/works/contract.yaml` |
| `web/src/app/works/settings-messages.ts` | Bilingual words for where a project's agents write | `web/src/app/works/contract.yaml` |
| `web/src/app/works/state-messages.ts` | Bilingual words for where a work stands | `web/src/app/works/contract.yaml` |
| `web/src/app/works/take-in.tsx` | Taking a work in from a place that has already shown its files | `web/src/app/works/contract.yaml` |
| `web/src/app/works/task-where.test.tsx` | Where a task's agent writes, as the task page says it | `web/src/app/works/contract.yaml` |
| `web/src/app/works/task-where.tsx` | Where a task's agent writes | `web/src/app/works/contract.yaml` |
| `web/src/app/works/typed-lines.ts` | The names a person typed, one on each line | `web/src/app/works/contract.yaml` |
| `web/src/app/works/unsent-words.tsx` | Words for a work's agent that it can no longer get | `web/src/app/works/contract.yaml` |
| `web/src/app/works/use-accept.ts` | Letting a result into the person's files | `web/src/app/works/contract.yaml` |
| `web/src/app/works/use-done.ts` | Marking a work's task done by the person's word | `web/src/app/works/contract.yaml` |
| `web/src/app/works/use-proofs.ts` | Everything the record holds for or against a result | `web/src/app/works/contract.yaml` |
| `web/src/app/works/use-setting-draft.ts` | One field of a setting while it is typed | `web/src/app/works/contract.yaml` |
| `web/src/app/works/use-stricter-now.ts` | Why a work waits in separate files although something else was chosen | `web/src/app/works/contract.yaml` |
| `web/src/app/works/use-work-command.ts` | One press as one command on a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/verdict.ts` | The one sentence a work's page opens with | `web/src/app/works/contract.yaml` |
| `web/src/app/works/waiting-words.ts` | The words that wait to go back to a work's agent | `web/src/app/works/contract.yaml` |
| `web/src/app/works/where-line.tsx` | Where an agent writes, in one line | `web/src/app/works/contract.yaml` |
| `web/src/app/works/where-words.ts` | Where an agent writes, in the words every page uses | `web/src/app/works/contract.yaml` |
| `web/src/app/works/where-messages.ts` | Bilingual words for where an agent writes | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-actions.tsx` | The decisions a person can take on a work | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-files.tsx` | The files a work changed | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-name.tsx` | What a work is called | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-settings.test.tsx` | Setting where a project's agents write | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-settings.tsx` | A project's settings for where its agents write | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-state-mark.tsx` | Draws where a work stands | `web/src/app/works/contract.yaml` |
| `web/src/app/works/work-state.ts` | Where a work stands, as a word with its icon | `web/src/app/works/contract.yaml` |
| `web/src/app/works/works-page.test.tsx` | Finding a work without its conversation | `web/src/app/works/contract.yaml` |
| `web/src/app/works/works-page.tsx` | A project's works in one list | `web/src/app/works/contract.yaml` |
| `web/src/app/works/wrote-outside-brief.tsx` | The first files an agent changed outside its folder, inside a row that leads to them all | `web/src/app/works/contract.yaml` |
| `web/src/app/works/wrote-outside.tsx` | The files an agent changed outside the folder it worked in | `web/src/app/works/contract.yaml` |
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
| `web/src/api/galaxy.ts` | The galaxy read | `web/src/app/galaxy/contract.yaml` |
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
| `web/src/app/galaxy/legend.tsx` | Counts that filter the galaxy by state or kind | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/outline.tsx` | List the project as a tree | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/open-link.tsx` | Link a node to its page | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/state-dot.tsx` | Show a state's colour | `web/src/app/galaxy/contract.yaml` |
| `web/src/test/galaxy-fixture.ts` | Sample galaxy projects | `web/src/app/galaxy/contract.yaml` |
| `web/src/test/composer.ts` | Shared session-ready composer fixtures | `web/src/app/conversation/contract.yaml` |
| `web/src/test/contract-fixtures.ts` | Sample daemon values typed against `schema.d.ts` | `web/src/test/fake-daemon.ts` |
| `web/src/test/fake-daemon.ts` | Route table of a fake one-project daemon, with Codex listed unconfigured or configured | `web/src/test/contract-fixtures.ts` |
| `web/src/test/fake-event-source.ts` | Test-only EventSource driven frame by frame | `web/src/stream/contract.yaml` |
| `web/src/test/fake-resize-observer.ts` | Test ResizeObserver resized by hand | `web/src/test/fake-daemon.ts` |
| `web/src/test/standing-fixtures.ts` | Readings of how the projects stand, for tests | `web/src/api/standing.ts` |
| `web/src/test/speech-fixtures.ts` | Speech providers as Core answers them, for tests | `web/src/api/speech.ts` |
| `web/src/test/test-app.tsx` | Test harness running the app over a fake daemon | `web/src/test/fake-daemon.ts` |
| `web/src/test/work-fixtures.ts` | A finished work with its checks, as Core answers it | `web/src/test/fake-daemon.ts` |
| `web/src/architecture.test.ts` | Enforces the frontend ownership ratchet | `docs/frontend/codebase/README.md` |
| `web/src/architecture.fixtures.ts` | Supplies in-memory architecture rejection cases | `web/src/architecture.test.ts` |
| `web/src/api/add-ons.ts` | Reads the add-ons Shadows ships, with their switch for each role | `web/src/api/contract.yaml` |
| `web/src/api/environment.ts` | Reads or changes what a project needs to run | `web/src/api/contract.yaml` |
| `web/src/api/task-label.ts` | A task's number as people read it | `web/src/api/contract.yaml` |
| `web/src/api/terminals.ts` | Reads or changes a project's terminals | `web/src/api/contract.yaml` |
| `web/src/stream/environment.ts` | Holds a project's environment stream while a component reads it | `web/src/stream/contract.yaml` |
| `web/src/app/command-palette/command-palette.tsx` | Goes anywhere by some words | `web/src/app/command-palette/command-palette.tsx` |
| `web/src/app/command-palette/index.ts` | Expose app/command-palette public capabilities | `web/src/app/command-palette/command-palette.tsx` |
| `web/src/app/command-palette/matching.ts` | Which texts hold the words a person typed | `web/src/app/command-palette/command-palette.tsx` |
| `web/src/app/command-palette/messages.ts` | Bilingual phrases for the command palette | `web/src/app/command-palette/command-palette.tsx` |
| `web/src/app/command-palette/palette-context.ts` | Shares whether the command palette is open, with its first words | `web/src/app/command-palette/provider.tsx` |
| `web/src/app/command-palette/provider.tsx` | Opens the command palette by its key from anywhere | `web/src/app/command-palette/provider.tsx` |
| `web/src/app/command-palette/use-found.ts` | What the open project holds for the words being searched | `web/src/app/command-palette/command-palette.tsx` |
| `web/src/app/command-palette/use-said.ts` | What was said in any conversation that holds the words being searched | `web/src/app/command-palette/command-palette.tsx` |
| `web/src/app/news/choice.ts` | What the person chose to be told of outside the window | `web/src/app/news/contract.yaml` |
| `web/src/app/news/in-front.ts` | Which places the person has in front of them, across tabs | `web/src/app/news/contract.yaml` |
| `web/src/app/news/index.ts` | Expose app/news public capabilities | `web/src/app/news/contract.yaml` |
| `web/src/app/news/ledger-store.ts` | Keeps the ledger where tabs change it one after the other | `web/src/app/news/contract.yaml` |
| `web/src/app/news/ledger.ts` | What this browser was already told | `web/src/app/news/contract.yaml` |
| `web/src/app/news/messages.ts` | Bilingual phrases for the news | `web/src/app/news/contract.yaml` |
| `web/src/app/news/news-watch.tsx` | Keeps the reading of every project alive behind any page | `web/src/app/news/contract.yaml` |
| `web/src/app/news/news-words.ts` | Tells a thing by its project with its kind alone | `web/src/app/news/contract.yaml` |
| `web/src/app/news/news.ts` | Which rows of the day are news, each under one lasting name | `web/src/app/news/contract.yaml` |
| `web/src/app/news/notifications-section.tsx` | The settings section for notifications | `web/src/app/news/contract.yaml` |
| `web/src/app/news/reach.ts` | Whether this browser can show a notification now | `web/src/app/news/contract.yaml` |
| `web/src/app/news/tab-sign.ts` | How many wait, said on the browser's tab | `web/src/app/news/contract.yaml` |
| `web/src/app/news/use-notifications.ts` | Shows what is new outside the window | `web/src/app/news/contract.yaml` |
| `web/src/app/shortcuts/index.ts` | Expose app/shortcuts public capabilities | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/keys.ts` | Every key the app answers, by name | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/messages.ts` | Bilingual phrases for the keys | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/next-waiting.ts` | Goes from one thing that waits to the one after it | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/provider.tsx` | Answers the keys that lead to what waits | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/shortcuts-context.ts` | Shares what the keys do with the menus that name them | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/shortcuts-dialog.tsx` | The list of every key | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/shortcuts/writing.ts` | Whether the keyboard belongs to something a person writes in | `web/src/app/shortcuts/contract.yaml` |
| `web/src/app/stop-all/index.ts` | Expose app/stop-all public capabilities | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/messages.ts` | Bilingual phrases for stopping everything | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/stop-all-button.tsx` | The button beside what works | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/stop-all-context.ts` | The way to the dialog, there only while something works | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/stop-all-dialog.tsx` | Names everything that works for the person to choose what stops | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/stop-all-provider.tsx` | Owns whether the dialog is open | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/stop-one.ts` | Stops one thing that works by the route of its kind | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/stop-all/use-stops.ts` | What was asked to stop, each once, with what became of it | `web/src/app/stop-all/contract.yaml` |
| `web/src/app/conversation/file-edits.ts` | The files a conversation's tool calls edited, one entry a file | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/session-details.tsx` | The open conversation at a glance in the side panel | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/session-edits.tsx` | The files this conversation edited, each opening to its edits | `web/src/app/conversation/contract.yaml` |
| `web/src/app/conversation/own-change.tsx` | Where a change the agent made apart stands on its card, with what the person does with it | `web/src/app/conversation/contract.yaml` |
| `web/src/app/design/open-point-words.ts` | What is open in the analysis or no longer fits the map, in the page's language | `web/src/app/design/contract.yaml` |
| `web/src/app/design/open-point-words.test.ts` | Every open point that Core writes has its words | `web/src/app/design/contract.yaml` |
| `web/src/app/design/analysis-view.tsx` | What each area of the analysis holds at a glance | `web/src/app/design/contract.yaml` |
| `web/src/app/design/decisions-view.tsx` | Every decision of the project, the open ones first | `web/src/app/design/contract.yaml` |
| `web/src/app/design/lessons-view.tsx` | What the project's stopped tasks taught it, each to be corrected or removed | `web/src/app/design/contract.yaml` |
| `web/src/app/design/lessons-view.test.tsx` | What the person can do with a lesson | `web/src/app/design/contract.yaml` |
| `web/src/app/design/lesson-messages.ts` | Bilingual phrases for a project's lessons | `web/src/app/design/contract.yaml` |
| `web/src/app/design/identity-board.tsx` | The project's identity shown as it looks | `web/src/app/design/contract.yaml` |
| `web/src/app/environment/command-text.ts` | A command as the one line a person types | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/environment-settings.tsx` | Edits what a project needs to run | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/index.ts` | Expose app/environment public capabilities | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/messages.ts` | Bilingual phrases for the environment | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/run-controls.tsx` | Start, restart or stop one command beside how it stands | `web/src/app/environment/run-panel.tsx` |
| `web/src/app/environment/run-panel.tsx` | The project's running commands in the side panel | `web/src/app/environment/run-panel.tsx` |
| `web/src/app/environment/secrets.tsx` | A project's secrets, named beside a field that only writes | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/secrets.test.tsx` | Which saved secrets the page warns about | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/waiting-setup.tsx` | A setup script an agent wrote, with the person's answer to it | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/environment/waiting-setup.test.tsx` | What each answer to that script sends | `web/src/app/environment/environment-settings.tsx` |
| `web/src/app/extensions/add-ons-page.tsx` | The add-ons Shadows ships, switched on for each role | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/extension-import.tsx` | Imports an extension from a folder or a repository | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/extension-list.tsx` | One kind of extension in the library | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/library-item.tsx` | The page of one library item with its trial | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/library-page.tsx` | The page of what a person imported into Shadows | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/library.tsx` | The library's tabs over its extensions | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/mcp-form.tsx` | Edits one MCP server | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/plugins-messages.ts` | Bilingual phrases for the library | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/trial-messages.ts` | Bilingual phrases for an item's trial | `web/src/app/extensions/contract.yaml` |
| `web/src/app/extensions/tried-line.tsx` | The words for what trying an item here gave | `web/src/app/extensions/contract.yaml` |
| `web/src/app/galaxy/messages.ts` | Bilingual phrases for the galaxy | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/galaxy/words.ts` | How each state, kind or link reads to a person | `web/src/app/galaxy/contract.yaml` |
| `web/src/app/home/ago.ts` | How long ago an instant was, in the chosen language | `web/src/app/home/today.tsx` |
| `web/src/app/home/change-row.tsx` | One thing that happened as a row that opens where it is read | `web/src/app/home/what-changed.tsx` |
| `web/src/app/home/changes-messages.ts` | Bilingual words for what changed since a visit | `web/src/app/home/what-changed.tsx` |
| `web/src/app/home/day-sections.tsx` | A day's lists in full | `web/src/app/home/feed.ts` |
| `web/src/app/home/feed.ts` | The one reading of every project as the lists the pages draw | `web/src/api/standing.ts` |
| `web/src/app/home/finished-section.tsx` | The runs that ended lately, told by no other list | `web/src/app/home/feed.ts` |
| `web/src/app/home/follow-projects.tsx` | Follows every project's events while a page shows how they stand | `web/src/stream/contract.yaml` |
| `web/src/app/home/index.ts` | Expose app/home public capabilities | `web/src/app/home/today.tsx` |
| `web/src/app/home/new-since.tsx` | How much is new in a project since its last visit, in one line | `web/src/app/home/last-look.ts` |
| `web/src/app/home/permission-choice.tsx` | Answers a permission beside its row, this one time only | `web/src/app/home/rows.tsx` |
| `web/src/app/home/place.ts` | The exact address where a thing is answered or read | `web/src/api/standing.ts` |
| `web/src/app/home/last-look.ts` | When the person last looked at each project, kept in this browser | `web/src/api/recent.ts` |
| `web/src/app/home/project-card.tsx` | One project as a card with the ways into it | `web/src/app/home/projects-page.tsx` |
| `web/src/app/home/project-cards.tsx` | The projects as cards in the order they need the person | `web/src/app/home/projects-page.tsx` |
| `web/src/app/home/projects-page.tsx` | The page of every project | `web/src/app/home/projects-page.tsx` |
| `web/src/app/home/projects-page.test.tsx` | Where each project is, in words, order, filter | `web/src/app/home/projects-page.tsx` |
| `web/src/app/home/row-return.ts` | Comes back to the row a person left by | `web/src/app/home/rows.tsx` |
| `web/src/app/home/rows.tsx` | Each thing a day holds as a row that opens where it is dealt with | `web/src/app/home/feed.ts` |
| `web/src/app/home/section.tsx` | One titled block of a glance page | `web/src/app/home/today.tsx` |
| `web/src/app/home/standing-line.tsx` | What a reading of the projects is worth: under way, failed, in part, old, all clear | `web/src/app/home/feed.ts` |
| `web/src/app/home/standing-mark.tsx` | How something stands as a small mark beside its name | `web/src/app/home/feed.ts` |
| `web/src/app/home/standing-words.ts` | The word, icon, tone of each way something can stand | `web/src/app/task-state.ts` |
| `web/src/app/home/start-lists.tsx` | The day under a new session's box | `web/src/app/start-page.tsx` |
| `web/src/app/home/start-place.ts` | Whether Start's box stands high, over rows to read | `web/src/app/start-screen.tsx` |
| `web/src/app/home/today.tsx` | The day's page at `/today` | `web/src/app/home/today.tsx` |
| `web/src/app/home/visit.ts` | One visit to a project, from its last look to the next | `web/src/app/home/last-look.ts` |
| `web/src/app/home/what-changed.tsx` | What came to a project since the person last looked | `web/src/app/home/last-look.ts` |
| `web/src/app/home/what-changed.test.tsx` | What a visit tells, with when the last look moves | `web/src/app/home/last-look.ts` |
| `web/src/app/home/where.ts` | Where a project is, with its next step | `web/src/api/recent.ts` |
| `web/src/app/home/where-lines.tsx` | Draws where a project is in three short lines | `web/src/app/home/where.ts` |
| `web/src/app/home/where-messages.ts` | Bilingual words for where a project is | `web/src/app/home/where.ts` |
| `web/src/app/panels/changes-panel.tsx` | What changed in the project's files | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/conversation-slot.tsx` | The place in a tab that the open conversation fills | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/executors-panel.tsx` | The project's executor runs in the side panel | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/file-list.tsx` | The project's files as a tree to choose from | `web/src/app/panels/files-panel.tsx` |
| `web/src/app/panels/file-tree.ts` | The project's file list as the rows of a tree | `web/src/app/panels/file-list.tsx` |
| `web/src/app/panels/files-panel.tsx` | The project's files beside the page: the list, or the open file | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/files-state.ts` | What the files panel keeps for a session | `web/src/app/panels/files-panel.tsx` |
| `web/src/app/panels/folder-branch.tsx` | Where the project's folder stands in git | `web/src/app/panels/changes-panel.tsx` |
| `web/src/app/panels/folder-changes.tsx` | The folder's files that are not committed | `web/src/app/panels/changes-panel.tsx` |
| `web/src/app/panels/unsaved-notice.tsx` | Says that a file left with unsaved text is kept, not saved | `web/src/app/panels/panels-provider.tsx` |
| `web/src/app/panels/use-fresh-folder.ts` | Reads the project's folder again after something may have written there | `web/src/app/panels/files-panel.tsx` |
| `web/src/app/panels/what-for-link.tsx` | The way from a file to what the project knows about it | `web/src/app/panels/files-panel.tsx` |
| `web/src/app/panels/index.ts` | Expose app/panels public capabilities | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/layouts.ts` | The side panel's layout of each session, kept in this browser | `web/src/app/panels/panels-provider.tsx` |
| `web/src/app/panels/messages.ts` | Bilingual phrases for the side panel | `web/src/app/panels/panel-dock.tsx` |
| `web/src/app/panels/mockups-panel.tsx` | The Designer's mockups in the side panel | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/panel-divider.tsx` | Resizes the side panel by pointer or keyboard | `web/src/app/panels/panel-dock.tsx` |
| `web/src/app/panels/panel-dock.tsx` | The side panel beside a project's page | `web/src/app/panels/panel-dock.tsx` |
| `web/src/app/panels/panel.ts` | What a side panel is | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/panels-context.ts` | Shares the side panel's state | `web/src/app/panels/panels-provider.tsx` |
| `web/src/app/panels/panels-provider.tsx` | The side panel's state for the page that is open | `web/src/app/panels/panels-provider.tsx` |
| `web/src/app/panels/plan-list.tsx` | The project's plans to pick from in the side panel | `web/src/app/panels/plan-panel.tsx` |
| `web/src/app/panels/plan-panel.tsx` | The Plan tab of the side panel | `web/src/app/panels/panel.ts` |
| `web/src/app/panels/plan-side-panel.tsx` | One plan version in the side panel, as a graph | `web/src/app/panels/plan-panel.tsx` |
| `web/src/app/panels/registry.ts` | The side panels the shell offers, in order | `web/src/app/panels/panel.ts` |
| `web/src/app/project/messages.ts` | Bilingual phrases for a project's pages | `web/src/app/project/pages.ts` |
| `web/src/app/project/overview.tsx` | A project at a glance | `web/src/app/project/overview.tsx` |
| `web/src/app/project/page-frame.tsx` | The frame every page of a project sits in | `web/src/app/project/page-frame.tsx` |
| `web/src/app/project/pages.ts` | The one list of a project's pages | `web/src/app/project/pages.ts` |
| `web/src/app/project/plan-progress.tsx` | How much of one plan is done | `web/src/app/project/plan-progress.tsx` |
| `web/src/app/project/stage-track.tsx` | How far a project's design has come | `web/src/app/project/stage-track.tsx` |
| `web/src/app/project/new-session.tsx` | A project's new conversation over its first steps | `web/src/app/project/new-session.tsx` |
| `web/src/app/project/first-steps.tsx` | The two ways to start in a folder that already holds work | `web/src/app/project/first-steps.tsx` |
| `web/src/app/project/first-steps.test.tsx` | Starting in a folder that already holds work | `web/src/app/project/first-steps.tsx` |
| `web/src/app/project/first-steps-messages.ts` | Bilingual words of the first steps | `web/src/app/project/first-steps.tsx` |
| `web/src/app/project/unbegun-folder.ts` | Whether nothing was begun in a folder that holds files | `web/src/app/project/first-steps.tsx` |
| `web/src/app/project/tasks-page.tsx` | The tasks of every open plan in one list | `web/src/app/project/tasks-page.tsx` |
| `web/src/app/core-words.ts` | What Core or a thing that ships with it says in English only, in the page's language | `web/src/app/core-words.ts` |
| `web/src/app/core-words.test.ts` | Every add-on or skill that ships has its words | `web/src/app/core-words.ts` |
| `web/src/app/flow-words.ts` | What the parts of a drawing are called for a person who hears it | `web/src/app/flow-words.ts` |
| `web/src/app/setting-names-messages.ts` | Bilingual phrases for the names Core sends in English | `web/src/app/setting-names.ts` |
| `web/src/app/setting-names.ts` | Core's stage, mode, role or effort in the chosen language | `web/src/app/setting-names.ts` |
| `web/src/app/settings/section-labels.ts` | What a settings section is called in the chosen language | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/advanced.tsx` | Resets this browser's own layout beside the daemon's address | `web/src/app/settings/contract.yaml` |
| `web/src/app/settings/sections/clis.tsx` | The command lines Shadows runs agents on | `web/src/app/settings/contract.yaml` |
| `web/src/app/shell/breadcrumbs.tsx` | Where the open page is, as a path to climb | `web/src/app/shell/top-bar.tsx` |
| `web/src/app/shell/messages.ts` | Bilingual phrases for the shell | `web/src/app/shell/top-bar.tsx` |
| `web/src/app/shell/shell.tsx` | The frame every screen sits in | `web/src/app/shell/shell.tsx` |
| `web/src/app/shell/sidebar-context.ts` | Shares whether the sidebar shows beside the page | `web/src/app/shell/shell.tsx` |
| `web/src/app/shell/top-bar-context.ts` | Shares the middle of the top bar with the open page | `web/src/app/shell/top-bar.tsx` |
| `web/src/app/shell/top-bar.tsx` | The one bar over every page | `web/src/app/shell/top-bar.tsx` |
| `web/src/app/sidebar/archived-threads.ts` | Which conversations this browser keeps put away | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/capabilities-nav.tsx` | What the agents can use, by where it comes from | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/executor-list.tsx` | The project's executor runs, the running ones first | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/nav-item.tsx` | A sidebar row that opens to more rows | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/sidebar/project-switcher.tsx` | Button beside the open project's name that goes to another | `web/src/app/sidebar/contract.yaml` |
| `web/src/app/start-page.tsx` | New session on the project last worked in, over what needs the person | `web/src/app/start-page.tsx` |
| `web/src/app/tasks/split-dialog.tsx` | Divides one task into parts before the split is saved | `web/src/app/tasks/contract.yaml` |
| `web/src/app/tasks/split-panel.tsx` | How a task is divided, on its own page | `web/src/app/tasks/contract.yaml` |
| `web/src/app/terminal/index.ts` | Expose app/terminal public capabilities | `web/src/app/terminal/terminal-panel.tsx` |
| `web/src/app/terminal/messages.ts` | Bilingual phrases for the terminal | `web/src/app/terminal/terminal-panel.tsx` |
| `web/src/app/terminal/screen.tsx` | One terminal on the screen, over its socket | `web/src/app/terminal/screen.tsx` |
| `web/src/app/terminal/terminal-panel.tsx` | The project's terminals in the side panel | `web/src/app/terminal/terminal-panel.tsx` |

## The shell

Every page sits in one frame: the sidebar, the page under one top bar, and the side panel beside it. The
sidebar is the app's only list of places; there is no second rail of its parts. The first page, `/`, is a new
session; the day's dashboard is `/today`.

- `app/shell/`: the frame, and the top bar with its breadcrumb. The button that brings a hidden sidebar back
  is in that bar.
- `app/sidebar/`: the workspace menu, the main destinations, the pinned conversations, a group per project or
  agent, and the person's menu. Pinned and archived conversations live in this browser
  (`pinned-threads.ts`, `archived-threads.ts`).
- `app/project/`: a project's pages. A page is one entry in `pages.ts`: the sidebar, the breadcrumb, the
  page's heading and the palette all read it.
- `app/home/`: the day's page, the projects page, and what stands under a new session's box. **How every
  project stands is one reading** (`api/standing.ts`); `feed.ts` turns it into the lists, the marks and the one
  count, and nothing else decides what waits.
- `app/panels/`: the side panel on every project page. **A new panel is one entry in `registry.ts`**;
  `panel.ts` says what an entry is. A panel only the open conversation can fill (its details, its edits, a
  subagent) is drawn by the conversation into the shell's tab through `PanelContent`. A conversation given no
  layout of its own starts with its project's.
- `app/editor/`: one file of the project, open in the files panel. **A page that shows a path draws it with
  `FilePath` or `OpenFileButton`** (`app/file-path.tsx`); the panels' provider answers the press.
- `app/command-palette/`: Ctrl/Cmd+K goes to any page, conversation, plan, project, panel or setting by name, to a
  task, decision, file or symbol of the open project (`use-found.ts`), and to a message of any conversation by its
  words (`use-said.ts`). **What arrives late goes below what is drawn**, and a source that could not be read is named.
- `app/news/`: what a person in another window learns: the count on the tab, and the notifications they turn on.
- `app/shortcuts/`: the keys that lead to what waits. **A key the app answers is named in `keys.ts`**, wherever
  it is answered; the list, the palette and the account menu read it there.
- `app/stop-all/`: names everything that works, then stops what the person left chosen, each by its own route.

Core sends its stages, modes, roles and efforts by id with an English name. `app/setting-names.ts` is the one
place that says them in another language; an id it does not know keeps Core's words, and a model's name is
never translated. What ships with it in English, by id (add-ons, bundled skills), and the fixed sentences it sends with no id
beside them go through `app/core-words.ts`; a sentence it does not know stays as it came. A drawing names its
parts through `app/flow-words.ts`.
