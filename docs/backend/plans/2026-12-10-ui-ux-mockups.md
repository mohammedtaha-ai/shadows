# UI/UX design sessions and mockups Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans inline, or superpowers:subagent-driven-development if Mohammed chooses delegation. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Open a managed UI/UX session under a Planner conversation, persist and approve its design files, and deliver an exact design reference to a React task.

**Architecture:** AppCore remains the composition root. Projects owns installation into the registered project folder, Threads owns the parent relationship, Turns owns the Planner offer, Harness and Grants own session policy, Design owns screen-linked revisions and files, and Plans and Runs carry references through their existing contract and attempt boundaries. HTTP and MCP translate these service calls.

**Tech Stack:** Rust, SQLx/SQLite, Axum, rmcp, the pinned Claude ACP adapter, and the existing project journal.

**Spec:** [Draft shared request](../../shared/requests/2026-12-10-ui-ux-mockups.md).

**Status:** Proposed for review. [Web companion plan](../../frontend/plans/2026-12-10-ui-ux-mockups.md).

## Global Constraints

- An explicit person action installs the project file, opens the designer session, and approves a mockup revision. Each is independently replayable.
- Store immutable bundles under the daemon data directory. Accept static HTML/CSS and PNG, JPEG or WebP, up to 16 files and 512 KiB decoded per revision. The entry file is `index.html`.
- A task pins an approved mockup revision and matching screen revision. Source remains in the design store and is read separately. Existing tasks and saved briefs without pins keep their prior JSON and fingerprints.
- Service stores are private. Preserve the AppCore dependency direction. Update changed contracts and code maps in each implementation commit. Generate OpenAPI with the existing test generator.
- Use the existing workspace build cache. Schedule tasks in the stages files after approval of this plan and acceptance of the shared request.

## Review Focus

1. A registered folder already has a custom agent or a redirected `.claude` directory. Preserve the existing files and return a conflict. Task 1.
2. An offer is replayed with a new browser request ID, the parent disappears, or a selected screen changes before Start. Keep one child per offer, and refuse stale and removed targets. Task 2.
3. Draft publication is interrupted between publishing files and committing metadata, or an approved file is later missing or changed on disk. Recover a replay without publishing a second revision and report unreadable or altered bytes explicitly. Task 3.
4. A generated preview contains network URLs, unsafe markup, or paths that resolve outside its own bundle. Refuse invalid file names and keep preview effects inside its isolated static frame. Task 3.
5. A task pins v2, a designer saves or approves v3, and an executor is restarted. The same workflow version and captured brief still resolve v2, with access restricted to the captured pins. Task 4.

## Code inspected and ownership

| Responsibility | Existing path to reuse | Work proposed |
|---|---|---|
| Install into a project folder | `core-projects/src/directory.rs`, project registration through `core-project-lifecycle`, existing replay contract | One Projects command after registration. The project-local file follows the same agent definition form as `.claude/agents/masada.md`. |
| Create and run a conversation | `core-threads` creation and listings, `core-harness/src/setup.rs`, `shadows-agent/src/acp/session.rs`, project/thread HTTP routes | Explicit design role and parent reference. The native fork currently copies entries and the old session, so this feature creates a fresh session with the existing conversation transport. |
| Show a Planner action | `core-turns` typed cards, current Planner grant, and ordinary conversations API | Durable offer naming screen versions. The browser can reopen it after refresh. |
| Own revisions | `core-design/src/elements.rs` and private stores, `Design::element_in` | Store mockup revisions separately from the Screen record, with references to exact Screen revisions. |
| Persist files | `shadows/src/config.rs::data_dir`, AppCore startup, managed file handling in `core-extensions` and attachments as patterns | Inject the configured data root into Design. Design resolves its own filesystem paths and serves only its revision manifest. |
| Bind and deliver | `core-plans/src/task_contract.rs`, `store/edit.rs`, `store/task_context.rs`, `core-runs/src/brief.rs` | Follow element/decision pin validation and the captured attempt brief. Introduce a scoped read of one stored file for either executor CLI. |

**Proposed choices.** A managed Claude session keeps streaming, Stop and reconnect in Shadows. A standalone terminal launch uses the same agent definition idea but would need its own bridge to the chat and dock. Managed local bundles are readable files and leave product commits scoped to the task. SQLite tracks exact identities and approvals, while source files stay in the managed directory. Design already owns project design revisions, so this plan assigns Mockups to Design through AppCore.

