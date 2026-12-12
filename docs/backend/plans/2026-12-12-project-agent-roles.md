# Project conversation roles and independent UI/UX designers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task after approval. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** Review draft · 2026-12-12 · based on `1dc6cb94`. No implementation or stage entries until Mohammed approves and the shared request is accepted.


**Goal:** Let a person design a planned or delivered Screen with an independent or linked designer, read neighboring implementation code and hand an approved design to a Planner.

**Architecture:** Start at [AppCore](../../../crates/shadows-core/src/app.rs). Threads owns identity and relationships, Turns coordinates design conversations using its existing Plans, Design, CodeRecord, Codebase and Harness dependencies. Grants owns tool permissions, Design owns revision publication and Codebase owns all source access.

**Tech Stack:** Rust 1.94+, SQLx 0.9, SQLite, axum, utoipa, MCP, existing Claude Code and Codex harnesses.

**Spec:** [Shared request, including proposed wire types and open decisions](../../shared/requests/2026-12-12-project-agent-roles.md) · [Web plan](../../frontend/plans/2026-12-12-project-agent-roles.md) · [original linked flow](../../shared/requests/2026-12-10-ui-ux-mockups.md)

## Global Constraints

- Preserve the migration history, existing command fingerprints and all immutable revisions and attempts. Old clients omitting role still create Planners in regular projects. AYLUL profiles and executor identities retain their paths.
- Enforce Screen eligibility for design writes in Core. Guide source reading through instructions. Both kinds of designer can inspect other project Screens and follow navigation across them without requesting another grant.
- No new service, generic role scripting, project import, cross-project read expansion, desktop work or automatic execution. Keep provider configuration independent of role and parent.
- Paths below are relative to `crates/` unless prefixed by `docs/` or `api/`. For each task update touched owner contracts, [code map](../../codebase/README.md) and re-exports in `shadows-core/src/lib.rs` as needed. Use existing AppCore accessors and service transaction methods. Adapters translate only.
- Commands run at repo root in the existing build cache. Each HTTP change includes the route group in `shadows-http/src/routes/core.rs`, schema registration in `shadows-http/src/openapi.rs` as necessary, and a reviewed `api/openapi.json` diff from `$env:UPDATE_OPENAPI='1'; cargo test -p shadows --test openapi; Remove-Item Env:UPDATE_OPENAPI` in PowerShell. Rerun without the flag.

## Review Focus

1. A legacy designer whose parent disappeared must keep designer permissions through migration and resume. B1, B3.
2. A Rasid Screen may be delivered through an older workflow. Confirm completed evidence without mistaking an unrelated draft or a deleted pin for permission. B2.
3. A screen changes while the designer saves, or the person retries after losing the response. Preserve history and avoid a duplicate publication. B3.
4. E15 may read E14 for navigation even with no language server. Reading E14 must never widen save access. B4.
5. A handoff retry after another revision arrives must produce one Planner entry for the chosen revision, without modifying a completed task. B5.

## Current code and boundary decisions

- `core-threads/src/store/design_session.rs` derives the role from `design_offer_id`. Migration `0092` requires a parent on each offer. A standalone session needs neither a fictitious parent nor an offer.
- `core-turns/src/design_session.rs` requires a live Planner operation to offer. Keep this prerequisite on offers only. `core-design/src/mockups.rs` currently reads targets through that offer. Move target lookup to a shared Threads read.
- `core-plans/src/store/live_versions.rs` returns live approved tasks. `code-record/src/store/elements.rs` records the workflow/version/task/file for finished work. `project-state` gives a bounded overview, unsuitable as a complete authorization list.
- Plans already depends on Design. Keep the combined eligibility check in Turns, which can call both owners. Never add a Design → Plans dependency. The `core-agents` identities in AppCore are for AYLUL.
- Current designer grants expose six dialogue/mockup tools. The ordinary `Asker::Grant` path in `codebase/src/scope.rs` includes linked projects. Reuse its existing single-project behavior for designer code reads.

### B1 · Persist project roles independently of conversation links

**Files** Create `core-db/migrations/0094_project_conversation_roles.sql` (confirm next available number), `core-db/tests/project_roles.rs`. Modify `core-threads/src/{lib,model,store/thread,store/design_session,store/fork}.rs`, `core-grants/src/{model,store/mod,tools}.rs`, `core-harness/src/{setup,sessions,fork}.rs`, `shadows/tests/{thread_routes,design_sessions}.rs`.

