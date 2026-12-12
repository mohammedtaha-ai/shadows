# Project role picker, designer workspace and conversation icons Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task after approval. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** Review draft · 2026-12-12 · based on `1dc6cb94`. No implementation or stage entries until Mohammed approves and the shared request is accepted.


**Goal:** Let Mohammed choose an agent in New conversation, recognize each role in the sidebar, redesign existing work and send an approved revision to a Planner.

**Architecture:** The existing draft creates a thread on first Send. Core supplies roles, availability and eligible Screens. React renders the same identity in the project tree, headers and cards. Reuse the existing conversation, dock, Mockups and task views.

**Tech Stack:** React, TypeScript, Vite, TanStack Router and Query, generated OpenAPI types, existing UI components and theme tokens, SVG, Vitest.

**Spec:** [Shared request](../../shared/requests/2026-12-12-project-agent-roles.md) · [Core plan](../../backend/plans/2026-12-12-project-agent-roles.md) · [original linked flow](../../shared/requests/2026-12-10-ui-ux-mockups.md)

## Global Constraints

- Review only. Each task waits for its Core dependency and published schema. Run `npm run gen:api` from `web/` and review generated `src/api/schema.d.ts`. Never hand-edit generated types or synthesize eligibility from stage, title, file list or task status.
- Preserve CLI choice separately from role and model. Normal projects default to Planner. Preserve the AYLUL draft, existing task executor selectors, project settings and typed links. No Desktop dependency.
- All source paths below are relative to `web/src/`. For each task update affected `contract.yaml` files and [web code map](../../frontend/codebase/README.md), including shared entries, in the same commit. Keep API calls in `api/`. Run each named Vitest suite from `web/` with `npx vitest run` followed by its listed paths.
- Keep the conversation usable with the dock open or closed. Use existing tokens in both themes, visible focus, named controls, keyboard navigation, bidirectional titles and separate non-color status cues.

## Review Focus

1. Identical Arabic titles on Planner and designer, including a removed parent, must remain distinguishable by shape and accessible name. F1.
2. Changing the CLI while Claude setup or the role catalog is loading must not silently send a designer request as Planner. F2.
3. A failed first Send or lost scope response must preserve the person's message, model and targets and create only one thread. F2–F3.
4. A shipped Screen and its completed task must open the same target, including a task with multiple Screens or a stale revision. F4.
5. Handoff while a newer revision arrives must keep the chosen approved version, avoid duplicate Planner entries and expose the source. F5.

## Interaction for review

At the location of the current CLI selector on the right of the new conversation header, group two
labeled menus. Keep Model and Effort in the composer. At narrower widths wrap the controls onto a
second row before clipping a title, target chip or Send button.

```text
New conversation                  [ Codex ▾ ] [ UI/UX Designer ▾ ]
rasid · UI/UX Designer
Design targets   [ Browse Screens ] [ E15 Routers · r1 ] [ Add ]
                 Built · frontend/src/routes/Routers.tsx

Ask the Designer…                                  [ Send ]
```

A standalone designer is a project root. Linked designers keep their disclosure arrow and tree line.
The accent and silhouette follow the role even across different CLIs. The visual reference is the
person's Codex screenshot, adapted to the existing Shadows violet/dark identity.

| Role | Proposed original icon at sidebar size | Other surfaces |
|---|---|---|
| Planner | Three offset violet diamond layers | Role menu, draft, active header, Planner message cards |
| UI/UX Designer | Four rounded rose petals around a small cutout | Same surfaces, linked children, design offer, report and handoff |
| Future registered role | Recognizable neutral faceted outline if the installed client lacks its artwork | Use the supplied label. Unknown role never inherits Planner actions. |

## Tasks

### F1 · Replace project conversation bubbles with role icons

**Needs** B1 for identity, B2 for catalog metadata. **Files** Create `api/conversation-roles.ts`, `app/role-icon.tsx`, `app/role-icon.test.tsx`. Modify `api/threads.ts`, `app/sidebar/thread-list.tsx`, `app/conversation/{conversation,conversation-header,design-session-card}.tsx`, `test/contract-fixtures.ts`, `test/fake-daemon.ts`. Tests `app/sidebar/{project-list,sidebar}.test.tsx`, `app/conversation/design-session.test.tsx`.

