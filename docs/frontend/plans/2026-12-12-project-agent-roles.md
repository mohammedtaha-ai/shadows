# Project role picker, designer workspace and conversation icons Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task after approval. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** Revised for review · 2026-12-12 · checked against `cbb8e9eb`. Product decisions confirmed. No implementation or stage entries until Mohammed approves and the shared request is accepted.


**Goal:** Let Mohammed choose an agent in New conversation, recognize each role in the sidebar, redesign existing work and send an approved revision to a Planner.

**Architecture:** The existing draft creates a thread on first Send. Core supplies roles, availability and eligible Screens. React renders the same identity in the project tree, headers and cards. Reuse the existing conversation, dock, Mockups and task views.

**Tech Stack:** React, TypeScript, Vite, TanStack Router and Query, generated OpenAPI types, existing UI components and theme tokens, SVG, Vitest.

**Spec:** [Shared request](../../shared/requests/2026-12-12-project-agent-roles.md) · [Core plan](../../backend/plans/2026-12-12-project-agent-roles.md) · [original linked flow](../../shared/requests/2026-12-10-ui-ux-mockups.md)

## Global Constraints

- Review only. Each task waits for its Core dependency and published schema. Run `npm run gen:api` from `web/` and review generated `src/api/schema.d.ts`. Never hand-edit generated types or synthesize eligibility from stage, title, file list or task status.
- Ship Planner and UI/UX only. Keep presentation extensible via the catalog with no custom-role builder. Preserve CLI choice separately from role and model. Normal projects default to Planner. Preserve the AYLUL draft, existing task executor selectors, project settings and typed links. No Desktop dependency. Do not infer tool grants from icons, role labels or the presence of a parent. Core owns the allowed actions.
- All source paths below are relative to `web/src/`. For each task update affected `contract.yaml` files and [web code map](../../frontend/codebase/README.md), including shared entries, in the same commit. Keep API calls in `api/`. Run each named Vitest suite from `web/` with `npx vitest run` followed by its listed paths.
- Keep the conversation usable with the dock open or closed. Use existing tokens in both themes, visible focus, named controls, keyboard navigation, bidirectional titles and separate non-color status cues.

## Review Focus

1. Identical Arabic titles on Planner and designer, including a removed parent, must remain distinguishable by shape and accessible name. F1.
2. A project with only Draft evidence can enable a linked offer even when the standalone picker is disabled. Changing CLI never turns a designer send into a Planner send. F2.
3. A lost first Send, stale suggestion or concurrent removal must preserve the message and latest confirmed selection in the same thread. F2, F3 and F3a.
4. A shipped r1 and current r2 must be distinguishable even when the implementation is marked built. Never silently design r2 through an r1 task. F3–F4.
5. Preserve the chosen approved version even when a newer design appears. A failed message after handoff must not create another card, Planner or turn. F5.

## Interaction for review

At the location of the current CLI selector on the right of the new conversation header, group two
labeled menus. Keep Model and Effort in the composer. At narrower widths wrap the controls onto a
second row before clipping a title, target chip or Send button.

```text
New conversation                  [ Codex ▾ ] [ UI/UX Designer ▾ ]
rasid · UI/UX Designer
Design targets   [ Browse Screens ] [ E15 Routers · r2 × ] [ Edit ]
Current r2 · Implemented r1 · Needs update
Last recorded file   frontend/src/routes/Routers.tsx

Ask the Designer…                                  [ Send ]
```

This example assumes r2 has a matching approved task. With a Draft task alone, only a Planner offer may open that design. A standalone designer is a project root. Linked designers keep their disclosure arrow and tree line.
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
- [ ] Implement `conversationRolesQuery(projectId,offerId?)` and `RoleIcon({role,label,iconKey,tone})`. Use local SVG paths with a constrained icon and theme map. Use 16px sidebar and 20–24px header sizes. Use accessible role text once per link and hide decorative SVG from assistive technology. Keep run state and provider in independent controls.
- [ ] Replace `MessageSquare` in the shared `renderThread` path for roots and children. Preserve disclosure controls, selection, search, keyboard focus, nesting, title truncation and deletion. Show orphaned links at root with their original identity. Keep project role artwork separate from AYLUL profile avatars.
- [ ] Rerun F1 suites and `npm run typecheck`. Verify a third role from a fake catalog renders without adding a conditional in the tree. Commit `feat(web): identify project conversations by agent role`.