- [ ] Add `legacy_designers_keep_role_after_parent_removal` and `old_create_replays_without_a_role`. Seed pre-migration Planner, linked, removed-parent, executor and AYLUL cases. Check GET, list and replay. Run `cargo test -p core-db --test project_roles` and `cargo test -p shadows --test thread_routes --test design_sessions`. Expect missing role fields or incorrect classification.
- [ ] Add a durable project role, origin and versioned target selection under Threads. Backfill from the existing offer association, including historical children. Preserve parent, offer uniqueness, message ordinals, mockups and native session IDs. Store IDs as opaque references in Threads. Keep a single selection source per origin: linked reads immutable offer Screens, standalone reads persisted `ScreenScope` rows. Never classify solely by visible parent.
- [ ] Introduce `Threads::design_targets_in(tx,thread)` and an explicit role read. Use them in grant issuance, resume and thread projections. Preserve legacy Planner default and AYLUL profile behavior. Deny a designer fork until cloning role, grant and scope can be guaranteed. Protect pre-first-turn harness changes with role compatibility. Never fall through to Planner for unknown roles.
- [ ] Rerun both commands plus `cargo test -p shadows-core --test thread_session --test codex_session`. Verify session reopening, old replay fingerprints and unchanged Planner forks. Regenerate HTTP types per global constraints.
- [ ] Commit `feat(threads): persist project roles independently of design offers`.

### B2 · Determine eligible Screens and available project roles

**Needs** B1. **Files** Create `core-turns/src/design_targets.rs` and `shadows/tests/design_targets.rs`. Modify `core-turns/src/{lib,design_session}.rs`, `core-plans/src/{live_versions,store/live_versions}.rs`, `code-record/src/{elements,store/elements}.rs`, `core-harness/src/{lib,offers}.rs`, `shadows-http/src/{project,failure/mod,failure/other}.rs` and `shadows/tests/design_sessions.rs`.

- [ ] Add `built_routers_survive_an_archived_plan`, `draft_and_delete_pins_never_unlock_design`, `eligibility_uses_exact_project_task_and_revision` and `role_choices_explain_missing_setup`. Run `cargo test -p shadows --test design_targets --test design_sessions`. Expect missing catalog/target routes. Adapt the old linked fixture to seed a real approved task before offering a Screen.
- [ ] Expose transaction-local reads `Plans::live_versions_in` and `CodeRecord::element_pins_in` by sharing the existing loaders. Implement one `Turns::eligible_design_targets_in(tx,project,filter)` decision using `Design::stage_view_in`, current live Screen revisions, active Frozen pins and recorded completion evidence verified against the exact Frozen contract. Exclude non-Screens, delete actions and stale revisions. Deduplicate evidence by workflow/version/task/Screen/path. Order before pagination. A missing source file affects evidence quality only.
- [ ] Compose `Turns::conversation_roles` with Harness availability and project setup. Keep stable role IDs, label, entry modes, icon key and tone in a typed project role catalog. Derive availability per CLI, with actionable reasons for unavailable Codex, missing/conflicting Claude setup, wrong stage and no eligible Screen. A new role requires a real opening policy, prompt and grants. Publish both project GETs from the request. Only advertise enabled standalone start once B3 is present.
- [ ] Reuse the eligibility decision at linked offer and Start. Test a mixed valid/invalid set, empty set, 33 targets, stale offer, deleted parent, duplicate task pins, newer Draft over prior Frozen and a Screen beyond page one. Preserve one existing child per offer even during replay.
- [ ] Rerun B2 tests and `cargo test -p shadows --test element_mcp --test openapi`. Commit `feat(design): expose eligible screens and project conversation roles`.

### B3 · Open and resume independent designers with selected targets

**Needs** B1–B2. **Files** Modify `core-turns/src/{design_session,design_targets,prompt,turn}.rs`, `core-threads/src/{lib,store/thread,store/design_session}.rs`, `core-grants/src/{tools,store/mod}.rs`, `core-harness/src/{sessions,setup,mode}.rs`, `core-design/src/{mockups,store/mockups}.rs`, `shadows-http/src/{project,thread}.rs`, `shadows-mcp/src/{mockup_tools,design_session_tools}.rs` and `shadows/tests/{design_sessions,thread_routes}.rs`. Create `shadows/tests/independent_design.rs`.

- [ ] Add `direct_designer_opens_without_planner_or_offer`, `empty_targets_allow_browsing_but_refuse_save`, `selection_retry_does_not_expand_linked_scope` and `screen_change_during_staging_refuses_publication`. Run `cargo test -p shadows --test independent_design --test design_sessions`. Expect create to ignore role or require a parent.
- [ ] Extend the existing project thread POST via `Turns::create_project_conversation`. Delegate the unchanged default/profile path to Threads. For direct designers validate project, CLI, role and selection before inserting one thread and its targets in a single write. Normalize target order, reject duplicates and conflicting role/profile, and include all new choices in designer fingerprints. Preserve user title behavior, notifications and project list ordering.
- [ ] Implement `Turns::extend_design_targets` for idle standalone sessions only. Check expected scope revision, membership and all eligibility in the write. Preserve existing bindings. Replays return the original result before freshness checks. Reject concurrent send/queued work, avoid cached stale context, and surface new selections on the next turn. A different binding starts a new session.
- [ ] Resolve prompts, skills, MCP settings and native sessions by role at every open/resume. Keep Claude install verification and Codex project settings. Reject Planner-only plan, anchor and focus fields on designer sends. Scope report/transcript tools to genuine links at listing and invocation. Preserve linked messages, Stop, parent removal and exact saved-revision cards. A standalone thread has no parent communication.
- [ ] Route designer `mockup_save` via Turns for eligibility coordination. Split Design's current private staging and publication into an opaque prepared draft and `Design::publish_mockup_in`. Preserve Design's validation, grant/target checks, replay and numbering. In the serialized write, resolve authorized replay first, recheck B2 eligibility for a fresh write, publish and append the card atomically. Keep staging outside the writer. Reuse the same targets for listing, files and `mockup_targets`. Retire any unguarded save entry point.
- [ ] Test both CLIs on fake adapters, double-send, lost reply, removed project, scope version clash, cross-project task, invalid role, pre-send CLI change, old linked histories and revoked grants. Rerun B3 tests plus `cargo test -p shadows --test thread_routes --test mcp_tools` and `cargo test -p core-design --test mockup_preview`. Commit `feat(design): start standalone designers and preserve linked scopes`.