- [ ] Write `same_title_distinct_roles`, `linked_child_keeps_its_role_without_parent` and `role_art_is_provider_independent`. Run the above suites plus `src/app/role-icon.test.tsx`. Expect generic message icons or missing role metadata.
- [ ] Implement `conversationRolesQuery(projectId)` and `RoleIcon({role,label,iconKey,tone})`. Use local SVG paths with a constrained icon and theme map. Use 16px sidebar and 20–24px header sizes. Use accessible role text once per link and hide decorative SVG from assistive technology. Keep run state and provider in independent controls.
- [ ] Replace `MessageSquare` in the shared `renderThread` path for roots and children. Preserve disclosure controls, selection, search, keyboard focus, nesting, title truncation and deletion. Show orphaned links at root with their original identity. Keep project role artwork separate from AYLUL profile avatars.
- [ ] Rerun F1 suites and `npm run typecheck`. Verify a third role from a fake catalog renders without adding a conditional in the tree. Commit `feat(web): identify project conversations by agent role`.

### F2 · Pick CLI and role before sending

**Needs** F1 and B3. **Files** Create `app/conversation/role-picker.tsx`. Modify `app/conversation/{draft,cli-picker,composer,composer-surface,conversation}.tsx`, `app/conversation/{first-send,draft-session,carried-send}.ts`, `api/threads.ts`, `app/project-settings/agent-setup.tsx` only for return navigation. Tests `app/conversation/{draft,conversation,aylul-composer}.test.tsx`, `api/threads.test.ts`, `app/project-settings/agent-setup.test.tsx`.

- [ ] Write `planner_is_initial_role_for_each_cli`, `switching_provider_preserves_designer_intent`, `double_send_and_failed_open_reuse_the_same_designer` and `aylul_keeps_profile_picker`. Run F2 suites. Expect the hard-coded Planner label, placeholder or request.
- [ ] Replace the draft's fixed Planner copy with the selected role. Render CLI → role from Core's catalog for roles with `standalone` in `entry_modes`. Keep model and effort tied to the chosen CLI. Use role-specific empty state and `Ask the Designer…`. A missing or incompatible selection disables Send with the server reason. Keep the chosen role visible through loading, retries and setup. Never silently switch to a different role.
- [ ] Link unavailable Claude to existing project agent setup with explicit consent. Support Codex independently, including when Claude was skipped. Returning from settings must restore the project, role and intended targets. Preserve locally typed text through the setup round trip.
- [ ] Extend `useFirstSend` with role and normalized selections. Include them in the create retry identity. Keep the legacy Planner request when appropriate. A draft abandoned before Send creates nothing. Reuse an already-created thread when opening or starting fails. Preserve images, settings, Stop and navigation if a response arrives late. Keep role immutable once created and honor existing CLI lock rules.
- [ ] Keep planning-only anchors, plan continuation and focus out of designer sends. Ask before clearing an existing Planner context. Retain compatible composer controls and a path back to Planner. Rerun F2 suites and typecheck. Commit `feat(web): choose a project role before first send`.

### F3 · Select eligible design targets and keep conversations independent

**Needs** F2, B3 and B4 for contextual evidence. **Files** Create `api/design-targets.ts`, `app/conversation/design-targets.tsx`, `app/conversation/design-targets.test.tsx`. Modify `app/conversation/{draft,conversation,design-session-card}.tsx`, `app/mockup-browser.tsx`, `stream/refresh.ts`, `test/fake-daemon.ts`. Tests `app/conversation/design-session.test.tsx`, `app/project-state/mockups-view.test.tsx`, `stream/refresh.test.tsx`.

- [ ] Write `browse_without_selection_then_add_built_screen`, `linked_scope_stays_fixed_after_parent_removal`, `lost_target_update_reuses_command` and `stale_standalone_design_has_a_recovery_path`. Run F3 suites. Expect missing picker or parent-only recovery.
- [ ] Implement `designTargetsQuery(projectId,filters)` and `extendDesignTargets(threadId,commandId,expectedScopeRevision,targets)` from the request. Include project, stable task identity, search selection and cursor in query keys. Reset paging on filter change. Preserve selection by ID and revision across pages, cap at 32 and explain unavailable rows.
- [ ] Offer Browse project Screens, Selected Screens and From task. Show revision, route, build state, matching task, file and confirmation when available. Explain that the designer can read other project screens for consistency and transitions. Label the chips as **design targets**. Do not imply selected files are the only readable files. No extra prompt for reading E14 when E15 is selected.
- [ ] In an independent session allow the person to add targets while idle. Disable edits while sending or queued. Require a fresh session for changing an existing binding. Offer-linked targets remain fixed. Show parent navigation and reports only for a real live parent. A standalone thread never gets an invented Planner link.
- [ ] Reuse the Mockups dock, original saved cards, version selection and interactive preview. For a stale Screen retain the old design and offer a new eligible selection or a Planner route if no matching task exists. Invalidate affected queries after changes and on relevant project events. Rerun F3 suites and typecheck. Commit `feat(web): choose and inspect eligible design targets`.

