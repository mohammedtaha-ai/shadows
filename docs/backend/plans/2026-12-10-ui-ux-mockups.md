# UI/UX design sessions and mockups Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans inline, or superpowers:subagent-driven-development if Mohammed chooses delegation. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Open an independent Claude or Codex designer using its available skills, preserve an exact preview for the person and Planner, and hand written Screen and Task requirements to the executor.

**Architecture:** AppCore wires Projects (Claude project agent), Threads (parent and harness identity), Turns (Planner offers), Harness and Grants (session policy), Design (screen-linked revisions, files and preview), Plans and Runs (frozen task and attempt contracts). HTTP and MCP translate owner calls.

**Tech Stack:** Rust, SQLx/SQLite, Axum, rmcp, the existing Claude and Codex harnesses, and the project journal.

**Spec:** [Draft shared request](../../shared/requests/2026-12-10-ui-ux-mockups.md).

**Status:** Approved for implementation. [Web companion plan](../../frontend/plans/2026-12-10-ui-ux-mockups.md).

## Global Constraints

- Opening a child, installing the Claude project agent and approving a revision each require a replayable person action. Codex starts with its Shadows configuration. Claude starts with the registered project’s configured UI/UX agent.
- Store immutable bundles under the daemon data directory. Accept static HTML/CSS and PNG, JPEG or WebP, up to 16 files and 512 KiB decoded per revision. The entry file is `index.html`.
- An approved pin identifies the source for the person and Planner. Executors receive the written Screen and Task requirements and can read manifest files for exact pins in the saved attempt. Preserve JSON and fingerprints of existing briefs without pins.
- Service stores are private. Preserve the AppCore dependency direction. Update changed contracts and code maps in each implementation commit. Generate OpenAPI with the existing test generator.
- Use the existing workspace build cache. Schedule tasks in the stages files after approval of this plan and acceptance of the shared request.

## Review Focus

1. A registered folder already has a custom agent or a redirected `.claude` directory. Preserve the existing files and return a conflict. Task 1.
2. An offer is replayed with a new browser request ID, the parent disappears, or a selected screen changes before Start. Keep one child per offer, and refuse stale and removed targets. Task 2.
3. Draft publication is interrupted between publishing files and committing metadata, or an approved file is later missing or changed on disk. Recover a replay without publishing a second revision and report unreadable or altered bytes explicitly. Task 3.
4. A generated preview contains network URLs, unsafe markup, or paths that resolve outside its own bundle. Refuse invalid file names and keep preview effects inside its isolated static frame. Task 3.
5. A task pins v2. A newer design or Screen revision arrives before an executor restarts. The saved attempt retains its written scope and v2 provenance. Its grant can read manifest files for v2 through the attempt tool and has no general design inventory. Task 4.

## Code inspected and ownership

| Responsibility | Existing path to reuse | Work proposed |
|---|---|---|
| Install into a project folder | `core-projects/src/directory.rs`, project registration through `core-project-lifecycle`, existing replay contract | One Projects command after registration. The project-local file follows the same agent definition form as `.claude/agents/masada.md`. |
| Create and run a conversation | `core-threads` creation and listings, `core-harness/src/setup.rs`, `shadows-agent/src/acp/session.rs`, project/thread HTTP routes | Explicit design role and parent reference. The native fork currently copies entries and the old session, so this feature creates a fresh session with the existing conversation transport. |
| Show a Planner action | `core-turns` typed cards, current Planner grant, and ordinary conversations API | Durable offer naming screen versions. The browser can reopen it after refresh. |
| Own revisions | `core-design/src/elements.rs` and private stores, `Design::element_in` | Store mockup revisions separately from the Screen record, with references to exact Screen revisions. |
| Persist files | `shadows/src/config.rs::data_dir`, AppCore startup, managed file handling in `core-extensions` and attachments as patterns | Inject the configured data root into Design. Design resolves its own filesystem paths and serves only its revision manifest. |
| Bind and deliver | `core-plans/src/task_contract.rs`, `store/edit.rs`, `store/task_context.rs`, `core-runs/src/brief.rs` | Validate exact pins and freeze the written implementation requirements for an attempt. |