### F2 · Pick CLI and role before sending

**Needs** F1 and B3. **Files** Create `app/conversation/role-picker.tsx`. Modify `app/conversation/{draft,cli-picker,composer,composer-surface,conversation,design-session-card}.tsx`, `app/conversation/{first-send,draft-session,carried-send}.ts`, `api/threads.ts`, `app/project-settings/agent-setup.tsx` only for return navigation. Tests `app/conversation/{draft,conversation,aylul-composer,design-session}.test.tsx`, `api/threads.test.ts`, `app/project-settings/agent-setup.test.tsx`.

- [ ] Write `planner_is_initial_role_for_each_cli`, `switching_provider_preserves_designer_intent`, `double_send_and_failed_open_reuse_the_same_designer` and `aylul_keeps_profile_picker`. Run F2 suites. Expect the hard-coded Planner label, placeholder or request.
- [ ] Replace the draft's fixed Planner copy with the selected role. Render CLI → role from the standalone catalog and use only the harness row for that entry mode. Keep model and effort tied to the chosen CLI. Use role-specific empty state and `Ask the Designer…`. A missing or incompatible selection disables Send with the server reason. Keep the chosen role visible through loading, retries and setup. Never silently switch to a different role.
- [ ] In `DesignSessionCard` keep the existing open-child link first. For a new child consume the offer-specific linked availability from Core instead of reusing standalone eligibility or checking setup alone. Key the request by project and offer ID. Show the task, Draft/Frozen label and Screen revision. Preserve old offer cards without task fields. Test `linked_draft_start_works_when_direct_is_disabled` and `old_child_reopens_after_freeze`.
- [ ] Link unavailable Claude to existing project agent setup with explicit consent. Support Codex independently, including when Claude was skipped. Returning from settings must restore the project, role and intended targets. Preserve locally typed text through the setup round trip.
- [ ] Extend `useFirstSend` with role and normalized selections. Include them in the create retry identity. Keep the legacy Planner request when appropriate. A draft abandoned before Send creates nothing. Reuse an already-created thread when opening or starting fails. Preserve images, settings, Stop and navigation if a response arrives late. Keep role immutable once created and honor existing CLI lock rules.
- [ ] Keep planning-only anchors, plan continuation and focus out of designer sends. Ask before clearing an existing Planner context. Retain compatible composer controls and a path back to Planner. Rerun F2 suites and typecheck. Commit `feat(web): choose a project role before first send`.

### F3 · Select and revise standalone targets in the same session

**Needs** F2, B3a and B4 for contextual evidence. **Files** Create `api/design-targets.ts`, `app/conversation/design-targets.tsx`, `app/conversation/design-targets.test.tsx`. Modify `app/conversation/{draft,conversation,design-session-card}.tsx`, `app/mockup-browser.tsx`, `stream/{refresh,use-project-events,use-thread-stream}.ts`, `test/fake-daemon.ts`. Tests `app/conversation/design-session.test.tsx`, `app/project-state/mockups-view.test.tsx`, `stream/refresh.test.tsx`.

