# Extensions marketplace and project agent settings Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Put Extensions above Settings, browse each provider's real catalog and manage instructions, skills, plugins and MCP from a selected project role.

**Architecture:** Keep the current Shell and TanStack Router. A lazy Extensions page owns the single writable native item detail. Project settings links to it using generated API hooks and a typed return destination. The browser displays Core's capabilities and never operates a CLI or reads a plugin folder.

**Tech Stack:** React, TypeScript, TanStack Router and Query, Vite, Lucide, Vitest, happy-dom, existing OpenAPI transport and Shadows UI tokens.

**Spec:** [Visual contract](../specs/2026-12-13-native-extensions/README.md) · [Extensions reference](../specs/2026-12-13-native-extensions/shadows-extensions.html) · [API and errors](../../shared/requests/2026-12-13-native-extensions.md) · [backend tasks](../../backend/plans/2026-12-13-native-extensions.md)

## Global Constraints

- Review draft at `3363ed21`. Only move approved tasks to `docs/frontend/stages.md`. Keep the reference folder after plan cleanup. Use existing components and theme tokens. The sole approved reference is `shadows-extensions.html`. Follow its Agent access view for Project settings. One native item detail owns all assignments, with no second settings editor.
- Use the existing global `SettingsDialog` for AYLUL library imports and MCP secret editing. Preserve current modes, onboarding, code links, removal guard and the person’s unsaved work.
- Never derive permissions from plugin names, CLI choice, disabled status of a new conversation or prior installation. Display Core's real scope, effect and timing. A stale/partial inventory cannot enable access.
- Catalog query maximum 160 characters, default 40 rows and maximum 100. One access save sends 1–100 distinct changed pairs only. CLI identifiers `codex` and `claude-code`, role identifiers `planner` and `ui_ux`.
- Review 390 px, 736 px, 945 px and 1440 px widths, including 945 × 901, both themes, keyboard navigation, reduced motion and mixed Arabic/English. Avoid horizontal page scroll and color-only state.
- Use the shared API transport. Generated `src/api/schema.d.ts` changes only via `npm run gen:api` from `web/`. Do not embed production features in the documentation previews.

## Review Focus

1. Switching project or CLI with an edited instruction must keep the correct draft and never display another project's text. F1 and F6.
2. A late Codex result must not replace Claude search results or append the wrong cursor. F2.
3. A package may be installed yet unassignable, or absent while a saved grant survives. Keep exact revocation reachable without enabling new access. F3 and F5.
4. Interrupted installation, double-clicks and a reload during removal must preserve the operation identity. F4.
5. The original project can be removed while the marketplace is open. Never assign to the next project or drop a draft on return. F6 and F7.

---

## File map and task conventions

Paths in packets are relative to `web/src/` unless prefixed with `docs/`. Expand braces literally. Tests use `startApp(url, answers)`, `app.button(name)`, `app.calls`, `app.bodies` and `until` from `test/test-app.tsx`. Interact through real routes and the existing fake daemon. Tests live with their owning feature. Every task adds the exact touched module contracts and the hand-maintained `docs/frontend/codebase/README.md` to its Touch list, plus its approved stage entry.

| Bundle | Files and responsibility |
|---|---|
| API | `api/{native-extensions.ts,contract.yaml,schema.d.ts}`, `test/{fake-daemon,contract-fixtures}.ts`. Query definitions, transport mutations and typed fixtures only. Regenerate against published backend changes and review the diff. |
| Route | `router.tsx`, `app/navigation/{index.ts,index.test.ts,contract.yaml}`. Typed parameters and existing modal search preservation. |
| Market | `app/extensions/{extensions-page.tsx,contract.yaml}`. Own the catalog shell and details. Register `app/extensions/**` as owner `extensions` with public lazy entry `app/extensions/extensions-page.tsx`, allowed dependencies `api, ui, shared, navigation`. Add `extensions` to composition only. |
| Project | `app/project-settings/{project-settings.tsx,contract.yaml}`. Keep role-specific editors separate from project-wide choices. No imports from private marketplace modules. |

