# UI/UX design sessions and mockups

**Status:** asked. Draft for Mohammed's review. The owner and interface choices below are proposals for this feature.

## Need

1. After project registration, offer to install the bundled UI/UX agent file in the project's `.claude/agents/` folder. A person approves the filesystem write. Skipping preserves access to project settings, where the offer remains available. Existing projects can use the same settings action.
2. When the person and Planner have settled which existing Screens to design, the Planner offers a card in that conversation. The card names the selected screens and opens a separate, interactive Claude Code conversation after the person clicks **Start UI/UX design session**. The sidebar nests it under the original Planner. Each offer opens at most one child. A later offer can start a different design session.
3. The designer reads the selected screen revisions and saves static HTML/CSS and optional local raster assets. The person reviews draft revisions in a **Mockups** tab in the existing conversation Side Panel, asks for revisions in chat, and approves an exact revision with the UI. The project state page also provides a **Mockups** section, with links to the related Screens and their exact revisions.
4. The Planner and the person define the React work in a draft task contract. The Planner pins the approved mockup revision and the relevant named regions. The executor reads the saved files separately from its brief and implements the written React behavior. Use the normal plan approval and task execution flow. For a screen already built, adopt the design in a new or revised draft task according to the existing plan lifecycle.

## Boundaries for the first release

- An installed agent profile pairs a project-local, reusable `.claude/agents/ui-ux.md` with a managed Shadows session. Use the existing Claude ACP session path with an explicit UI/UX prompt and tool policy derived from the shipped profile. The parent can use Claude or Codex. The child uses Claude Code.
- Core resolves the storage root from the daemon's configured data directory. On a Windows installation using `%LOCALAPPDATA%\Shadows` as its data directory the layout is `projects/<project-id>/visualizations/<mockup-id>/v<revision>/`. IDs drive storage and the UI shows the project's name. Core stores immutable HTML/CSS/assets on disk, with their manifest, digests, origin and approval in SQLite.
- First release bundles one UI/UX role and supports one mockup per screen. A mockup can have several named regions, such as `router-status`, and several revisions. Pages that depict alternate states can use separate HTML files in the same revision. The format is static HTML/CSS with locally embedded PNG, JPEG or WebP. A preview runs in an isolated iframe with no scripts, network calls, form submissions or access to the parent. The agent emits a complete bundle per revision (up to 16 files, 512 KiB decoded total, including `index.html`).
- Designs and repository code have separate write paths. The UI/UX session can save drafts for its selected project screens. A person approves a design revision. Plans validate pins and capture them for attempts. Existing runtime permissions still govern executor commands and source writes.

## Proposed interfaces

All HTTP writes carry `command_id`. Core returns the same recorded result on replay with equal inputs, and refuses changed inputs under the same ID.

| Surface | Input and result |
|---|---|
| `GET /api/projects/{id}/agent-setup` | `{status: "pending" \| "installed" \| "skipped" \| "conflict", path: string}`. Path is relative to the project. |
| `PUT /api/projects/{id}/agent-setup` | `{command_id, action: "install" \| "skip"}` → same status. An existing different file is reported as conflict. |
| Planner MCP `design_session_offer` | `{command_id, screens: [{id, revision}]}` → persisted offer `{offer_id, parent_thread_id, screens}`. Source thread and project come from the grant. Tool output is shown as a card and history can reopen the same offer. |
| `POST /api/projects/{id}/threads/{parent}/design-sessions` | `{command_id, offer_id}` → the child `PlanningThread`. Project thread summaries add optional `design_parent_thread_id`; the child is also addressable through normal thread detail and entries. |
| Designer MCP `mockup_targets`, `mockup_save` | Targets returns exact offered Screens. Save takes `{command_id, screen: {id, revision}, expected_revision, files, regions}`. `expected_revision: 0` creates the first draft. Each file is `{path, encoding: "utf8" \| "base64", content}`. Each region is `{id, label, page}` and must match a unique `data-mockup-region` on its HTML page. Save returns metadata. |
| `GET /api/projects/{id}/mockups` | List metadata with optional `screen_id` or `design_thread_id` filter and bounded cursor paging. `GET /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}` reads one exact revision. |
| `GET /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/preview?file=index.html` | Return static, self-contained HTML rendered inside the isolated iframe. `file` names a manifest HTML page. |
| `POST /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/approve` | `{command_id, expected_screen_revision}` → metadata with recorded approval time. A newer design draft does not change which revision this button approves. A changed screen revision requires a new matching design draft before approval. |
| MCP `mockup_list`, Designer MCP `mockup_file` | List takes optional `screen_id` and cursor. The Planner can list project metadata before `plan_edit`. The Designer lists the offered screen scope and can reopen an exact source file in that scope with `{mockup_id, revision, path}` after resuming. |
| Executor MCP `task_mockup_file` | `{mockup_id, revision, path}` → one file from that executor's captured pins. Text files return UTF‑8 and supported images return image content. The tool resolves the file from the saved bundle on disk. |

`MockupRevision` includes `mockup_id`, `revision`, `screen_id`, `screen_revision`, `design_thread_id`, `created_at`, `approved_at` (nullable), `entry_file`, `regions` and files with relative path, type, byte count and SHA-256. Preview routes use project identity plus exact revision. API metadata carries neither filesystem roots nor document contents. Use existing error envelopes for unknown/cross-project targets, invalid inputs, stale revisions and storage failures.

A `TaskContract.mockups` entry contains `mockup_id`, `revision`, `screen_id`, `screen_revision` and optional `regions`. An empty region list means the whole referenced screen. Task authors supply the matching existing screen pin, React file and scope, named components/tokens, responsive rules, UI states, accessibility, and acceptance/checks where applicable. Files are visually inspectable from the Side Panel and accessible separately through the executor read tool. The attempt brief carries the reference and written implementation rules.

## Plans for review

- [Core implementation plan](../../backend/plans/2026-12-10-ui-ux-mockups.md)
- [Web implementation plan](../../frontend/plans/2026-12-10-ui-ux-mockups.md)