- [ ] Write `browse_add_remove_and_clear_in_one_thread`, `linked_scope_stays_fixed_after_parent_removal`, `lost_target_update_reuses_command`, `r2_keeps_the_r1_implementation_visible` and `removed_target_keeps_saved_preview`. Run F3 suites. Expect missing controls or parent-only recovery.
- [ ] Implement `designTargetsQuery(projectId,filters)` and `setDesignTargets(threadId,commandId,expectedScopeRevision,targets,suggestionEntryId?)`. Include complete filters and cursor in the query key. Reset paging on filter change. Preserve selection by ID and revision across pages. Keep current task binding visible. Offer browse, selected and task views.
- [ ] Render current Screen revision, implemented revision, execution evidence, route, matched tasks, links and file/symbol details. Show “Needs update” when Core returns `behind`, including when `build_state` is built. Distinguish never built, missing and unconfirmed files. A Draft-only r2 offers a Planner route. If Core reports a newer Draft workflow revision, show the refreshed requirements before retrying a draft save. Keep the last implementation visible even if the current Screen has no eligible tasks.
- [ ] Offer Edit, Add, Remove, Clear and Confirm selection on standalone sessions. Review the complete proposed set before PUT. Allow clearing the last or stale target, across 0–32 distinct Screens. Keep the thread ID, typed text, model, history, saved cards and approvals. Explain that scope controls saves and that the designer can still read other project Screens for consistency and transitions. No approval prompts for reading related files.
- [ ] Disable scope mutation while sending, running or queued. On an uncertain reply reuse the original request. Refetch on conflict or replay and preserve the user's pending edits for comparison. Never replace a newer selection with a late response. Invalidate the active thread, project list, roles, targets and related cards on `DesignTargetsChanged`, `DesignTargetSuggestionResolved`, workflow edits/freezes, archive changes, Screen or CodeRecord changes and reconnect. Use event project/thread IDs and fetch current entries. Linked scopes stay fixed with no editor. Parent removal never makes a child editable.
- [ ] Keep the interactive Mockups dock and old revision links. If an approved target changes, show eligible replacements for explicit reselection in the same standalone thread. For linked work show the original Planner when available. With no eligible task return to planning. Run F3 suites plus `src/stream/use-project-events.test.tsx` and `src/stream/use-thread-stream.test.tsx` and typecheck. Commit `feat(web): edit designer targets without losing the conversation`.

### F3a · Review suggestions from the designer

**Needs** B3a and F3. **Files** Create `app/conversation/design-target-suggestion.tsx` and `app/conversation/design-target-suggestion.test.tsx`. Modify `app/conversation/entry.tsx`, `api/design-targets.ts`, `stream/refresh.ts` and `test/fake-daemon.ts`.

- [ ] Add `suggestion_requires_person_confirmation`, `dismiss_does_not_change_targets`, `two_tabs_do_not_overwrite_scope` and `resolved_card_survives_reload`. Run the new suite. Expect no card.
- [ ] Render `DesignTargetSuggestion` from the typed entry. Show rationale, already-selected targets and checkboxes for eligible additions. Keep source Screen IDs and revisions alongside translated names. Support keyboard selection and Arabic text. Rendering a proposal sends no request.
- [ ] Confirm only checked additions plus the existing set using F3's PUT with the card's own `base_scope_revision` and entry ID. Cancel calls the dismiss route once. Never invent an acceptance on behalf of the user. Preserve the command on uncertain delivery. Disable pending, resolved, stale, copied and foreign cards. Offer the current editor after a conflict. A linked conversation never displays selection controls.
- [ ] Rerun the new suite, `src/app/conversation/design-targets.test.tsx` and `src/stream/refresh.test.tsx`. Verify a stale tab cannot restore an already removed target. Commit `feat(web): confirm or dismiss suggested design targets`.

### F4 · Start design from a Screen or an existing task

**Needs** F3. **Files** Modify `router.tsx`, `app/project-state/{screens-view,element-panel,elements-view}.tsx`, `app/tasks/{details-tab,brief-panel}.tsx`, `app/conversation/draft.tsx`. Tests `app/project-state/screens-view.test.tsx`, `app/tasks/{task-page,brief-panel}.test.tsx`, `app/conversation/draft.test.tsx`.

- [ ] Write `design_a_built_screen`, `completed_task_opens_its_exact_screen`, `multi_screen_task_requires_selection` and `stale_deep_link_never_upgrades_the_target`. Run F4 suites. Expect missing Design controls.
- [ ] Add **Design** beside a Screen and **Design screens** on a task or saved brief. Reuse `/projects/$projectId/new` with validated search `role=ui_ux`, optional `screen_id,screen_revision` together and optional `workflow_id,version,task` together. Do not overload the Planner's `plan` search key. Only pass identifiers, never source contents.
- [ ] Resolve all entries against Core before Send. Preselect a sole exact match. Show a picker for multiple matches. Keep disabled reasons and recovery for deleted, changed, foreign or unapproved targets. For a Draft-only task, offer a route to its Planner to request linked design. Preserve the visible difference between a completed r1 and an eligible r2. The r1 shortcut never preselects r2. Refuse partial parameters. Preserve the original task, previous links and Browser Back behavior.
- [ ] Rerun F4 suites. Commit `feat(web): open a design draft from screens and tasks`.