**Verification protocol.** All commands run from `web/`. For each API task first regenerate the types. For every green step run the specified focused command, `npx vitest run src/codemap.test.ts src/architecture.test.ts`, `npm run typecheck`, `npm run lint`, `npm run build` and `git diff --check`. Review generated types for mismatches. No blanket gate skips. Stage only the expanded packet files with `git add --`, review `git diff --cached --check` and commit with the indicated subject. No production data in fixtures. Run the full web gate before the branch PR.

### Task F1: Reorganize project settings by agent and preserve the current features

**Needs:** Visual approval and accepted packet. Uses current APIs independently of B1.

**Files:**
- Create: `app/project-settings/{settings-nav,agent-settings,settings-drafts}.tsx`, `app/project-settings/agent-settings.test.tsx`
- Modify: Project + Route, `app/project-settings/{instructions-editor,planner-switches,designer-settings,agent-setup}.tsx`, `docs/frontend/specs/2026-10-20-settings-dialog-design.md`
- Test: `app/project-settings/{agent-settings,project-settings,project-modes,planner-switches,agent-setup,code-index,remove-project}.test.tsx`

**Interfaces:**
- Consumes: `conversationRolesQuery(projectId)`, `roleAppearance(catalog,role)`, `RoleIcon`, `InstructionFields({projectId,saved,designer?})`, existing role switches, `AgentSetup({projectId,focused})` and project controls.
- Produces: `ProjectSettingsSearch = {setup?:"ui-ux", section?:"agents"|"general"|"modes"|"code", role?:"planner"|"ui_ux", cli?:"codex"|"claude-code", panel?:"instructions"|"access"}`. `AgentSettings({projectId, role, cli, panel}: AgentSettingsProps): JSX.Element`.

- [ ] **1. Write `keeps_each_instruction_draft_in_its_scope`** in the named test target. Type a Planner draft, switch to design, change CLI, refresh the saved version and switch back. Open another project. Test the existing setup link separately.

```ts
expect(planner.value).toBe("راجع الشاشات قبل التخطيط")
expect(designer.value).not.toBe(planner.value)
expect(otherProject.value).not.toBe(planner.value)
expect(app.button("Install agent")).toBeDefined()
```

- [ ] **2. Prove red.** Run `npx vitest run src/app/project-settings`. Expect role navigation absent and mixed settings visible.
- [ ] **3.** Implement the agent/project selector and role appearance from the catalog. Use the single horizontal Planner / UI/UX Designer chooser from the Agent access view. Default to Planner, Agent access and the requested supported CLI, with Claude Code as Planner fallback and Codex as designer fallback. Keep both role settings discoverable before a project has eligible screens. Handle unknown roles without granting Planner access. Preserve setup=ui-ux as priority navigation to the Claude designer consent flow, including Skip, conflict and successful return.
- [ ] **4.** Keep the role’s existing instructions, CLAUDE.md, built-in prompt and starter skills in an expandable Instructions section alongside the Agent access list. Claude designer with no editable native additions shows the managed agent setup and actual limitations. Expose only existing supported skills/MCP per pairing. Keep one grouped access list. Omit native assignments until Core provides them. Keep General, Allowed modes and Code access independent of role. Preserve the project removal guard and ordered mode writes.
- [ ] **5.** In settings-drafts.tsx hold an in-memory draft and last save attempt per project and instruction owner. Share Planner text across CLIs, isolate designer text, preserve changes typed during refetch or save, and support Discard to latest base. Reuse existing command identities. Keep direct-save switches visibly separate. Update existing suites to navigate to their controls, preserving all original assertions.
- [ ] **6. Verify.** Rerun `npx vitest run src/app/project-settings`. Expect existing settings journeys plus draft separation, direct setup and keyboard selection pass. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(web): organize project settings by agent and project scope"`

### Task F2: Open Extensions above Settings and browse both markets

**Needs:** B1 and B2 schemas. F1 can ship separately.

