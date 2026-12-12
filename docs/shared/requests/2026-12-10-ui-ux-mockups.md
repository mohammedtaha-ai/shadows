# UI/UX design sessions and mockups

**Status:** accepted for implementation by Mohammed on 2026-12-10.

## Need

1. After registration, people using Claude can optionally install the UI/UX agent definition at `.claude/agents/ui-ux.md` in the project. Installation requires consent and remains available in settings. Starting the Claude designer requires the configured project agent. Skip keeps Codex available and allows Claude setup later.
2. Once the person and Planner agree on the existing Screens to design, the Planner offers a card naming their revisions. Start opens a fresh linked design conversation on the configured Claude or Codex harness selected by the person, with its own history and grant, whether the Planner uses Claude or Codex. The sidebar nests it under the Planner. Reopening the offer returns the same child.
3. The designer reads the selected Screen revisions and saves a portable preview with optional local interactions and source files. The person reviews draft revisions in the **Mockups** tab in the conversation Side Panel, tries interactions, asks for revisions in chat and approves an exact revision. The project state page also provides a **Mockups** section with links to the related Screens and their exact revisions.
4. The person and Planner settle Screen behavior before design approval. With the approved revision available, they write the Task’s project-specific implementation details and checks. The executor reads the approved design files referenced by its attempt and implements the written contract using the project’s stack. The person can reopen the exact design from the task or attempt.

## Boundaries for the first release

- The selected designer uses its own instructions and available design skills. Shadows supplies the screen scope and managed save destination. Claude uses the project-local `.claude/agents/ui-ux.md` definition and its Claude configuration. Codex receives the Shadows-managed role described below. Authorship and the target application framework are independent.
- Core resolves the storage root from the daemon's configured data directory. On a Windows installation using `%LOCALAPPDATA%\Shadows` as its data directory the layout is `projects/<project-id>/visualizations/<mockup-id>/v<revision>/`. IDs drive storage and the UI shows the project's name. Core stores immutable HTML/CSS/assets on disk, with their manifest, digests, origin and approval in SQLite.
- Keep one mockup per Screen, with named regions such as `router-status` and immutable revisions. Alternate states may use separate HTML pages. Provide `index.html`, local CSS, SVG, PNG, JPEG or WebP and optional inline or bundled browser-ready JavaScript (`.js` or `.mjs`). For a single image export, Shadows can generate `index.html` within the same 16 files and 512 KiB decoded limit. Standalone SVG needs the SVG XML namespace. Attach UTF-8 source in any language alongside the preview. Compile frameworks and bundle imports before saving.
- Open each page with scripts disabled. **Run JavaScript** enables local interactions with sample data in an isolated frame. Keep forms visible while blocking submissions, external dependencies, network requests and parent access. **Stop JavaScript**, reload and switching pages or revisions restore the initial static view. Opening the HTTP preview directly never enables scripts.
- Designs and repository code have separate write paths. The UI/UX session can save drafts for its selected project screens. A person approves a design revision. Plans validate pins and capture them for attempts. Existing runtime permissions still govern executor commands and source writes.

Shadows links the sessions across providers. The person can speak directly to the designer. The parent Planner can send follow-ups to its own child and page through the child’s visible transcript, including the person’s messages. The designer can report back to its parent with a link to the source entry. Messages retain the sender’s identity. Verify both crossed provider pairs with the installed adapters.

## Codex designer configuration

Ship a ready-to-use UI/UX role prompt and starter skills for screen layout and UI states. In Project settings → Codex UI/UX designer, the person can inspect the defaults, add or clear project instructions, add skills and MCP servers through the extension library, and choose which are enabled for this designer. Show other extension types, such as plugins, according to Codex capabilities. Keep the designer's choices separate from the Planner's. Preserve the designer's access to its provider's supported native skills.

Resolve the saved settings at the next session opening, including resume, and show when changes take effect. The designer receives the base role and project additions as instructions, the selected skills as usable skill content, and enabled MCP servers as callable tools. Expose unsupported items with a reason. A fresh project can design with the bundled defaults alone.