**Provider behavior.** Start records the person's selected designer harness independently of the Planner. Each child has its own provider session, skills, grant and history. Shadows routes messages and reads visible entries by the stored parent-child relationship across providers. Reopen resumes the recorded child.

**Codex integration check.** Project-scoped Codex roles use `.codex/agents/*.toml`. The current managed app-server launch disables multi-agent and marks the project untrusted (see `crates/shadows-agent/contract.yaml`, `CodexProgram::process_spec`). Creating a role file alone does not establish that the managed designer loads it. In Task 2, verify how an explicitly selected UI/UX role and its skills reach a fresh managed thread under that launch policy. Verify the role through its actual instructions and behavior on resume. Keep the parent-child link and message delivery in Shadows so a Claude parent can reach the same Codex designer.

## Task 1 · Configure the Codex designer and install the Claude project agent

**Implemented** in 79e87751. See [stages](../stages.md) for outstanding acceptance.

- [ ] For Codex, ship the designer prompt and versioned starter skills with the application. Make the bundled defaults available even when the optional library is empty. Extend Instructions to own project instructions scoped to the designer and Extensions to own its project-scoped switches. Keep existing Planner settings and migration defaults intact. Expose the role-scoped settings through the existing instructions and extension adapter patterns, including command replay, generated schema and owner contracts.
- [ ] In Task 2, have Harness assemble the base prompt plus saved designer instructions for Codex, resolve bundled and enabled skills, and configure enabled MCP servers alongside the scoped Shadows tools. Reuse extension resolution and its tool policies. Implement the designer's Codex opening under its own scoped configuration. Check actual skill content and tool discovery on Codex. Compare settings on resume and apply changes once, preserving the child history. Surface incompatible extensions in the settings response.
- [ ] Exercise defaults, added and cleared instructions, skill import and enablement, MCP addition and removal, persistence across reopen, and isolation from a second project and its Planner. On the real Codex adapter, have the designer follow a distinctive custom instruction, use a selected skill and invoke a configured fixture MCP tool.

**Files**

- Create `crates/core-projects/assets/ui-ux.md`, `crates/core-projects/src/agent_setup.rs`, `crates/core-projects/src/store/agent_setup.rs`, `crates/core-db/migrations/0090_project_agent_setup.sql` and `crates/shadows/tests/project_agent_setup.rs`.
- Create `crates/core-instructions/src/designer.rs`, its compiled role and skill files in `assets/ui-ux/`, and `0091_codex_designer_settings.sql`. Modify the Instructions store, Extensions holder and toggles, matching HTTP adapters and `planner_switches.rs` integration tests.
- Modify the Projects module exports/contract, `crates/shadows-http/src/project.rs`, `src/routes/core.rs` and HTTP contract, the OpenAPI snapshot/inventory, and the backend code map.

**Interfaces**

- `Projects::agent_setup(&self, project: &ProjectId) -> Result<AgentSetup, ProjectsError>`.
- `Projects::set_agent_setup(&self, command_id: String, project: &ProjectId, action: AgentSetupAction) -> Result<AgentSetup, ProjectsError>`.
- The installed `.claude/agents/ui-ux.md` is the Claude designer role. Select that named project agent in the managed Claude session and verify its instructions and native skill/tool settings take effect on start and resume. If missing or conflicting, direct the person to setup. Apply the Shadows-managed prompt and extension settings only to Codex.
- `AgentSetup { status, path }` and `AgentSetupAction { Install, Skip }` follow the shared request. Use the existing project error type and mapping.
- `GET/PUT /api/projects/{id}/codex-designer-instructions` reads defaults and saves a separate version of additions. `GET /api/projects/{id}/codex-designer-extensions` lists skill and MCP choices and unsupported plugins. `PUT /api/projects/{id}/codex-designer-extensions/{kind}/{item}` toggles one choice.