**Files:**
- Create: `app/extensions/{extensions-page.tsx,marketplace.tsx,catalog-search.tsx,contract.yaml,marketplace.test.tsx}`, `api/{native-extensions.ts,native-extensions.test.ts}`
- Modify: API + Route + Market, `app/sidebar/{sidebar.tsx,contract.yaml}`, `app/settings/{sections/plugins.tsx,contract.yaml}`
- Test: `api/native-extensions.test.ts`, `app/extensions/marketplace.test.tsx`, `app/sidebar/sidebar.test.tsx`, `app/settings/plugins.test.tsx`

**Interfaces:**
- Consumes: B1–B2 `GET /api/extensions/native/{cli}` through `client.GET` and `unwrap`. Existing workspace, narrow sidebar and Settings dialog.
- Produces: `ExtensionsPage(): JSX.Element` at `/extensions`. `nativePages(cli: NativeCli, tab: NativeTab, q: string)` returns infinite query options yielding `NativePage`. `NativeTab = "marketplace"|"installed"|"skills"|"mcp"`.

- [ ] **1. Write `late_codex_page_cannot_replace_claude`** in the named test target. Delay a second Codex page, switch to Claude Code and search. Resolve the old response and simulate a Codex timeout. Inspect the actual sidebar order.

```ts
expect(sidebarLabels.slice(-2)).toEqual(["Extensions", "Settings"])
expect(app.text()).toContain("Claude result")
expect(app.text()).not.toContain("Late Codex row")
expect(app.calls.filter(v => v.startsWith("POST "))).toEqual([])
```

- [ ] **2. Prove red.** Run `npx vitest run src/api/native-extensions.test.ts src/app/extensions/marketplace.test.tsx src/app/sidebar/sidebar.test.tsx src/app/settings/plugins.test.tsx`. Expect missing Extensions entry or missing route.
- [ ] **3.** Add lazy route and typed provider/tab search in router.tsx. Add one active Extensions link above the existing global Settings row in Shadows. Keep the footer connection state, narrow drawer close, focus and AYLUL workspace. Keep Settings → Plugins & Skills for local imports and expose a separate native browse link.
- [ ] **4.** Implement the provider switch, Marketplace and Installed tabs, query-specific pagination and explicit refresh. Use the generated query shape. Cancel obsolete reads, key by daemon context, CLI, tab and trimmed search, reject mixed snapshots and discard old pages on profile change. Reset cursor on search and on expired snapshot. Disable implicit retries for unavailable providers. Keep the other CLI usable.
- [ ] **5.** Render a two-column list with local icon fallbacks, honest counts and accessible Installed cues. Hide the feature banner unless a valid featured record exists. Use provider copy as text, no raw HTML or remote images. Show a skeleton, empty search with Clear, unavailable, timeout with Retry, unsupported and stale states. Keep actions hidden until F3/F4.
- [ ] **6. Verify.** Rerun `npx vitest run src/api/native-extensions.test.ts src/app/extensions/marketplace.test.tsx src/app/sidebar/sidebar.test.tsx src/app/settings/plugins.test.tsx`. Expect correct route, independent responses, preserved Settings and usable narrow sidebar. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(web): browse native marketplaces from the Shadows sidebar"`

### Task F3: Inspect components and show who manages each extension

**Needs:** F2 and B3

**Files:**
- Create: `app/extensions/{extension-detail,component-list}.tsx`, `app/extensions/extension-detail.test.tsx`
- Modify: API + Market + Route, `app/extensions/marketplace.tsx`
- Test: `app/extensions/{marketplace,extension-detail}.test.tsx`, `api/native-extensions.test.ts`

**Interfaces:**
- Consumes: B3 `GET /api/extensions/native/{cli}/items/{item}` and component tabs, F2 `nativePages`.
- Produces: `nativeDetailQuery(cli: NativeCli, item: string)` returning query options for `NativeDetail`. `ExtensionDetail({cli,item,onBack}: DetailProps): JSX.Element`. Optional validated `item` in route search.

- [ ] **1. Write `incomplete_inventory_never_promises_role_access`** in the named test target. Open an installed plugin with unknown inventory, then a complete package with two qualified child skills. Follow one child and return.