## Task 1 · Install the bundled role with consent

**Files**

- Create `crates/core-projects/assets/ui-ux.md`, `crates/core-projects/src/agent_setup.rs`, `crates/core-projects/src/store/agent_setup.rs`, `crates/core-db/migrations/0090_project_agent_setup.sql` and `crates/shadows/tests/project_agent_setup.rs`.
- Modify the Projects module exports/contract, `crates/shadows-http/src/project.rs`, `src/routes/core.rs` and HTTP contract, the OpenAPI snapshot/inventory, and the backend code map.

**Interfaces**

- `Projects::agent_setup(&self, project: &ProjectId) -> Result<AgentSetup, ProjectsError>`.
- `Projects::set_agent_setup(&self, command_id: String, project: &ProjectId, action: AgentSetupAction) -> Result<AgentSetup, ProjectsError>`.
- `Projects::ui_ux_profile(&self, project: &ProjectId) -> Result<String, ProjectsError>` returns the shipped prompt body when installation is recorded and the installed file matches the bundled profile. The terminal definition and managed session instructions share that body.
- `AgentSetup { status, path }` and `AgentSetupAction { Install, Skip }` follow the shared request. Use the existing project error type and mapping.

- [ ] **Add the route tests.** `registration_and_skip_leave_dot_claude_untouched` asserts status `pending` after registration and `skipped` after Skip, with absent `.claude`. `install_replays_and_preserves_an_existing_agent` asserts identical file bytes on replay, `COMMAND_CONFLICT` for changed replay input, and that an existing different `ui-ux.md` or redirected parent remains untouched.
- [ ] **Run Red.** `cargo test -p shadows --test project_agent_setup` fails at the missing routes.
- [ ] **Implement the owner commands.** Resolve the live canonical project root once per command. Check every managed path component, including Windows directory reparse points. Publish only `.claude/agents/ui-ux.md` with an atomic no-replacement operation. Identical preexisting bytes can finish a retry. Record consent, status and result with the existing command journal. Allow Install after Skip. Derive `conflict` from a different or redirected file and report it without adopting that file. Forward one call per handler.
- [ ] **Run Green.** Regenerate OpenAPI, then run `cargo test -p shadows --test project_agent_setup --test openapi --test codemap` and `cargo fmt --all --check`. Project registration and consent routes pass.
- [ ] **Commit** `feat(projects): install the ui ux agent with consent`.

## Task 2 · Offer and open the linked design conversation

**Files**

- Create `crates/core-turns/src/design_session.rs`, `crates/core-threads/src/store/design_session.rs`, `crates/core-db/migrations/0091_design_sessions.sql`, `crates/shadows-mcp/src/design_session_tools.rs`, and `crates/shadows/tests/design_sessions.rs`.
- Modify `core-threads/src/model.rs`, `lib.rs` and affected thread/turn-context projections, `core-turns/src/prompt.rs` and `planning/mod.rs`, `core-harness/src/setup.rs` and `prompt.txt`, `core-grants/src/{model,tools,lib}.rs` and its grant store, MCP routing/auth contracts, `shadows-http/src/project.rs` and `routes/core.rs`. Update OpenAPI and owner contracts/code map.

**Interfaces**

- `Turns::offer_design_session(&self, grant: &Grant, command_id: String, screens: Vec<ScreenRef>) -> Result<DesignSessionOffer, TurnsError>`. `ScreenRef { id: String, revision: i64 }` refers to a live screen.
- `Turns::start_design_session(&self, project: &ProjectId, parent: &ThreadId, command_id: String, offer_id: &DesignOfferId) -> Result<PlanningThread, TurnsError>`. Threads owns the stored offer association and unique child constraint. Harness opens the recorded child on its normal first send.
- Internal persisted role `ui_ux` carries `design_parent_thread_id` and offer identity, separate from native fork provenance. Add an optional parent field to project conversation summaries and include the role in the thread's internal turn record. Add a designer grant kind and its own MCP inventory. Task 3 supplies its save/read tools.