### B4 · Read the current implementation and adjacent Screens

**Needs** B3. **Files** Create `core-turns/src/design_context.rs`, `codebase/src/source.rs`, `codebase/tests/source.rs`, `shadows/tests/designer_code.rs`. Modify `core-turns/src/{lib,prompt,design_targets}.rs`, `codebase/src/{lib,scope,inventory}.rs`, `core-grants/src/tools.rs`, `core-instructions/assets/ui-ux/role.md`, `core-harness/src/setup.rs`, `shadows-mcp/src/{code_tools,mockup_tools,server,refusal}.rs`, `shadows/tests/{code_lsp,mcp_tools}.rs`.

- [ ] Add `routers_can_read_router_without_editing_it`, `no_server_still_reads_source`, `linked_project_stays_outside_designer_reads` and `both_designers_get_navigation_guidance`. Run `cargo test -p shadows --test designer_code --test code_lsp`. Expect missing designer tools.
- [ ] Implement `Turns::design_screens` and `Turns::design_screen_context` using B2 evidence, selected tasks, Screen links and recorded files/symbols. Distinguish planned requirements, last delivered version and current disk. Avoid injecting file bodies into every prompt. Expose `project_files`, `code_lsp` and `code_read` to both designers using the request's inventory. Preserve other grants. Reuse Codebase's project-only scope for LSP inputs and returned locations.
- [ ] Add `Codebase::read_source` using the existing checked project-relative path and inventory exclusions. Bound bytes and lines, reject binary/invalid UTF-8, missing, secret, ignored and redirected paths. Return current digest and truncation metadata. Test multibyte lines, long single lines, stale references, unsupported extensions and a missing server. Apply existing configured server discovery to all languages. No custom parser per language.
- [ ] Deliver the same reading guidance on new and resumed Claude and Codex turns through the designer context in Turns. Keep the Codex role consistent. Preserve installed Claude agents byte-for-byte because setup detects changes as conflicts. Test both linked and direct designers reading E14 from E15, shared theme, route transitions and return behavior without a permission prompt. No Screen-based file filter. Verify E14 save still fails until selected, and Planner edits, executor actions and approvals remain absent. Report missing evidence honestly.
- [ ] Run `cargo test -p codebase --test source --test inventory` and B4 tests plus `cargo test -p shadows --test mcp_tools --test design_sessions`. Commit `feat(design): read project source and navigation through existing code services`.

### B5 · Deliver an approved revision to a Planner

**Needs** B3. **Files** Create `core-turns/src/design_handoff.rs` and `shadows/tests/design_handoff.rs`. Modify `core-turns/src/{lib,prompt,planning/mod}.rs`, `core-threads/src/{model,store/entry,store/thread}.rs`, `shadows-http/src/mockups.rs`, plus journal vocabulary in `core-db/tests/journal_vocabulary.rs` if adding an event.

- [ ] Add `handoff_replay_creates_one_planner_and_card`, `handoff_stays_on_v2_after_v3` and `handoff_rejects_draft_foreign_and_stale_targets`. Run `cargo test -p shadows --test design_handoff`. Expect missing route.
- [ ] Implement `Turns::handoff_design`. Validate the person command and project, resolve replay, check exact approved design and live Screen, validate destination or create a Planner via Threads in the same transaction. Reject removed, designer, executor, AYLUL and foreign destinations. Append one typed card with exact provenance, journal it and record the reply. Fingerprint destination, revision and normalized note.
- [ ] Include the reference in the destination's next person-initiated context, even after restart, without opening a turn on handoff. Deduplicate by entry ID, keep source files on demand, and preserve the original conversation. Test a busy Planner, removed designer, two handoffs before Send and refusal rollback.
- [ ] Rerun B5 and `cargo test -p shadows --test design_sessions --test openapi --test architecture --test codemap`. Confirm unchanged old task/brief bytes. Commit `feat(design): hand approved mockups to project planners`.

## Delivery review

Run the root gate in AGENTS.md once before PR. Coordinate each generated schema with the web task that consumes it. Run the [joint journey](../../frontend/plans/2026-12-12-project-agent-roles.md#joint-acceptance) on a disposable fixture after approval. Record automated checks, browser evidence and real provider acceptance separately. No live provider work or edits to Rasid during planning.