### F4 · Start design from a Screen or an existing task

**Needs** F3. **Files** Modify `router.tsx`, `app/project-state/{screens-view,element-panel,elements-view}.tsx`, `app/tasks/{details-tab,brief-panel}.tsx`, `app/conversation/draft.tsx`. Tests `app/project-state/screens-view.test.tsx`, `app/tasks/{task-page,brief-panel}.test.tsx`, `app/conversation/draft.test.tsx`.

- [ ] Write `design_a_built_screen`, `completed_task_opens_its_exact_screen`, `multi_screen_task_requires_selection` and `stale_deep_link_never_upgrades_the_target`. Run F4 suites. Expect missing Design controls.
- [ ] Add **Design** beside a Screen and **Design screens** on a task or saved brief. Reuse `/projects/$projectId/new` with validated search `role=ui_ux`, optional `screen_id,screen_revision` together and optional `workflow_id,version,task` together. Do not overload the Planner's `plan` search key. Only pass identifiers, never source contents.
- [ ] Resolve all entries against Core before Send. Preselect a sole exact match. Show a picker for multiple matches. Keep disabled reasons and recovery for deleted, changed, foreign or unapproved targets. Refuse partial parameters. Preserve the original task, previous links and Browser Back behavior.
- [ ] Rerun F4 suites. Commit `feat(web): open a design draft from screens and tasks`.

### F5 · Hand an approved design to a Planner

**Needs** F3 and B5. **Files** Create `app/design-handoff.tsx`, `app/project-state/design-handoff.test.tsx`. Modify `api/mockups.ts`, `app/mockup-browser.tsx`, `app/conversation/{entry,design-session-card}.tsx`, `stream/refresh.ts`. Tests `app/project-state/mockups-view.test.tsx`, `app/conversation/design-session.test.tsx`, `stream/refresh.test.tsx`.

- [ ] Write `handoff_stays_on_approved_v2_after_v3`, `repeated_confirmation_delivers_once` and `new_planner_receives_a_card_without_a_turn`. Run F5 suites. Expect missing handoff action.
- [ ] Show **Send to Planner** on approved revisions. Offer an existing live same-project Planner or a new Planner with an available CLI. Show Screen revision, mockup revision, regions, task origin and optional note before confirmation. Never auto-send on approval or on destination selection.
- [ ] Bind a stable command ID to the exact destination and revision. Retain it after uncertain replies. On success refresh threads and entries, offer **Open Planner**, and render a typed card linking to the exact revision and available source. A newer draft never changes the card. Explain that implementation needs a new task or plan version.
- [ ] Verify refusal and retry for removed destination, changed Screen and lost response. Rerun F5 suites. Commit `feat(web): send approved revisions to a project planner`.

## Joint acceptance

Run after approval using a disposable Rasid-like project. Record build, CLI pair, evidence and limitations separately from unit tests. Real provider acceptance stays with Mohammed unless explicitly delegated.

1. Register a project with no Vision. Confirm Planner works and UI/UX explains the missing prerequisite. Repeat with a Draft only. Approve a task referencing a Screen, then verify eligibility before execution, during execution and after completion.
2. Test direct Codex and Claude designers plus both crossed linked pairs. Reload, resume, search, expand and remove a parent. Check icons, distinct roles and report visibility at the supplied 847×901 size, at 390px width and on desktop, including Arabic titles and keyboard-only use.
3. Use E15 Routers as the sole target. Ask the designer to read E14 Router and follow list → details → back. Confirm it can compare shared styling and transitions without user prompts. Verify E14 save is denied until added explicitly to an independent session. Repeat with a missing language server and verify text fallback.
4. Open the same design from a completed task and a Screen. Save two revisions, run the local interaction, stop it, approve v2 and save v3. Hand v2 to both destination types in separate tests. Confirm one card per request, the original approved pin and no changes to completed work.
5. Run `npm run typecheck`, `npm run lint`, `npm run build` and `npx vitest run src/codemap.test.ts src/architecture` plus the affected suites. Verify no accidental schema drift and no writes to unrelated projects.