- [ ] **Add the conversation tests.** `one_offer_opens_one_fresh_claude_child` starts from a Codex planner and asserts the same child from two command IDs, Claude harness, empty history, exact parent, and no source session. `stale_or_foreign_offer_creates_no_child` covers a moved screen revision, deleted parent, cross-project IDs, and a forged executor request. `designer_open_does_not_receive_planner_tools` checks ACP setup and MCP policy on reopen.
- [ ] **Run Red.** `cargo test -p shadows --test design_sessions` fails on the missing offer, child route or role.
- [ ] **Store and validate the offer and child.** Offer requires a live Planner turn and selected unique current Screens of the same project. Persist one structured card with the offer ID. Start requires the profile from Task 1, validates the offer, parent and latest Screen revisions in the same write as child creation, and finds an existing child before revalidating the offer on replay. The card returns the existing child on replay. A child remains addressable as a normal conversation. On parent removal, existing live children remain readable at the project root; no new child may be started from the removed parent. Apply the existing thread removal/session revocation policy to the child itself.
- [ ] **Open the role through Harness.** Use Claude ACP with the shared UI/UX prompt, `settingSources: []`, strict MCP config, an explicit empty native-tool list, and an allowlist for that role's Shadows tools. Use an independent grant tied to the child. The Designer reads its scope through `mockup_targets` once Task 3 lands. It skips Planner prompt/context assembly and Planner-only capabilities. The Planner prompt asks it to offer the session when the person confirms screen targets and leaves the click to the person. Add a fixture at the ACP boundary to pin exact append and tool behavior, with a real-Claude check in final acceptance.
- [ ] **Run Green.** Regenerate OpenAPI; run `cargo test -p shadows --test design_sessions --test fork --test thread_routes --test planner_mcp --test mcp_tools --test openapi --test codemap` and formatting. The child, replay and existing Planner/fork fixtures pass.
- [ ] **Commit** `feat(conversations): open linked ui ux sessions`.

## Task 3 · Store and approve static mockup revisions

**Files**

- Create `crates/core-design/src/mockups.rs`, `mockup_bundle.rs`, `mockup_preview.rs`, `store/mockups.rs`, `crates/core-db/migrations/0092_mockup_revisions.sql`, `crates/shadows-http/src/mockups.rs`, `crates/shadows-mcp/src/mockup_tools.rs`, and `crates/shadows/tests/mockup_routes.rs`.
- Modify `crates/core-design/src/lib.rs`, `crates/shadows-core/src/app.rs`, binary startup config wiring, MCP inventories/routes, HTTP routes and contracts, project event vocabulary, OpenAPI and the backend code map.

**Interfaces**

- `Design::mockup_targets_for(&self, grant: &Grant) -> Result<Vec<DesignElement>, DesignError>` returns the child's exact screen scope.
- `Design::save_mockup_for(&self, grant: &Grant, command_id: String, input: SaveMockup) -> Result<MockupRevision, DesignError>`.
- `Design::mockups(&self, project: &ProjectId, query: MockupQuery) -> Result<MockupPage, DesignError>` and `Design::mockup_revision(&self, project: &ProjectId, id: &MockupId, revision: i64) -> Result<MockupRevision, DesignError>`.
- `Design::approve_mockup(&self, project: &ProjectId, id: &MockupId, revision: i64, expected_screen_revision: i64, command_id: String) -> Result<MockupRevision, DesignError>`.
- `Design::mockup_preview(&self, project: &ProjectId, id: &MockupId, revision: i64, file: &str) -> Result<String, DesignError>`. Provide an owner read of one verified manifest file for Task 4 and `Design::mockup_revision_in` for metadata reads in a caller's transaction.
- `Design::mockups_for(&self, grant: &Grant, query: MockupQuery) -> Result<MockupPage, DesignError>` applies the Planner's project or Designer's offer scope. `Design::mockup_file_for_designer(&self, grant: &Grant, id: &MockupId, revision: i64, path: &str) -> Result<MockupFile, DesignError>` checks the same offered screen revision scope before reading.