- [ ] **Add the route tests.** `registration_and_skip_leave_dot_claude_untouched` asserts status `pending` after registration and `skipped` after Skip, with absent `.claude`. `install_replays_and_preserves_an_existing_agent` asserts identical file bytes on replay, `COMMAND_CONFLICT` for changed replay input, and that an existing different `ui-ux.md` or redirected parent remains untouched.
- [ ] **Run Red.** `cargo test -p shadows --test project_agent_setup` fails at the missing routes.
- [ ] **Implement the owner commands.** Resolve the live canonical project root once per command. Check every managed path component, including Windows directory reparse points. Publish only `.claude/agents/ui-ux.md` with an atomic no-replacement operation. Identical preexisting bytes can finish a retry. Record consent, status and result with the existing command journal. Allow Install after Skip. Derive `conflict` from a different or redirected file and report it without adopting that file. Forward one call per handler.
- [ ] **Run Green.** Regenerate OpenAPI, then run `cargo test -p shadows --test project_agent_setup --test openapi --test codemap` and `cargo fmt --all --check`. Project registration and consent routes pass.
- [x] **Commit** `feat(projects): install the ui ux agent with consent`.

## Task 2 · Offer and open the linked design conversation

**Implemented** in 8f1a57f0. See [stages](../stages.md) for outstanding acceptance.

**Files**

- Create `crates/core-turns/src/design_session.rs`, `crates/core-threads/src/store/design_session.rs`, `crates/core-db/migrations/0092_design_sessions.sql`, `crates/shadows-mcp/src/design_session_tools.rs`, and `crates/shadows/tests/design_sessions.rs`.
- Modify `core-threads/src/model.rs`, `lib.rs` and affected thread/turn-context projections, `core-turns/src/prompt.rs` and `planning/mod.rs`, `core-harness/src/setup.rs` and `prompt.txt`, `core-grants/src/{model,tools,lib}.rs` and its grant store, MCP routing/auth contracts, `shadows-http/src/project.rs` and `routes/core.rs`. Update OpenAPI and owner contracts/code map.

**Interfaces**

- `Turns::offer_design_session(&self, grant: &Grant, command_id: String, screens: Vec<ScreenRef>) -> Result<DesignSessionOffer, TurnsError>`. `ScreenRef { id: String, revision: i64 }` refers to a live screen.
- `Turns::start_design_session(&self, project: &ProjectId, parent: &ThreadId, command_id: String, offer_id: &DesignOfferId, designer_harness: &str) -> Result<PlanningThread, TurnsError>`. Threads owns the stored offer association and unique child constraint. Harness opens the recorded child on its normal first send.
- Internal persisted role `ui_ux` carries `design_parent_thread_id` and offer identity, separate from native fork provenance. Add an optional parent field to project conversation summaries and include the role in the thread's internal turn record. Add a designer grant kind and its own MCP inventory. Task 3 supplies its save/read tools.

- [ ] **Add conversation tests.** Cover both choices independently for each parent. Assert stable child ID across two command IDs, persisted selected harness, distinct session and grant IDs, empty history, exact parent, and successful Codex Start with Claude setup skipped and Claude Start after project agent setup. Cover stale Screens, removed parents, cross-project IDs and executor denial.
- [ ] **Run Red.** `cargo test -p shadows --test design_sessions` fails on the missing offer, child route or role.
- [ ] **Store and validate the offer and child.** Offer requires a live Planner turn and selected unique current Screens of the same project. Persist one structured card with the offer ID. Start validates the offer, parent and latest Screen revisions in the same write as child creation on the selected configured harness, and finds an existing child before revalidating the offer on replay. Include the selection in the command fingerprint. Concurrent starts for one offer with different selections return a conflict for the losing selection. Equal selections reopen the recorded child. A child remains addressable as a normal conversation. On parent removal, existing live children remain readable at the project root; no new child may be started from the removed parent. Apply the existing thread removal/session revocation policy to the child itself.
- [ ] **Open the role through Harness.** Preserve the selected designer’s supported skill discovery and project instructions at startup and on resume. Give the child its own Screen-scoped Shadows grant and ordinary stream, Stop and reconnect behavior. Check its MCP inventory excludes Planner writes and approval. Mockup publication goes through Design. A missing provider surfaces a setup error and preserves the offer for retry.
- [ ] **Run Green.** Regenerate OpenAPI; run `cargo test -p shadows --test design_sessions --test fork --test thread_routes --test planner_mcp --test mcp_tools --test openapi --test codemap` and formatting. The child, replay and existing Planner/fork fixtures pass.
- [ ] **Connect the linked conversations.** Route parent follow-ups and child reports through the normal turn delivery path, preserving sender identity, ordering and idempotency when the person also sends a turn. Scope parent transcript reads to visible entries of its linked child, with cursor paging. Link reports to their originating entry. Test unrelated threads and cross-project requests are refused.
- [ ] **Verify both real adapters before Task 3.** Exercise Codex Planner → Claude designer and Claude Planner → Codex designer. For each, demonstrate the designer’s skill, a direct user correction, a parent transcript read and follow-up, a linked reply, and resumption of the same child. Record versions and results.
- [x] **Commit** `feat(conversations): open linked ui ux sessions`.