## Proposed interfaces

All HTTP writes carry `command_id`. Core returns the same recorded result on replay with equal inputs, and refuses changed inputs under the same ID.

| Surface | Input and result |
|---|---|
| `GET /api/projects/{id}/agent-setup` | `{status: "pending" \| "installed" \| "skipped" \| "conflict", path: string}`. Path is relative to the project. |
| `PUT /api/projects/{id}/agent-setup` | `{command_id, action: "install" \| "skip"}` → same status. An existing different file is reported as conflict. |
| Planner MCP `design_session_offer` | `{command_id, screens: [{id, revision}]}` → persisted offer `{offer_id, parent_thread_id, screens}`. Source thread and project come from the grant. Tool output is shown as a card and history can reopen the same offer. |
| `POST /api/projects/{id}/threads/{parent}/design-sessions` | `{command_id, offer_id, designer_harness}` → the child `PlanningThread`. Project thread summaries add optional `design_parent_thread_id`; the child is also addressable through normal thread detail and entries. |
| Linked-session MCP | Parent grant sends to or reads entries from its linked child. Child grant reports to its own parent. Writes use command IDs. Direct user turns share the child conversation. |
| Designer MCP `mockup_targets`, `mockup_save` | Targets returns each exact offered Screen with `expected_revision`, the current mockup number across all revisions of that Screen. Use it for Save even when the current offer has no visible drafts. Save takes `{command_id, screen: {id, revision}, expected_revision, files, regions}`. `expected_revision: 0` creates the first draft. Each file is `{path, encoding: "utf8" \| "base64", content}`. Raster files must decode in the declared format within a 128 MiB allocation budget per image. Each region is `{id, label, page}` and must match a unique `data-mockup-region` on its HTML page. Save returns metadata. |
| `GET /api/projects/{id}/mockups` | List metadata with optional `screen_id` or `design_thread_id` filter and bounded cursor paging. `GET /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}` reads one exact revision. |
| `GET /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/preview?file=index.html` | Return static, self-contained HTML rendered inside the isolated iframe. `file` names a manifest HTML page. |
| `POST /api/projects/{id}/mockups/{mockup_id}/revisions/{revision}/approve` | `{command_id, expected_screen_revision}` → exact approved metadata. A newer mockup draft preserves the selection. If the underlying Screen changed, return a stale-revision conflict, keep the draft readable, and route the person back to planning for an offer on the current Screen. |
| Planner and Designer MCP `mockup_list`, `mockup_file` | List revision metadata and read a verified file by `{mockup_id, revision, path}`. Scope the Planner to its project and the Designer to its offered Screen revisions. The person opens the stored revision through the preview. Executor grants have neither tool. |
| Executor MCP `task_mockup_file` | Read one manifest file by `{mockup_id, revision, path}` if that exact revision is pinned to the saved attempt under the grant. The attempt brief supplies the pin and file references. The tool returns verified bytes on demand. |

`MockupRevision` includes `mockup_id`, `revision`, `screen_id`, `screen_revision`, `design_thread_id`, `created_at`, `approved_at` (nullable), `entry_file`, `regions` and files with relative path, type, byte count and SHA-256. Preview routes use project identity plus exact revision. API metadata carries neither filesystem roots nor document contents. Use existing error envelopes for unknown/cross-project targets, invalid inputs, stale revisions and storage failures.

A `TaskContract.mockups` entry records `mockup_id`, `revision`, `screen_id`, `screen_revision` and optional named regions. An empty region list covers the whole Screen. The Planner writes stack-specific files, components, tokens, interactions, accessibility and acceptance checks in the Task. Capture these written requirements and the pin for the attempt. The attempt can read the pinned files through `task_mockup_file`. Source bytes stay out of task and prompt context. For example, the same status indicator can be implemented with an existing React component or a Flutter widget.

## Plans for review

- [Core implementation plan](../../backend/plans/2026-12-10-ui-ux-mockups.md)
- [Web implementation plan](../../frontend/plans/2026-12-10-ui-ux-mockups.md)