```ts
expect(app.text()).toContain("Inventory unavailable")
expect(app.button("Save access")).toBeUndefined()
expect(app.text()).not.toContain("0 skills")
expect(restoredSearch.value).toBe("superpowers")
```

- [ ] **1a. Write `missing_detail_keeps_the_selected_key`.** Return 404 for a selected item, then simulate a timeout. Verify the route keeps the original key, Back and Retry, with no automatic navigation or package actions.

```ts
expect(app.text()).toContain("Extension unavailable")
expect(new URLSearchParams(window.location.search).get("item")).toBe("k1")
expect(app.button("Install in Codex")).toBeUndefined()
```

- [ ] **2. Prove red.** Run `npx vitest run src/app/extensions src/api/native-extensions.test.ts`. Expect missing detail view or unresolved components.
- [ ] **3.** Render Skills and MCP servers from their own tab responses. Navigate by opaque item key. Render CLI, source market, version when provided, scope, status, parent, included components and impact. A missing or unavailable component stays visible with the server reason. No install button for standalone entries lacking an action.
- [ ] **4.** Preserve provider, source tab, prior item, search, pagination and scroll position on Back, including a direct-link fallback. Reset a detail on provider change. Restore focus to the invoking row. Test identical names, partially loaded pages and error states. When detail disappears or becomes unavailable, keep the route, opaque key and selected project. Show **Extension unavailable** with Retry and Back. Suppress stale package actions even if a cached detail was previously successful. F5 adds revoke-only controls within this same detail.
- [ ] **5. Verify.** Rerun `npx vitest run src/app/extensions src/api/native-extensions.test.ts`. Expect no enabled controls on unknown inventory, stable parent identity and list restoration. Apply the plan's verification protocol.
- [ ] **6. Commit.** `git commit -m "feat(web): inspect native extension components and availability"`

### Task F4: Confirm native changes and recover a lost result

**Needs:** F3, B4 and B5 routes

**Files:**
- Create: `api/native-changes.ts`, `app/extensions/{change-review.tsx,change-attempt.ts,change-review.test.tsx}`
- Modify: API + Market, `app/extensions/extension-detail.tsx`
- Test: `app/extensions/change-review.test.tsx`, `api/native-extensions.test.ts`

**Interfaces:**
- Consumes: B4–B5 change, status and reconcile routes. `attemptFor(previous: Attempt|null, request: unknown): Attempt`. Existing confirmation UI.
- Produces: `changeNative(cli: NativeCli, body: NativeChange): Promise<NativeReceipt>`, `nativeReceipt(cli: NativeCli, id: string): Promise<NativeReceipt>`, `reconcileNative(cli: NativeCli, id: string, commandId: string): Promise<NativeReceipt>`.

- [ ] **1. Write `lost_install_and_reload_preserve_one_attempt`** in the named test target. Double click confirm, lose the response, remount, open Check status, then reconcile unknown to observed_present. Cancel a removal before submission.

```ts
expect(app.calls.filter(c => c === "POST /api/extensions/native/codex/changes")).toHaveLength(1)
expect(statusCall).toContain(originalId)
expect(app.calls.filter(c => c.endsWith("/reconcile"))).toHaveLength(1)
expect(accessWrites).toHaveLength(0)
```

- [ ] **2. Prove red.** Run `npx vitest run src/app/extensions/change-review.test.tsx src/api/native-extensions.test.ts`. Expect review actions and status recovery missing.
- [ ] **3.** A list plus opens review. Show exact CLI, profile, package, marketplace, scope, version, components, installation effects and who may be affected by removal. Limit actions to the reviewed descriptor. Confirm with Install in … or Remove from …. Cancel sends nothing. Setup-required guidance remains provider-owned.
- [ ] **4.** Retain unresolved command identity and immutable review fields in sessionStorage keyed by daemon, CLI, profile and item before sending. Store no secret, raw output or path. If storage is unavailable, surface the limitation and retain the attempt in memory. No automatic write retries. After reload use status, then explicit reconciliation. A missing receipt after transport loss permits only an explicit retry of the identical request and ID. Conflicts require a new review.
- [ ] **5.** Refresh affected installed, marketplace, component and access queries only after a verified outcome. A successful install offers review of access without granting anything. Distinguish observed state from confirmed success. Test 404, 409, setup_required, unexpected profile, provider switch while pending and both terminal states.
- [ ] **6. Verify.** Rerun `npx vitest run src/app/extensions/change-review.test.tsx src/api/native-extensions.test.ts`. Expect one command identity per attempt, explicit status recovery and no automatic assignment. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(web): review native changes and recover uncertain results"`