## Task 3 · Store and approve static mockup revisions

**Implemented** in 4b579287. See [stages](../stages.md) for outstanding acceptance.

**Files**

- Create `crates/core-design/src/mockups.rs`, `mockup_bundle.rs`, `mockup_preview.rs`, `store/mockups.rs`, `crates/core-db/migrations/0093_mockup_revisions.sql`, `crates/shadows-http/src/mockups.rs`, `crates/shadows-mcp/src/mockup_tools.rs`, and `crates/shadows/tests/mockup_routes.rs`.
- Modify `crates/core-design/src/lib.rs`, `crates/shadows-core/src/app.rs`, binary startup config wiring, MCP inventories/routes, HTTP routes and contracts, project event vocabulary, OpenAPI and the backend code map.

**Interfaces**

- `Design::mockup_targets_for(&self, grant: &Grant) -> Result<Vec<DesignElement>, DesignError>` returns the child's exact screen scope.
- `Design::save_mockup_for(&self, grant: &Grant, command_id: String, input: SaveMockup) -> Result<MockupRevision, DesignError>`.
- `Design::mockups(&self, project: &ProjectId, query: MockupQuery) -> Result<MockupPage, DesignError>` and `Design::mockup_revision(&self, project: &ProjectId, id: &MockupId, revision: i64) -> Result<MockupRevision, DesignError>`.
- `Design::approve_mockup(&self, project: &ProjectId, id: &MockupId, revision: i64, expected_screen_revision: i64, command_id: String) -> Result<MockupRevision, DesignError>`.
- `Design::mockup_preview(&self, project: &ProjectId, id: &MockupId, revision: i64, file: &str) -> Result<String, DesignError>`. Provide an owner read of verified manifest files for preview and authorized authoring reads and `Design::mockup_revision_in` for metadata reads in a caller's transaction.
- `Design::mockups_for` and `Design::mockup_file_for` apply the same grant scope to listing and reading. A Planner reads its project's revisions, a Designer reads its offered Screen revisions, and an executor request is refused even with a known revision and path.

- [ ] **Add the bundle and approval tests.** `a_mockup_replays_after_publication_before_db_commit` injects a one-time failure after file publication, then asserts one revision in SQLite and on disk. `an_approved_revision_stays_fixed_after_a_new_draft` approves v1, saves v2, and compares v1's bytes and digest. `preview_refuses_unlisted_corrupt_or_unsafe_inputs` covers another project, unknown files, path normalization, changed on-disk bytes, wrong media type, and inert treatment of active content. `a_reopened_designer_reads_only_its_offered_screens` checks the existing revision source and refusal for a screen outside the offer. Exercise all three grant kinds for list and file reads. Move the Screen after save and before approval. Check the stale conflict, retained readable draft and successful approval of a new matching revision.
- [ ] **Run Red.** `cargo test -p shadows --test mockup_routes` fails at the missing revision API and MCP tools.
- [ ] **Implement bundle publication.** Design places the normalized files at the documented root and stores a digest of each file. Reject absolute paths, traversal, duplicate names including Windows case aliases, filesystem links, forbidden file types, duplicate/missing region markers and bundles outside the limits. Use a temporary directory under the same filesystem, close all writes, then rename into the version directory. Serialize allocation using the existing write path. On crash-window replay an uncommitted directory with an identical manifest is reusable; discard or quarantine an orphan with different bytes under the same owner lock before trying again. Live reads expose only committed rows. Emit a project event for save and approval; derive prior approvals from immutable revision metadata.
- [ ] **Implement isolated preview.** Build self-contained static HTML from the requested manifest page, its CSS and local raster assets. Use an established HTML parser/sanitizer, record any new parser dependency as infrastructure, and restrict active elements, navigation, URL-bearing attributes and remote content. Serve a restrictive HTTP CSP with `default-src 'none'`, `style-src 'unsafe-inline'`, `img-src data:`, `base-uri 'none'`, `form-action 'none'` and sandbox restrictions, plus `nosniff`. Asset reads check digest against the manifest before serving. On preview failure serve a fixed error page with the corresponding HTTP status and the same restrictions. Keep source files separate from preview HTML. Validate every page before publication. Report unresolved viewer dependencies, missing assets or unsupported markup affecting the design with the file and reason. Use a multi-page fixture with local CSS and an image, reopen it without the provider viewer and check the styled alternate state.
- [ ] **Run Green.** Regenerate OpenAPI, then run `cargo test -p shadows --test mockup_routes --test mcp_tools --test project_events --test openapi --test codemap` and formatting. Preview, approvals, crash recovery and scoped reads pass.
- [x] **Commit** `feat(design): save and approve mockup revisions`.