- [ ] **Add the bundle and approval tests.** `a_mockup_replays_after_publication_before_db_commit` injects a one-time failure after file publication, then asserts one revision in SQLite and on disk. `an_approved_revision_stays_fixed_after_a_new_draft` approves v1, saves v2, and compares v1's bytes and digest. `preview_refuses_unlisted_corrupt_or_unsafe_inputs` covers another project, unknown files, path normalization, changed on-disk bytes, wrong media type, and inert treatment of active content. `a_reopened_designer_reads_only_its_offered_screens` checks the existing revision source and refusal for a screen outside the offer.
- [ ] **Run Red.** `cargo test -p shadows --test mockup_routes` fails at the missing revision API and MCP tools.
- [ ] **Implement bundle publication.** Design places the normalized files at the documented root and stores a digest of each file. Reject absolute paths, traversal, duplicate names including Windows case aliases, filesystem links, forbidden file types, duplicate/missing region markers and bundles outside the limits. Use a temporary directory under the same filesystem, close all writes, then rename into the version directory. Serialize allocation using the existing write path. On crash-window replay an uncommitted directory with an identical manifest is reusable; discard or quarantine an orphan with different bytes under the same owner lock before trying again. Live reads expose only committed rows. Emit a project event for save and approval; derive prior approvals from immutable revision metadata.
- [ ] **Implement isolated preview.** Build self-contained static HTML from the requested manifest page, its CSS and local raster assets. Use an established HTML parser/sanitizer, record any new parser dependency as infrastructure, and restrict active elements, navigation, URL-bearing attributes and remote content. Serve a restrictive HTTP CSP with `default-src 'none'`, `style-src 'unsafe-inline'`, `img-src data:`, `base-uri 'none'`, `form-action 'none'` and sandbox restrictions, plus `nosniff`. Asset reads check digest against the manifest before serving. On preview failure serve a fixed error page with the corresponding HTTP status and the same restrictions. Keep source files separate from preview HTML.
- [ ] **Run Green.** Regenerate OpenAPI, then run `cargo test -p shadows --test mockup_routes --test mcp_tools --test project_events --test openapi --test codemap` and formatting. Preview, approvals, crash recovery and scoped reads pass.
- [ ] **Commit** `feat(design): save and approve mockup revisions`.

## Task 4 · Pin the approved design in a task and expose its files to the executor

**Files**

- Modify `crates/core-plans/src/task_contract.rs`, `store/edit.rs`, `store/task_context.rs`, and the existing plan approval boundary; `crates/core-runs/src/brief.rs`, `crates/core-harness/src/{prompt.txt,executor.md}`, `crates/core-grants/src/tools.rs`, `crates/shadows-mcp/src/mockup_tools.rs`, and the affected contracts and schema snapshots.
- Extend `crates/core-plans/tests/task_contract.rs`, `crates/shadows-core/tests/task_contract.rs`, `attempt_briefs.rs`, and `crates/shadows/tests/mockup_routes.rs`.

**Interfaces**

- `TaskContract.mockups: Vec<MockupPin>`, defaulted and omitted when empty. `MockupPin { mockup_id: MockupId, revision: i64, screen_id: String, screen_revision: i64, regions: Vec<String> }`.
- `Runs::task_mockup_file_for(&self, grant: &Grant, id: &MockupId, revision: i64, path: &str) -> Result<MockupFile, RunsError>` resolves the executor's current authorized attempt and searches the already-captured task contract. It delegates the verified file read to Design only on a matching pin.

- [ ] **Write the pin tests.** `only_an_approved_matching_revision_can_be_pinned` refuses a draft, wrong project, wrong screen revision, missing named region and a task without the matching live screen pin. `an_attempt_reads_its_v2_after_v3_is_approved_and_restarted` asserts the exact v2 source read and refuses v3, another task's bundle and a revoked grant. `a_contract_without_mockups_keeps_its_fingerprint` uses the old serialized fixture.
- [ ] **Run Red.** `cargo test -p shadows-core --test task_contract --test attempt_briefs` fails at the missing pin shape or saved reference.
- [ ] **Validate references through Plans.** On task edit and approval, use Design's transaction-local read to require an approved revision, the same screen revision as the task's create/modify screen pin, and named regions from that revision. Preserve the existing rules for current screen pins on new edits and frozen history on saved reads. Carry pin metadata through the existing Attempt Brief serialization. Keep mockup source out of prompt blocks, plan JSON and captured context.
- [ ] **Expose the read and document the handoff.** The executor opens one exact file from its captured references. Recheck that its grant and attempt remain live before returning bytes. A missing or modified file returns a concrete failure so an executor can use the existing conflict path. Teach the Planner to record target React components, tokens, responsive rules, behavior, states and acceptance in existing task fields before setting a pin. Teach the executor to inspect the approved files and implement those instructions with the target project's stack.
- [ ] **Run Green.** Regenerate OpenAPI, then run `cargo test -p core-plans --test task_contract`, `cargo test -p shadows-core --test task_contract --test attempt_briefs`, `cargo test -p shadows --test mockup_routes --test planner_mcp --test mcp_tools --test openapi --test architecture --test codemap` and formatting. Historical briefs keep decoding and the v2 fixture passes after v3 approval.
- [ ] **Commit** `feat(plans): pin approved mockup revisions in task contracts`.