### Task F5: Assign capabilities from an item or a role without changing installation

**Needs:** F1, F3, F4, B6. B7/B8 determine which rows can be enabled.

**Files:**
- Create: `api/native-access.ts`, `app/extensions/{native-access-editor.tsx,native-access-editor.test.tsx}`, `app/project-settings/agent-extensions.tsx`
- Modify: API + Market + Project + Route, `app/extensions/{extension-detail,change-review}.tsx`, `app/project-settings/agent-settings.tsx`
- Test: `app/extensions/native-access-editor.test.tsx` (new), `app/project-settings/agent-settings.test.tsx`, `app/extensions/extension-detail.test.tsx`

**Interfaces:**
- Consumes: B6 project native-access GET and PUT, generated `NativeAccess`, `NativeRule`, `SavedGrant`, `AccessEdit` and `AccessSaved`. Existing separate local library endpoints.
- Produces: `nativeAccessQuery(projectId: string, cli: NativeCli)` returns query options for `NativeAccess`. `saveNativeAccess(projectId: string, cli: NativeCli, edit: AccessEdit): Promise<AccessSaved>`. `NativeAccessEditor({projectId,cli,item}: NativeAccessProps): JSX.Element` lives only in the item detail. `AgentExtensions({projectId,cli,role}: AgentExtensionsProps): JSX.Element` lists the selected role’s effective assignments.
- `NativeAccessProps = {projectId: string, cli: NativeCli, item: string, profileId: string, role?: ProjectRole}`. The item is the opaque key. Validate the access context on direct links. When no role was selected, show a separate labeled revoke action for each saved match, never a blanket revoke.

- [ ] **1. Write `cannot_grant_provider_or_stale_access`** in the named test target. Show two roles for one item in p1. Only designer is assignable. Edit that row and receive a concurrent 409. Try the provider-only detail, stale access and an explicit revoke.

```ts
expect(app.checkbox("Planner")).toBeUndefined()
expect(payload.changes).toEqual([{item_key:"k1",item_revision:"r2",role:"ui_ux",enabled:true}])
expect(app.text()).toContain("Review changes")
expect(uninstallCalls).toHaveLength(0)
```

- [ ] **1a. Write `missing_package_can_be_revoked_from_agent_access`** in `app/extensions/extension-detail.test.tsx`. Navigate from p1 → UI/UX Designer → Codex → Agent access with `rules=[]`, `complete=false` and a saved k1/r2 decision for that role. Return detail 404, then repeat with a timeout, an identically named replacement and a newer revision. Confirm the exact saved revoke and refetch access. Repeat with Cancel, a removed project and a competing edit.

```ts
expect(app.button("Revoke access")).toBeDefined()
expect(app.button("Install in Codex")).toBeUndefined()
expect(accessWrites).toEqual([expect.objectContaining({
  expected_profile: "profile-a", expected_revision: 7,
  changes: [{ item_key: "k1", item_revision: "r2", role: "ui_ux", enabled: false }]
})])
expect(app.calls.filter(c => c.startsWith("POST ") && c.includes("/changes"))).toEqual([])
expect(otherRoleOrProjectWrites).toHaveLength(0)
```