## Task 4 · Pin the review reference and freeze the written handoff

**Implemented** in fed51823. See [stages](../stages.md) for outstanding acceptance.

**Files**

- Modify `crates/core-plans/src/task_contract.rs`, `store/edit.rs`, `store/task_context.rs`, and the existing plan approval boundary; `crates/core-runs/src/brief.rs`, `crates/core-harness/src/{prompt.txt,executor.md}`, and the affected contracts and schema snapshots.
- Extend `crates/core-plans/tests/task_contract.rs`, `crates/shadows-core/tests/task_contract.rs`, `attempt_briefs.rs`, and `crates/shadows/tests/mockup_routes.rs`.

**Interfaces**

- `TaskContract.mockups: Vec<MockupPin>`, defaulted and omitted when empty. `MockupPin { mockup_id: MockupId, revision: i64, screen_id: String, screen_revision: i64, regions: Vec<String> }`.
- The existing attempt brief carries the frozen Task and its referenced Screen requirements, plus the exact pin and manifest paths. Executor MCP `task_mockup_file({mockup_id, revision, path})` resolves the attempt from its grant, matches the saved pin, and reads that file through Design's verified revision reader.

- [ ] **Write the pin tests.** Refuse draft, foreign or mismatched revisions, unknown regions and missing matching Screen pins. Save a v2 attempt, change the design and Screen, reopen the attempt and assert its original requirements and provenance. Assert the scoped executor tool reads v2 and refuses v1, v3, unlisted paths and foreign pins. Check that the general design tools stay unavailable to executors and that the old no-pin fingerprint matches.
- [ ] **Run Red.** `cargo test -p shadows-core --test task_contract --test attempt_briefs` fails at the missing pin shape or saved reference.
- [ ] **Validate references through Plans.** On task edit and approval, use Design's transaction-local read to require an approved revision, the same screen revision as the task's create/modify screen pin, and named regions from that revision. Preserve the existing rules for current screen pins on new edits and frozen history on saved reads. Carry pin metadata through the existing Attempt Brief serialization. Keep mockup source out of prompt blocks, plan JSON and captured context.
- [ ] **Document the handoff.** Settle Screen behavior before approving the design. If that agreement changes the Screen revision, create and approve a matching draft first. In the Task name the target project files, components, tokens, behavior and checks. Exercise React and Flutter examples whose executors open their exact approved files on demand and implement the written requirements.
- [ ] **Run Green.** Regenerate OpenAPI, then run `cargo test -p core-plans --test task_contract`, `cargo test -p shadows-core --test task_contract --test attempt_briefs`, `cargo test -p shadows --test mockup_routes --test planner_mcp --test mcp_tools --test openapi --test architecture --test codemap` and formatting. Historical briefs keep decoding and the v2 fixture passes after v3 approval.
- [x] **Commit** `feat(plans): pin approved mockup revisions in task contracts`.