### F5 · Choose reference-only or ask the Planner

**Needs** F3 and B5. **Files** Create `app/design-handoff.tsx` and `app/project-state/design-handoff.test.tsx`. Modify `api/mockups.ts`, `app/mockup-browser.tsx`, `app/conversation/{entry,design-session-card}.tsx`, `stream/refresh.ts`. Reuse `api/{threads,sessions,harnesses}.ts` for queue, current choices and catalog. Tests `app/project-state/mockups-view.test.tsx`, `app/conversation/design-session.test.tsx`, `api/threads.test.ts`, `stream/refresh.test.tsx`.

- [ ] Add `handoff_stays_on_approved_v2_after_v3`, `reference_only_posts_no_message`, `confirmed_question_starts_or_waits`, `retry_only_the_failed_question` and `reload_never_autosends`. Run F5 suites. Expect missing actions.
- [ ] Offer **Send to Planner** on approved designs only. Use a live same-project Planner or a new Planner with an available CLI. Show the exact Screen and design revisions, regions, task origin and optional note. Default to **Send reference**. Approval, choosing a recipient, cancel, closing the dialog or reloading cannot trigger a handoff.
- [ ] **Send and ask Planner** adds an editable question and visible destination model, mode and effort using the existing session or CLI choices. Disable it for missing settings, empty text or an unsupported provider. Explain that a busy Planner queues the message. Confirm the exact text and revision before sending. If confirmation inputs change, discard the obsolete attempt. Never create a new Planner merely to populate a picker.
- [ ] Persist the reference first via the shared handoff POST. For Ask only, call the existing `queueMessage(threadId, commandId, prompt, settings, {clientTab: tabId()})` once with the returned destination, follow-up ID, prompt and settings after confirmation. Never use the designer’s model or draft sentinel as the Planner’s model. Show **Started**, **Queued**, or **Reference delivered · Retry message** from actual outcomes. On uncertain first response replay the handoff ID. On uncertain queue response reuse the same question ID and payload. Never issue a second card or manufacture a new operation on retry. Preserve recovery from the destination card after reload with an explicit retry action only. Never send from a copied card.
- [ ] Refresh thread lists, entries, queue and operations as appropriate. Offer **Open Planner** and exact revision links. A linked task can receive the approved pin in its existing Draft. Delivered work gets an improvement task. Show refusal for stale or removed destinations. Preserve previous tasks and keep approval separate.
- [ ] Rerun F5 suites. Commit `feat(web): send a design reference or ask the planner explicitly`.

## Joint acceptance

Run after approval using a disposable Rasid-like project. Record build, CLI pair, evidence and limitations separately from unit tests. Real provider acceptance stays with Mohammed unless explicitly delegated.

1. Start before Vision and verify both design paths are blocked. At Plans with no task neither path opens. Add a Draft task pin, verify direct creation remains disabled, accept a linked offer, approve and pin its design, then approve the plan once. Verify independent access before, during and after execution.
2. Test direct Codex and Claude designers plus both crossed linked pairs. Reload, resume, search, expand and remove a parent. Check icons, distinct roles and report visibility at the supplied 847×901 size, at 390px width and on desktop, including Arabic titles and keyboard-only use.
3. Start with E15 Routers. Read E14 Router and follow list → details → back without expanding save access. Dismiss one suggestion, confirm another to add E14, save, remove E14 and verify a new E14 save fails while its preview remains. Clear and reselect within the same thread. Repeat with a missing language server and verify text fallback.
4. Advance E15 to r2 with completed r1 in an archived plan. Check the r1 file and “Needs update” remain visible. Test no task, Draft-only and approved r2 in turn. Verify a stale second tab cannot overwrite a confirmed edit.
5. Open the same design from a completed task and a Screen. Save two revisions, try the local interaction, approve v2 and save v3. Send v2 as reference only to a new Planner and verify zero turns. Ask an existing Planner about v2 with explicit confirmation. Exercise idle and busy cases, replay a lost reply, and verify one card and at most one requested turn per action. Confirm old task records did not change.
6. Run `npm run typecheck`, `npm run lint`, `npm run build` and `npx vitest run src/codemap.test.ts src/architecture` plus the affected suites. Verify no accidental schema drift and no writes to unrelated projects.