- [ ] **2. Prove red.** Run `npx vitest run src/app/extensions/native-access-editor.test.tsx src/app/project-settings src/app/extensions`. Expect missing access editor or a lost saved row after detail failure.
- [ ] **3.** Register the editor inside Market. Accept project and CLI explicitly. Agent access on the marketplace takes the person to the same project view after choosing a project. The project view lists items for one role as status rows. Each row opens the existing marketplace detail for its opaque key. Only that detail renders the role switches for one item in one project. Avoid importing private pages into each other. Keep the applicable native profile label visible.
- [ ] **4.** Start unchecked for new grants. Render writable controls only for exact agent rows. Render Managed by …, built-in, blocked reason, unavailable, changed package and explicit stale-revoke states. Present what the provider actually includes separately from the saved preference. Preserve supported local skill and MCP switches under a distinct Local library group.
- [ ] **4a.** In `agent-extensions.tsx` merge the selected role's `saved` references with live rules by exact scoped item key. Keep unmatched or replaced approvals as unavailable rows using their saved key and revision. Render a short identifier for missing metadata, with the full key accessible. A stale row opens the same detail with explicit project, CLI, profile, role and item key. Never match by name or rely on a cached package.
- [ ] **4b.** Fetch NativeAccess independently of detail success. In `extension-detail.tsx` keep `NativeAccessEditor` mounted by opaque item key even on 404 or provider failure. For an unavailable or replaced item with a verified live project and exact saved tuple render only **Revoke access** and **Cancel** as change actions. Show the original CLI, role, project, saved revision and timing. Never preselect another role. If access itself is unavailable or the profile changed, offer Retry or Back without writing.
- [ ] **4c.** Send the exact saved reference with `enabled:false`, the current access revision and profile, even when `complete=false`. Do not call the package change endpoint. On 409 refetch and require review without retargeting. On successful acknowledgment refresh the original project's access list and return focus to the next available row or list heading. Verify the revoked reference is absent and other saved assignments remain.
- [ ] **5.** Stage a sorted delta in memory and submit one revision-checked PUT. Cancel restores latest verified data. Disable Save for unchanged, incomplete new grants or over 100 changes. Use `attemptFor` on the immutable sorted body. Preserve edits on a 409 or a lost response. Retry identical saves explicitly with the original ID. Refetch after acknowledgement without replaying an old edit over a newer revision. Never clear a newly edited value on late success. Show next-open or new-session timing. Explain that a fresh conversation may be needed after revocation and that the existing history remains available.
- [ ] **6. Verify.** Rerun `npx vitest run src/app/extensions/native-access-editor.test.tsx src/app/project-settings src/app/extensions`. Expect no speculative rights, independent provider roles and explicit conflict review. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(web): edit verified agent access by project and CLI"`

### Task F6: Make Browse marketplace a round trip from the selected agent

**Needs:** F1–F5

**Files:**
- Create: `app/extensions/marketplace-return.test.tsx`, `app/project-settings/draft-provider.tsx`
- Modify: Route + Market + Project, `app/{shell.tsx,project-settings/index.ts,project-settings/settings-drafts.tsx,project-settings/agent-settings.tsx,project-settings/agent-extensions.tsx,extensions/extension-detail.tsx,extensions/change-review.tsx}`, `app/sidebar/sidebar.tsx`
- Test: `app/extensions/marketplace-return.test.tsx`, `app/navigation/index.test.ts`, `app/project-settings/project-settings.test.tsx`

**Interfaces:**
- Consumes: F1 `ProjectSettingsSearch` and in-memory drafts, F2 route, F5 access editor, project and role queries.
- Produces: `ExtensionReturn = { projectId: string, role: "planner"|"ui_ux", cli: "codex"|"claude-code", panel: "access" }` in navigation. `readExtensionReturn(input: Record<string, unknown>): ExtensionReturn | undefined`. `SettingsDraftProvider({children}: {children: ReactNode}): JSX.Element` exported through the existing project-settings entry.

- [ ] **1. Write `return_never_substitutes_a_removed_destination`** in the named test target. Enter from p1 / Designer / Codex / Agent access with a dirty instruction, change provider inside Extensions and remove p1 while p2 remains. Repeat without removal to verify restoration.

```ts
expect(app.text()).toContain("Project unavailable")
expect(app.calls.some(c => c.startsWith("PUT /api/projects/p2/"))).toBe(false)
expect(restoredDraft.value).toBe("Keep the existing layout")
expect(restoredPanel).toBe("access")
```

- [ ] **2. Prove red.** Run `npx vitest run src/app/extensions/marketplace-return.test.tsx src/app/navigation/index.test.ts src/app/project-settings/project-settings.test.tsx`. Expect route loses context or draft on unmount.
- [ ] **3.** Map Browse marketplace to the selected CLI’s Marketplace tab with an explicit validated return tuple. Validate all fields together. Reject arbitrary redirect URLs, malformed provider/role pairs and missing projects. Preserve root modal search and browser back. Sidebar entry can prefill a visible current project. From global entry require an explicit selection before assignment.
- [ ] **4.** Keep the originating tuple separate from the provider currently browsed. Switching CLI cannot silently change the original target. Hide the suggested assignment until switched back or deliberately selecting a new valid destination. Show target above Save access and return to the exact project, CLI, role and panel after save or cancel. If the project vanished retain global browsing.
- [ ] **5.** Place F1 draft state above the route outlet via the project-settings public entry, isolate by daemon/project/instruction owner, retain only in memory, and clear removed projects. Warn before full reload with unsaved work. Never serialize prompts into search, analytics or session storage. Test focused setup, Back after cancel, another project with the same name and the original role becoming unavailable.
- [ ] **6. Verify.** Rerun `npx vitest run src/app/extensions/marketplace-return.test.tsx src/app/navigation/index.test.ts src/app/project-settings/project-settings.test.tsx`. Expect correct return and draft preservation with no silent fallback. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "feat(web): preserve agent context across marketplace visits"`

### Task F7: Validate the approved layout and release paths

**Needs:** F6, B9. Live CLI evidence is separate from browser fixture acceptance.

**Files:**
- Create: `app/extensions/extension-flow.test.tsx`, `docs/evidence/2026-12-13-extensions-web.md` (use actual run date)
- Modify: Market + Project, `app/{sidebar/sidebar.tsx,sidebar/contract.yaml,extensions/marketplace.tsx,extensions/extension-detail.tsx,project-settings/settings-nav.tsx}` for verified layout corrections only
- Test: `app/extensions/extension-flow.test.tsx` (new), `app/sidebar/sidebar.test.tsx`, `app/settings/plugins.test.tsx`, `app/project-settings/agent-setup.test.tsx`

**Interfaces:**
- Consumes: Published protocol, actual router and Shell, the approved Extensions HTML reference. Use synthetic projects p1/p2 and a disposable service for writes.
- Produces: `async function runAgentJourney(cli: NativeCli, role: ProjectRole): Promise<void>` in the flow test, plus a dated matrix with widths, themes, branch SHA and exact observed results.

- [ ] **1. Write `agent_marketplace_keyboard_round_trip`** in the named test target. Run all four CLI/role pairings. Check Escape cancellation and keyboard focus after returning from detail on the second page. Prove the failure by removing the fixture target during a pending request, then restore a valid target in a separate success case.

```ts
expect(document.activeElement).toBe(restoredTriggerForSameKey)
expect(app.button("Browse marketplace")).toBeDefined()
expect(app.calls.filter(c => c.includes("/changes") && c.startsWith("POST"))).toHaveLength(0)
expect(app.text()).toContain("Project unavailable")
```

- [ ] **2. Prove red.** Run `npx vitest run src/app/extensions/extension-flow.test.tsx`. Expect missing focus restoration or stale target state before final integration.
- [ ] **3.** Implement the focus return by stable item key and panel, restoring the prior list window before focus and falling back to the search field if the item has disappeared. Add focused coverage of keyboard tab order, CLI unavailable, long Arabic names, unsaved drafts, component loading and disabled controls. Keep Settings, connection status, sidebar search and existing project tree actions reachable.
- [ ] **4.** Compare the catalog, item detail and Agent access states of the single reference with the actual web routes at all four widths, sidebar shown and hidden, light/dark, keyboard and reduced motion. Inspect long text wrapping, clipping, focus rings, modal escape, status announcements and the permission message after reopening a thread. Fix only reproduced visual deviations. Include the exact flow from a designer panel, installed detail, change review and removal cancellation.
- [ ] **5.** Record fixture results and a separate real CLI/browser log review with versions and sanitized evidence. Use disposable approved profiles for any actual installation. No live account changes merely to fill the report. Mark unavailable combinations explicitly and keep them gated. Cross-link the backend evidence by actual filename.
- [ ] **6. Verify.** Rerun `npx vitest run src/app/extensions/extension-flow.test.tsx`. Expect complete foreground journeys and dated distinctions between automated, screen and provider verification. Apply the plan's verification protocol.
- [ ] **7. Commit.** `git commit -m "test(web): cover native extension journeys and responsive settings"`

### Task F8: Show the Claude catalog in publisher sections

**Needs:** B10. Approved by Mohammed on 2026-12-14: build the Marketplace tab as [`catalog-sections.html`](../specs/2026-12-13-native-extensions/catalog-sections.html).

**Files:**
- Modify: API, Market (`app/extensions/{marketplace,extensions-page}.tsx`, their tests and `contract.yaml`), `docs/frontend/codebase/README.md`

- [ ] **1.** With no search, the Marketplace tab shows, from `NativePage.marketplaces`: an `official` section ("From Anthropic" for Claude Code, "From OpenAI" for Codex), heading "Most installed", its six first items read with `marketplace=<name>&order=installs`, each row showing its install count ("483K installs"); a `directory` section ("Listed by Anthropic · built by others"), heading "Plugin directory", six first items A–Z, each row showing `github · <publisher>`; and "On this computer" ("Not from Anthropic"), one card per `local` marketplace with its installed count. Each section header names the marketplace, its total, and has "Show all <n>", which opens that marketplace's full list (with Load more) and a way back. A local card opens its marketplace the same way. A section whose marketplace is absent is not drawn. The "Popular" heading is removed. The featured banner keeps its current rule.
- [ ] **2.** A search keeps today's single result list. Installed, Skills and MCP tabs are unchanged.
- [ ] **3.** Test: sections drawn from the fixture page; Show all sends the marketplace filter and order; no section without its marketplace; counts read from Core, never counted by the page. Visual check against the mockup at 945 and 390 px.
- [ ] **4. Commit.** `git commit -m "feat(web): show the native catalog in publisher sections"`

### Task F9: Agent access lists plugins

**Needs:** B12. Mohammed, 2026-12-15: access is given per plugin, and its skills come with it.

**Files:**
- Modify: API (regenerated types), `app/project-settings/{agent-extensions,agent-settings}.tsx`, their tests and `contract.yaml`, `docs/frontend/codebase/README.md`

- [ ] **1.** Agent access lists plugins first, one row each: name, marketplace, skills on of total ("superpowers · claude-plugins-official · 14 of 14 skills"), the plugin's switch and the state Core gives (agent, provider, blocked with its reason). Then a "Skills" group for skills that belong to no plugin, one switch each. A blocked reason several rows share stays shown once (d7813e27). A saved decision Core can no longer place shows with only "Remove".
- [ ] **1a.** Opening a plugin row goes to its page, as in Claude Desktop's plugin settings: name, description, then "Skills", one row per skill with its description and its own switch. Turning the plugin on turns every skill on; any one can then be turned off. A way back to the list.
- [ ] **2.** On the Claude designer, a granted plugin says its skills are written into the project's `ui-ux.md` and apply from the next design session. A grant Core refuses over the 32-skill limit shows Core's reason.
- [ ] **3.** Test: plugins before plugin-less skills, the plugin switch sends the plugin's key, a skill switch on its page sends that skill turned off, the count follows, the shared reason once, the legacy row offers only Remove. Visual check at 945 and 390 px.
- [ ] **4. Commit.** `git commit -m "feat(web): grant agent access per plugin"`
